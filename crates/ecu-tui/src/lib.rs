//! # ecu-tui
//!
//! The interactive ECU Pocket OS dashboard: the MECU INTERACTIVE brand intro
//! followed by a minimal, keyboard-driven dashboard (Overview · System · Hash ·
//! Help).
//!
//! The terminal is always restored on exit, on error and on panic.

mod app;
mod hashjob;
mod intro;
mod theme;
mod ui;
mod widgets;

use std::io::{self, Stdout};
use std::time::{Duration, Instant};

use ecu_core::config::LoadedConfig;
use ecu_hardware::{HardwareSource, format_bytes};
use ecu_platform::{ColorLevel, GlyphLevel, Home, PlatformInfo, TermCaps};
use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers,
};
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::crossterm::{cursor, execute};

pub use app::{App, Density, Tab};
pub use intro::{BootCheck, Intro, IntroKind, intro_kind};

/// Everything the dashboard needs from the caller.
pub struct Options {
    pub platform: PlatformInfo,
    pub home: Home,
    pub config: LoadedConfig,
    pub caps: TermCaps,
    pub skip_intro: bool,
}

/// Current terminal size, if it can be queried.
pub fn terminal_size() -> Option<(u16, u16)> {
    ratatui::crossterm::terminal::size().ok()
}

const TICK: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(16);
const HW_REFRESH: Duration = Duration::from_secs(1);

/// Run the intro and dashboard until the user quits.
pub fn run(options: Options, source: Box<dyn HardwareSource + Send>) -> io::Result<()> {
    install_panic_hook();
    let mut terminal = setup()?;
    let result = run_inner(&mut terminal, options, source);
    restore();
    match result {
        Ok(Some(notice)) => {
            eprintln!("ecu: {notice}");
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Returns a notice to print after the terminal is restored, if any.
fn run_inner<B: Backend>(
    terminal: &mut Terminal<B>,
    options: Options,
    source: Box<dyn HardwareSource + Send>,
) -> io::Result<Option<String>>
where
    io::Error: From<B::Error>,
{
    let skip = options.skip_intro;
    let mut app = App::new(
        options.platform,
        options.home,
        options.config,
        options.caps,
        source,
    );

    // ---- intro ----
    let size = terminal.size()?;
    let rich = app.caps.color != ColorLevel::None && app.caps.glyphs != GlyphLevel::Ascii;
    let intro = Intro {
        kind: intro_kind(app.config.config.intro, skip, rich, size.width, size.height),
        checks: boot_checks(&app),
        braille: app.caps.glyphs == GlyphLevel::Full,
    };
    let start = Instant::now();
    let mut last_hw = Instant::now();
    while !intro.finished(start.elapsed()) {
        // Keep sampling so CPU usage is ready when the dashboard appears.
        if last_hw.elapsed() >= Duration::from_millis(500) {
            app.refresh_hardware();
            last_hw = Instant::now();
        }
        let elapsed = start.elapsed();
        terminal.draw(|f| {
            let area = f.area();
            f.render_widget(
                ratatui::widgets::Block::new().style(ratatui::style::Style::new().bg(app.theme.bg)),
                area,
            );
            intro.render(elapsed, area, f.buffer_mut(), &app.theme, &app.glyphs);
        })?;
        if event::poll(FRAME)? {
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
                        return Ok(None);
                    }
                    break; // any key skips the intro
                }
                _ => {}
            }
        }
    }

    // ---- dashboard ----
    let mut last_tick = Instant::now();
    while !app.quit {
        terminal.draw(|f| ui::draw(f, &app))?;
        let timeout = TICK.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => app.on_key(k),
                Event::Paste(text) => app.on_paste(&text),
                _ => {}
            }
        }
        if last_tick.elapsed() >= TICK {
            app.on_tick();
            last_tick = Instant::now();
        }
        if last_hw.elapsed() >= HW_REFRESH {
            app.refresh_hardware();
            last_hw = Instant::now();
        }
    }
    app.save_settings();
    Ok(app.notice.take())
}

/// Real start-up results shown during the intro.
pub fn boot_checks(app: &App) -> Vec<BootCheck> {
    let d = app.glyphs.dot;
    let s = &app.snapshot;
    vec![
        BootCheck {
            label: "platform",
            detail: format!("{} {d} {}", app.platform.os.slug(), app.platform.arch),
            ok: true,
        },
        match &app.home.root {
            Some(root) => BootCheck {
                label: "home",
                detail: format!(
                    "{} ({})",
                    root.display(),
                    app.home.mode.label().to_lowercase()
                ),
                ok: true,
            },
            None => BootCheck {
                label: "home",
                detail: "ephemeral — nothing saved".into(),
                ok: false,
            },
        },
        BootCheck {
            label: "hardware",
            detail: format!(
                "{} threads {d} {}",
                s.cpu.logical_cores,
                format_bytes(s.memory.total)
            ),
            ok: s.cpu.logical_cores > 0 && s.memory.total > 0,
        },
        BootCheck {
            label: "terminal",
            detail: format!("{} {d} {}", app.caps.color, app.caps.glyphs),
            ok: true,
        },
    ]
}

fn setup() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut out = io::stdout();
    if let Err(e) = execute!(
        out,
        EnterAlternateScreen,
        EnableBracketedPaste,
        cursor::Hide
    ) {
        restore();
        return Err(e);
    }
    Terminal::new(CrosstermBackend::new(out)).inspect_err(|_| restore())
}

/// Undo everything `setup` did. Safe to call more than once.
fn restore() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        DisableBracketedPaste,
        LeaveAlternateScreen,
        cursor::Show
    );
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        previous(info);
    }));
}

#[cfg(test)]
mod tests;
