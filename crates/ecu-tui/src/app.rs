//! Dashboard state and input handling (no drawing here).

use std::collections::VecDeque;
use std::path::PathBuf;

use ecu_core::config::{LayoutMode, LoadedConfig, ThemeName};
use ecu_core::hash::{Algorithm, FileDigest, normalize_hex, verify};
use ecu_hardware::{HardwareSnapshot, HardwareSource};
use ecu_platform::{Home, PlatformInfo, TermCaps};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::hashjob::{HashJob, Poll};
use crate::theme::{Glyphs, Theme};

pub const HISTORY: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    System,
    Hash,
    Tools,
    Notes,
    Help,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Overview,
        Tab::System,
        Tab::Hash,
        Tab::Tools,
        Tab::Notes,
        Tab::Help,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::System => "system",
            Tab::Hash => "hash",
            Tab::Tools => "tools",
            Tab::Notes => "notes",
            Tab::Help => "help",
        }
    }
    fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
    fn offset(self, d: isize) -> Self {
        let n = Self::ALL.len() as isize;
        Self::ALL[((self.index() as isize + d).rem_euclid(n)) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    None,
    /// The Tools tab input.
    Tool,
    Path,
    Verify,
}

/// Screen density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Expanded,
    Compact,
    Minimal,
}

pub fn density(mode: LayoutMode, w: u16, h: u16) -> Density {
    if w < 60 || h < 20 {
        return Density::Minimal;
    }
    match mode {
        LayoutMode::Compact => Density::Compact,
        LayoutMode::Expanded => Density::Expanded,
        LayoutMode::Auto if w >= 100 && h >= 30 => Density::Expanded,
        LayoutMode::Auto => Density::Compact,
    }
}

/// Notes tab state: the list and the selected note's text.
#[derive(Debug, Default)]
pub struct NotesView {
    pub items: Vec<ecu_core::notes::NoteMeta>,
    pub selected: usize,
    pub body: String,
    /// Message shown instead of the list (ephemeral mode, read error).
    pub message: Option<String>,
    pub loaded: bool,
}

pub struct HashPanel {
    pub path: String,
    pub expected: String,
    pub focus: Focus,
    pub algo: Algorithm,
    pub job: Option<HashJob>,
    pub progress: (u64, u64),
    pub result: Option<Result<FileDigest, String>>,
}

impl HashPanel {
    /// `Some(true/false)` once a digest and a valid expected value exist.
    pub fn verdict(&self) -> Option<bool> {
        let digest = self.result.as_ref()?.as_ref().ok()?;
        normalize_hex(&self.expected)?;
        Some(verify(&self.expected, &digest.digest))
    }
}

pub struct App {
    pub platform: PlatformInfo,
    pub home: Home,
    pub config: LoadedConfig,
    pub caps: TermCaps,
    pub theme: Theme,
    pub glyphs: Glyphs,
    pub tab: Tab,
    pub layout: LayoutMode,
    pub snapshot: HardwareSnapshot,
    pub cpu_history: VecDeque<f32>,
    pub hash: HashPanel,
    /// Text typed into the Tools tab.
    pub tools_input: String,
    /// Read-only notes view.
    pub notes: NotesView,
    pub tick: u64,
    pub quit: bool,
    pub settings_dirty: bool,
    pub notice: Option<String>,
    source: Box<dyn HardwareSource + Send>,
}

impl App {
    pub fn new(
        platform: PlatformInfo,
        home: Home,
        config: LoadedConfig,
        caps: TermCaps,
        source: Box<dyn HardwareSource + Send>,
    ) -> Self {
        let theme = Theme::new(config.config.theme, caps.color);
        let glyphs = Glyphs::new(caps.glyphs);
        let snapshot = source.snapshot();
        let algo = config.config.hash_algorithm;
        let layout = config.config.layout;
        let mut app = Self {
            platform,
            home,
            config,
            caps,
            theme,
            glyphs,
            tab: Tab::Overview,
            layout,
            snapshot,
            cpu_history: VecDeque::with_capacity(HISTORY),
            tools_input: String::new(),
            notes: NotesView::default(),
            hash: HashPanel {
                path: String::new(),
                expected: String::new(),
                focus: Focus::None,
                algo,
                job: None,
                progress: (0, 0),
                result: None,
            },
            tick: 0,
            quit: false,
            settings_dirty: false,
            notice: None,
            source,
        };
        app.record_history();
        app
    }

    /// Re-sample hardware (called about once a second).
    pub fn refresh_hardware(&mut self) {
        self.source.refresh();
        self.snapshot = self.source.snapshot();
        self.record_history();
    }

    fn record_history(&mut self) {
        if let Some(u) = self.snapshot.cpu.usage_percent {
            if self.cpu_history.len() == HISTORY {
                self.cpu_history.pop_front();
            }
            self.cpu_history.push_back(u);
        }
    }

