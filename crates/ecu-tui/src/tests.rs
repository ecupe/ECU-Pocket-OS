//! Rendering tests with Ratatui's TestBackend and fixture data. Snapshots are
//! text-only (styles are not captured) and live in `src/snapshots/`.

use std::path::PathBuf;
use std::time::Duration;

use ecu_core::config::{Config, LayoutMode, LoadedConfig};
use ecu_hardware::FixtureSource;
use ecu_platform::home::{HomeMode, HomeSource};
use ecu_platform::{ColorLevel, GlyphLevel, Home, PlatformInfo, TermCaps};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use crate::app::{App, Tab};
use crate::intro::{Intro, IntroKind};
use crate::{boot_checks, ui};

fn fixture(name: &str) -> FixtureSource {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(format!("{name}.json"));
    FixtureSource::from_file(&p).unwrap()
}

fn app_with(glyphs: GlyphLevel, fixture_name: &str) -> App {
    let home = Home {
        mode: HomeMode::Portable,
        source: HomeSource::Marker(PathBuf::from(r"E:\ECU\ecu.portable")),
        root: Some(PathBuf::from(r"E:\ECU")),
    };
    let config = LoadedConfig {
        config: Config::default(),
        path: Some(PathBuf::from(r"E:\ECU\data\config.toml")),
        warnings: vec![],
        created: false,
    };
    let caps = TermCaps {
        stdout_tty: true,
        stdin_tty: true,
        color: ColorLevel::TrueColor,
        glyphs,
    };
    let mut app = App::new(
        PlatformInfo::from_parts("windows", "x86_64", "windows"),
        home,
        config,
        caps,
        Box::new(fixture(fixture_name)),
    );
    // Deterministic CPU history.
    app.cpu_history = (0..60).map(|i| ((i * 37) % 100) as f32).collect();
    app
}

fn render(app: &App, w: u16, h: u16) -> Terminal<TestBackend> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| ui::draw(f, app)).unwrap();
    term
}

fn screen(term: &Terminal<TestBackend>) -> String {
    format!("{}", term.backend())
}

#[test]
fn overview_expanded_120x40() {
    let app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    let term = render(&app, 120, 40);
    let s = screen(&term);
    assert!(s.contains("MECU"));
    assert!(s.contains("POCKET OS"));
    assert!(s.contains("PORTABLE"));
    assert!(s.contains("Example 8-Core Desktop Processor"));
    assert!(
        s.contains("data: fixture:hardware-windows-x86_64"),
        "fixture data is labelled"
    );
    insta::assert_snapshot!(s);
}

#[test]
fn overview_compact_80x24() {
    let app = app_with(GlyphLevel::Basic, "hardware-linux-x86_64");
    insta::assert_snapshot!(screen(&render(&app, 80, 24)));
}

#[test]
fn overview_minimal_50x16() {
    let app = app_with(GlyphLevel::Basic, "hardware-pi-aarch64");
    insta::assert_snapshot!(screen(&render(&app, 50, 16)));
}

#[test]
fn every_tab_renders_at_every_size() {
    for glyphs in [GlyphLevel::Ascii, GlyphLevel::Basic, GlyphLevel::Full] {
        for (w, h) in [(120, 40), (80, 24), (50, 16), (20, 8)] {
            let mut app = app_with(glyphs, "hardware-windows-x86_64");
            for tab in Tab::ALL {
                app.tab = tab;
                let _ = render(&app, w, h);
            }
        }
    }
}

#[test]
fn ascii_mode_has_no_unicode_drawing() {
    let mut app = app_with(GlyphLevel::Ascii, "hardware-windows-x86_64");
    for tab in [Tab::Overview, Tab::System] {
        app.tab = tab;
        let s = screen(&render(&app, 100, 30));
        for bad in ['━', '─', '▲', '●', '▁', '⣿', '╺'] {
            assert!(!s.contains(bad), "{bad} in ascii mode on {tab:?}");
        }
    }
}

#[test]
fn system_tab_expanded() {
    let mut app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    app.tab = Tab::System;
    let s = screen(&render(&app, 120, 40));
    assert!(s.contains("S T O R A G E"));
    assert!(s.contains("exFAT · removable"));
    assert!(s.contains("not exposed by this OS"));
    assert!(s.contains("G R A P H I C S") && s.contains("Example Graphics 8GB"));
    assert!(s.contains("U S B   D E V I C E S") && s.contains("1234:0001  Example Keyboard"));
    assert!(
        !s.contains("B A T T E R Y"),
        "desktop fixture has no battery"
    );
    insta::assert_snapshot!(s);
}

#[test]
fn system_tab_shows_battery_when_present() {
    let mut app = app_with(GlyphLevel::Basic, "hardware-linux-x86_64");
    app.tab = Tab::System;
    let s = screen(&render(&app, 100, 40));
    assert!(s.contains("B A T T E R Y"));
    assert!(
        s.contains("76%") && s.contains("discharging") && s.contains("2h 30m left"),
        "{s}"
    );
}

#[test]
fn hash_and_help_tabs() {
    let mut app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    app.tab = Tab::Hash;
    insta::assert_snapshot!("hash_tab_empty", screen(&render(&app, 100, 30)));
    app.tab = Tab::Help;
    let s = screen(&render(&app, 120, 40));
    assert!(s.contains("ecu vault"));
    insta::assert_snapshot!("help_tab", s);
}

#[test]
fn tools_tab_converts_live() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    app.on_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE));
    assert_eq!(app.tab, Tab::Tools);
    let empty = screen(&render(&app, 120, 40));
    assert!(empty.contains("press enter, then type or paste text"));

    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    for c in "ECU Pocket OS".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    // Tab inside the Tools input must not jump into the Hash tab's fields.
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    let s = screen(&render(&app, 120, 40));
    assert!(s.contains("RUNVIFBvY2tldCBPUw=="), "base64");
    assert!(s.contains("4543552050"), "hex");
    assert!(s.contains("ECU%20Pocket%20OS"), "url");
    assert!(s.contains("13 characters · 13 bytes"));
    insta::assert_snapshot!("tools_tab", s);

    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    app.on_paste("{\"a\": [1, 2]}");
    let s = screen(&render(&app, 120, 40));
    assert!(
        s.contains("valid JSON · object · depth 2 · 4 values"),
        "{s}"
    );
}

#[test]
fn notes_tab_lists_and_previews_without_writing() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    app.home = Home {
        mode: HomeMode::Override,
        source: HomeSource::Flag,
        root: Some(dir.path().to_path_buf()),
    };

    // No notes folder yet: the tab shows a hint and creates nothing.
    app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
    assert_eq!(app.tab, Tab::Notes);
    let s = screen(&render(&app, 120, 40));
    assert!(s.contains("no notes yet"));
    assert!(
        !dir.path().join("data").exists(),
        "viewing notes never creates folders"
    );

    // Create notes the way the CLI does, then reload.
    let notes_dir = dir.path().join("data/notes");
    std::fs::create_dir_all(&notes_dir).unwrap();
    let n = ecu_core::notes::Notes::at(&notes_dir);
    n.create("Home lab", "pve at 192.168.1.10").unwrap();
    n.create("Minecraft", "server on .11").unwrap();
    app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
    assert_eq!(app.notes.items.len(), 2);
    let first = app.notes.items[0].id.clone();
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.notes.selected, 1);
    let s = screen(&render(&app, 120, 40));
    assert!(
        s.contains("N O T E S   ( 2 )") || s.contains("NOTES"),
        "{s}"
    );
    assert!(s.contains("Home lab") && s.contains("Minecraft"));
    assert!(s.contains("edit: ecu notes edit"));
    assert_ne!(app.notes.items[app.notes.selected].id, first);
}