    /// Advance animations and poll background work.
    pub fn on_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if let Some(job) = self.hash.job.as_mut() {
            match job.poll() {
                Poll::Running { done, total } => self.hash.progress = (done, total),
                Poll::Finished(r) => {
                    self.hash.progress = (self.hash.progress.1, self.hash.progress.1);
                    self.hash.result = Some(r);
                    self.hash.job = None;
                }
            }
        }
    }

    pub fn on_paste(&mut self, text: &str) {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        match self.hash.focus {
            Focus::Path => self.hash.path.push_str(clean.trim_matches('"')),
            Focus::Verify => self.hash.expected.push_str(clean.trim()),
            Focus::Tool => self.tools_input.push_str(&clean),
            Focus::None if self.tab == Tab::Tools => self.tools_input = clean,
            Focus::None if self.tab == Tab::Hash => {
                self.hash.path = clean.trim().trim_matches('"').to_owned();
            }
            Focus::None => {}
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let before = self.tab;
        self.handle_key(key);
        if self.tab == Tab::Notes && before != Tab::Notes {
            self.load_notes();
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        if self.hash.focus != Focus::None {
            self.on_edit_key(key);
            return;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Char('1') => self.tab = Tab::Overview,
            KeyCode::Char('2') => self.tab = Tab::System,
            KeyCode::Char('3') => self.tab = Tab::Hash,
            KeyCode::Char('4') => self.tab = Tab::Tools,
            KeyCode::Char('5') => self.tab = Tab::Notes,
            KeyCode::Char('6') | KeyCode::Char('?') => self.tab = Tab::Help,
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => self.tab = self.tab.offset(1),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => self.tab = self.tab.offset(-1),
            KeyCode::Char('t') => self.cycle_theme(),
            KeyCode::Char('c') => {
                self.layout = match self.layout {
                    LayoutMode::Compact => LayoutMode::Expanded,
                    _ => LayoutMode::Compact,
                };
            }
            _ if self.tab == Tab::Hash => self.on_hash_key(key),
            KeyCode::Down | KeyCode::Char('j') if self.tab == Tab::Notes => self.select_note(1),
            KeyCode::Up | KeyCode::Char('k') if self.tab == Tab::Notes => self.select_note(-1),
            KeyCode::Char('r') if self.tab == Tab::Notes => self.load_notes(),
            KeyCode::Enter | KeyCode::Char('e') | KeyCode::Char('i') if self.tab == Tab::Tools => {
                self.hash.focus = Focus::Tool;
            }
            _ => {}
        }
    }

    fn on_hash_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter | KeyCode::Char('e') | KeyCode::Char('i') => {
                self.hash.focus = Focus::Path
            }
            KeyCode::Char('v') => self.hash.focus = Focus::Verify,
            KeyCode::Char('a') => {
                self.hash.algo = self.hash.algo.next();
                self.hash.result = None;
            }
            KeyCode::Char('x') => {
                if let Some(job) = &self.hash.job {
                    job.cancel();
                }
            }
            KeyCode::Char('r') => self.start_hash(),
            _ => {}
        }
    }

    fn on_edit_key(&mut self, key: KeyEvent) {
        let field = match self.hash.focus {
            Focus::Path => &mut self.hash.path,
            Focus::Verify => &mut self.hash.expected,
            Focus::Tool => &mut self.tools_input,
            Focus::None => return,
        };
        match key.code {
            KeyCode::Esc => self.hash.focus = Focus::None,
            KeyCode::Tab if self.hash.focus != Focus::Tool => {
                self.hash.focus = if self.hash.focus == Focus::Path {
                    Focus::Verify
                } else {
                    Focus::Path
                };
            }
            KeyCode::Backspace => {
                field.pop();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => field.clear(),
            KeyCode::Char(c) => field.push(c),
            KeyCode::Enter => {
                let was = self.hash.focus;
                self.hash.focus = Focus::None;
                if was == Focus::Path {
                    self.start_hash();
                }
            }
            _ => {}
        }
    }

    pub fn start_hash(&mut self) {
        let raw = self.hash.path.trim().trim_matches('"');
        if raw.is_empty() {
            self.hash.result = Some(Err("enter a file path first".into()));
            return;
        }
        let path = PathBuf::from(raw);
        match HashJob::start(path, self.hash.algo) {
            Ok(job) => {
                self.hash.progress = (0, job.total);
                self.hash.result = None;
                self.hash.job = Some(job);
            }
            Err(e) => self.hash.result = Some(Err(e)),
        }
    }

    /// (Re)load the notes list from the drive. Read-only: never creates the
    /// notes folder.
    pub fn load_notes(&mut self) {
        let v = &mut self.notes;
        v.loaded = true;
        v.message = None;
        if !self.home.is_persistent() {
            v.items.clear();
            v.message =
                Some("ephemeral mode: notes live on the ECU drive (no ecu.portable found)".into());
            return;
        }
        match ecu_core::notes::Notes::open_existing(&self.home) {
            None => v.items.clear(),
            Some(n) => match n.list() {
                Ok(items) => v.items = items,
                Err(e) => {
                    v.items.clear();
                    v.message = Some(format!("could not read notes: {e}"));
                }
            },
        }
        v.selected = v.selected.min(v.items.len().saturating_sub(1));
        self.refresh_note_body();
    }

    fn select_note(&mut self, delta: isize) {
        let n = self.notes.items.len();
        if n == 0 {
            return;
        }
        self.notes.selected =
            (self.notes.selected as isize + delta).clamp(0, n as isize - 1) as usize;
        self.refresh_note_body();
    }

    fn refresh_note_body(&mut self) {
        self.notes.body = match (
            self.notes.items.get(self.notes.selected),
            ecu_core::notes::Notes::open_existing(&self.home),
        ) {
            (Some(meta), Some(n)) => n.get(&meta.id).map(|note| note.body).unwrap_or_default(),
            _ => String::new(),
        };
    }

    pub fn cycle_theme(&mut self) {
        let next: ThemeName = self.theme.name.next();
        self.theme = Theme::new(next, self.caps.color);
        self.config.config.theme = next;
        self.settings_dirty = true;
    }

    /// Persist changed settings to the portable home (never to the host).
    pub fn save_settings(&mut self) {
        if self.settings_dirty
            && self.config.path.is_some()
            && let Err(e) = self.config.save()
        {
            self.notice = Some(format!("settings not saved: {e}"));
        }
    }

    /// Pulse phase 0.0–1.0 for the live indicator.
    pub fn pulse(&self) -> f32 {
        if !self.config.config.animations {
            return 1.0;
        }
        let phase = (self.tick % 20) as f32 / 20.0;
        0.55 + 0.45 * (phase * std::f32::consts::TAU).cos().abs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecu_core::config::Config;
    use ecu_hardware::FixtureSource;
    use ecu_platform::{ColorLevel, GlyphLevel};
    use ratatui::crossterm::event::KeyEventKind;

    pub fn test_app() -> App {
        let snap = HardwareSnapshot {
            source: "fixture:test".into(),
            ..Default::default()
        };
        App::new(
            PlatformInfo::from_parts("windows", "x86_64", "windows"),
            Home::ephemeral(),
            LoadedConfig {
                config: Config::default(),
                path: None,
                warnings: vec![],
                created: false,
            },
            TermCaps {
                stdout_tty: true,
                stdin_tty: true,
                color: ColorLevel::TrueColor,
                glyphs: GlyphLevel::Full,
            },
            Box::new(FixtureSource::new(snap)),
        )
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Press)
    }

    #[test]
    fn tab_navigation_wraps() {
        let mut a = test_app();
        a.on_key(key(KeyCode::BackTab));
        assert_eq!(a.tab, Tab::Help);
        a.on_key(key(KeyCode::Tab));
        assert_eq!(a.tab, Tab::Overview);
        a.on_key(key(KeyCode::Char('3')));
        assert_eq!(a.tab, Tab::Hash);
    }

    #[test]
    fn quit_keys() {
        let mut a = test_app();
        a.on_key(key(KeyCode::Char('q')));
        assert!(a.quit);
        let mut a = test_app();
        a.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(a.quit);
    }

    #[test]
    fn editing_captures_keys_and_esc_leaves() {
        let mut a = test_app();
        a.on_key(key(KeyCode::Char('3')));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(a.hash.focus, Focus::Path);
        for c in "q1t".chars() {
            a.on_key(key(KeyCode::Char(c)));
        }
        assert_eq!(a.hash.path, "q1t");
        assert!(!a.quit, "q while editing types, not quits");
        a.on_key(key(KeyCode::Esc));
        assert_eq!(a.hash.focus, Focus::None);
        assert!(!a.quit);
    }

    #[test]
    fn hashing_in_background_and_verify() {
        let dir = tempfile_dir();
        let p = dir.join("abc.txt");
        std::fs::write(&p, "abc").unwrap();
        let mut a = test_app();
        a.tab = Tab::Hash;
        a.hash.path = p.display().to_string();
        a.hash.expected = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD".into();
        a.start_hash();
        for _ in 0..200 {
            a.on_tick();
            if a.hash.job.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let d = a.hash.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(d.bytes, 3);
        assert_eq!(a.hash.verdict(), Some(true));
        a.hash.expected = "00".repeat(32);
        assert_eq!(a.hash.verdict(), Some(false));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn hashing_errors_are_reported() {
        let mut a = test_app();
        a.start_hash();
        assert!(a.hash.result.as_ref().unwrap().is_err());
        a.hash.path = "definitely/missing/file.bin".into();
        a.start_hash();
        assert!(a.hash.result.as_ref().unwrap().is_err());
    }

    #[test]
    fn theme_cycles_and_marks_dirty() {
        let mut a = test_app();
        a.on_key(key(KeyCode::Char('t')));
        assert_eq!(a.theme.name, ThemeName::Mono);
        assert!(a.settings_dirty);
        a.save_settings(); // ephemeral: silently not saved
        assert!(a.notice.is_none());
    }

    #[test]
    fn density_rules() {
        assert_eq!(density(LayoutMode::Auto, 120, 40), Density::Expanded);
        assert_eq!(density(LayoutMode::Auto, 80, 24), Density::Compact);
        assert_eq!(density(LayoutMode::Expanded, 80, 24), Density::Expanded);
        assert_eq!(density(LayoutMode::Auto, 50, 16), Density::Minimal);
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("ecu-tui-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