#[test]
fn layout_toggle_forces_compact() {
    let mut app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    app.layout = LayoutMode::Compact;
    let s = screen(&render(&app, 120, 40));
    // compact = single column: PROCESSOR label below HOST, not beside it
    let host = s.lines().position(|l| l.contains("H O S T")).unwrap();
    let cpu = s
        .lines()
        .position(|l| l.contains("P R O C E S S O R"))
        .unwrap();
    assert!(cpu > host);
}

// ------------------------------------------------------------------ intro

fn intro_frame(app: &App, kind: IntroKind, braille: bool, ms: u64, w: u16, h: u16) -> String {
    let intro = Intro {
        kind,
        checks: boot_checks(app),
        braille,
    };
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| {
        let area = f.area();
        intro.render(
            Duration::from_millis(ms),
            area,
            f.buffer_mut(),
            &app.theme,
            &app.glyphs,
        )
    })
    .unwrap();
    screen(&term)
}

#[test]
fn intro_key_frames() {
    let app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    let scan = intro_frame(&app, IntroKind::Full, true, 200, 100, 34);
    assert!(scan.contains('─'), "scan line visible");
    assert!(!scan.contains("M E C U"), "wordmark not yet");

    let mid = intro_frame(&app, IntroKind::Full, true, 1000, 100, 34);
    assert!(
        mid.chars().any(|c| ('\u{2801}'..='\u{28FF}').contains(&c)),
        "emblem resolving"
    );

    let done = intro_frame(&app, IntroKind::Full, true, 2450, 100, 34);
    assert!(done.contains("M E C U   I N T E R A C T I V E"));
    assert!(done.contains("ECU · POCKET OS"));
    assert!(done.contains("YOUR DIGITAL TOOLKIT. EVERYWHERE."));
    assert!(done.contains("platform"));
    assert!(done.contains(r"E:\ECU (portable)"));
    insta::assert_snapshot!("intro_full_final", done);
}

#[test]
fn intro_half_block_fits_80x24() {
    let app = app_with(GlyphLevel::Basic, "hardware-windows-x86_64");
    let s = intro_frame(&app, IntroKind::Full, false, 2450, 80, 24);
    assert!(s.contains("M E C U   I N T E R A C T I V E"));
    assert!(s.contains("ECU · POCKET OS"));
    insta::assert_snapshot!("intro_80x24_halfblock", s);
}

#[test]
fn intro_short_and_fallback() {
    let app = app_with(GlyphLevel::Basic, "hardware-windows-x86_64");
    let short = intro_frame(&app, IntroKind::Short, false, 0, 100, 30);
    assert!(short.contains("M E C U   I N T E R A C T I V E"));
    assert!(
        !short.contains("platform"),
        "short intro has no boot checks"
    );

    let fb = intro_frame(&app, IntroKind::Fallback, false, 0, 50, 16);
    assert!(fb.contains("MECU INTERACTIVE"));
    assert!(fb.contains(&format!("ECU - POCKET OS v{}", env!("CARGO_PKG_VERSION"))));
    assert!(fb.is_ascii(), "fallback is plain ASCII");
}

#[test]
fn intro_durations() {
    let mk = |kind| Intro {
        kind,
        checks: vec![],
        braille: false,
    };
    assert_eq!(mk(IntroKind::None).duration(), Duration::ZERO);
    assert!(mk(IntroKind::Full).duration() <= Duration::from_secs(3));
    assert!(mk(IntroKind::Full).finished(Duration::from_secs(3)));
    assert!(!mk(IntroKind::Full).finished(Duration::from_millis(500)));
}

#[test]
fn boot_checks_are_real_values() {
    let app = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    let checks = boot_checks(&app);
    assert_eq!(checks.len(), 4);
    assert!(checks[2].detail.starts_with("16 threads"));
    let mut eph = app_with(GlyphLevel::Full, "hardware-windows-x86_64");
    eph.home = Home::ephemeral();
    assert!(
        !boot_checks(&eph)[1].ok,
        "ephemeral home is a warning, not ok"
    );
}
