//! Brand intro: MECU INTERACTIVE + Eagle, then the ECU product line, then
//! real boot checks. Rendering is a pure function of elapsed time so every
//! frame can be snapshot-tested with a fake clock.
//!
//! Timeline (full, ms):
//!   0–250     hairline scan line grows from the centre
//!   250–1100  eagle resolves outward from the scan line, wings first
//!   800–1150  M E C U   I N T E R A C T I V E types in
//!   1100–1500 divider, ECU · POCKET OS, version
//!   1400–1800 tagline typewriter
//!   1800–2400 boot checks, one every 150 ms
//!   2500–2650 dissolve into the dashboard

use std::time::Duration;

use ecu_core::brand::{brand, eagle_lines, eagle_width};
use ecu_core::config::IntroMode;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::theme::{Glyphs, Theme};
use crate::widgets::spaced;

/// One real start-up check shown during the intro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootCheck {
    pub label: &'static str,
    pub detail: String,
    pub ok: bool,
}

/// How the intro will play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroKind {
    Full,
    Short,
    /// Static text for basic terminals.
    Fallback,
    None,
}

/// Decide the intro kind from settings and terminal facts.
pub fn intro_kind(mode: IntroMode, skip: bool, rich: bool, width: u16, height: u16) -> IntroKind {
    if skip || mode == IntroMode::Off {
        IntroKind::None
    } else if !rich || width < 60 || height < 20 {
        IntroKind::Fallback
    } else if mode == IntroMode::Short {
        IntroKind::Short
    } else {
        IntroKind::Full
    }
}

pub struct Intro {
    pub kind: IntroKind,
    pub checks: Vec<BootCheck>,
    pub braille: bool,
}

const SCAN_END: f32 = 250.0;
const EAGLE_END: f32 = 1100.0;
const CHECKS_START: f32 = 1800.0;
const CHECK_STEP: f32 = 150.0;
const DISSOLVE_START: f32 = 2500.0;
const FULL_MS: f32 = 2650.0;

impl Intro {
    pub fn duration(&self) -> Duration {
        Duration::from_millis(match self.kind {
            IntroKind::Full => FULL_MS as u64,
            IntroKind::Short => 500,
            IntroKind::Fallback => 300,
            IntroKind::None => 0,
        })
    }

    pub fn finished(&self, elapsed: Duration) -> bool {
        elapsed >= self.duration()
    }

    /// Draw the frame at `elapsed` into `buf` (which should be cleared).
    pub fn render(
        &self,
        elapsed: Duration,
        area: Rect,
        buf: &mut Buffer,
        theme: &Theme,
        g: &Glyphs,
    ) {
        match self.kind {
            IntroKind::None => {}
            IntroKind::Fallback => render_fallback(area, buf, theme),
            IntroKind::Short => self.render_full(f32::MAX, area, buf, theme, g, false),
            IntroKind::Full => {
                let ms = elapsed.as_secs_f32() * 1000.0;
                self.render_full(ms, area, buf, theme, g, true)
            }
        }
    }

    fn render_full(
        &self,
        ms: f32,
        area: Rect,
        buf: &mut Buffer,
        theme: &Theme,
        g: &Glyphs,
        animated: bool,
    ) {
        let id = &brand().identity;
        let eagle = eagle_lines(self.braille);
        let ew = eagle_width(self.braille) as u16;
        let eh = eagle.len() as u16;

        // Global dissolve multiplier.
        let k = if animated && ms > DISSOLVE_START {
            1.0 - ((ms - DISSOLVE_START) / (FULL_MS - DISSOLVE_START))
        } else {
            1.0
        };
        let k = k.clamp(0.0, 1.0);
        let ramp = |start: f32, len: f32| {
            if animated {
                ((ms - start) / len).clamp(0.0, 1.0) * k
            } else {
                1.0
            }
        };

        // ---- vertical layout: drop gaps, then tagline, then checks if short ----
        let checks_h = if animated && !self.checks.is_empty() {
            1 + self.checks.len() as u16
        } else {
            0
        };
        let base = eh + 1 + 3; // eagle, studio, divider + product + version
        let (mut gap, mut tag, mut chk) = (1u16, 2u16, checks_h);
        let fits = |g: u16, t: u16, c: u16| base + 2 * g + t + c <= area.height;
        if !fits(gap, tag, chk) {
            gap = 0;
        }
        if !fits(gap, tag, chk) {
            tag = 0;
        }
        if !fits(gap, tag, chk) {
            chk = 0;
        }
        let total = base + 2 * gap + tag + chk;
        let mut y = area.y + area.height.saturating_sub(total) / 2;
        let cx = area.x + area.width / 2;

        // ---- scan line + eagle ----
        let ex = cx.saturating_sub(ew / 2);
        let scan_row = y + eh / 2;
        if animated && ms < EAGLE_END + 200.0 {
            let grow = (ms / SCAN_END).clamp(0.0, 1.0);
            let fade_out = 1.0 - ((ms - 600.0) / 600.0).clamp(0.0, 1.0);
            let half = ((ew as f32 / 2.0) * grow) as u16;
            let st = theme.accent_fade(fade_out * k);
            for x in cx.saturating_sub(half)..(cx + half).min(area.right()) {
                put(buf, x, scan_row, g.rule, st);
            }
        }
        let half_w = (ew as f32 / 2.0).max(1.0);
        let half_h = (eh as f32 / 2.0).max(1.0);
        for (row, line) in eagle.iter().enumerate() {
            let yy = y + row as u16;
            for (col, ch) in line.chars().enumerate() {
                if ch == ' ' || ch == '\u{2800}' {
                    continue;
                }
                let x = ex + col as u16;
                if x >= area.right() || yy >= area.bottom() {
                    continue;
                }
                let t = if animated {
                    // Wings first: outer columns appear before the centre.
                    let dx = ((x as f32 - cx as f32).abs() / half_w).min(1.0);
                    let dy = ((yy as f32 - scan_row as f32).abs() / half_h).min(1.0);
                    let appear = SCAN_END + 600.0 * (0.6 * (1.0 - dx) + 0.4 * dy);
                    ramp(appear, 220.0)
                } else {
                    1.0
                };
                if t > 0.02 {
                    put(buf, x, yy, ch, theme.emblem_fade(t));
                }
            }
        }
        y += eh + gap;

        // ---- studio wordmark ----
        let studio = spaced_words(&id.studio);
        typewrite(buf, area, cx, y, &studio, |i, n| {
            let start = 800.0 + 300.0 * (i as f32 / n as f32);
            theme
                .text_fade(ramp(start, 120.0))
                .add_modifier(ratatui::style::Modifier::BOLD)
        });
        y += 1 + gap;

        // ---- product line ----
        let dw = 33u16.min(area.width.saturating_sub(4));
        let grow = if animated {
            ((ms - 1100.0) / 200.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let dhalf = ((dw as f32 / 2.0) * grow) as u16;
        if k > 0.4 {
            for x in cx.saturating_sub(dhalf)..(cx + dhalf).min(area.right()) {
                put(buf, x, y, g.rule, theme.s_line());
            }
        }
        y += 1;
        let product = id.product_line.to_uppercase().replace('·', g.dot);
        center(
            buf,
            area,
            cx,
            y,
            &product,
            theme.accent_fade(ramp(1150.0, 250.0)),
        );
        y += 1;
        let version = format!("v{} {} {}", ecu_core::VERSION, g.dot, id.channel);
        center(
            buf,
            area,
            cx,
            y,
            &version,
            dim_fade(theme, ramp(1300.0, 200.0)),
        );
        y += 1;

        // ---- tagline ----
        if tag > 0 {
            y += 1;
            let tag = id.tagline.to_uppercase();
            typewrite(buf, area, cx, y, &tag, |i, n| {
                let start = 1400.0 + 400.0 * (i as f32 / n as f32);
                dim_fade(theme, ramp(start, 60.0))
            });
            y += 1;
        }

        // ---- boot checks ----
        if chk > 0 {
            y += 1;
            let w = 44u16.min(area.width.saturating_sub(2));
            let x0 = cx.saturating_sub(w / 2);
            for (i, c) in self.checks.iter().enumerate() {
                let t = ramp(CHECKS_START + CHECK_STEP * i as f32, 120.0);
                if t <= 0.02 {
                    continue;
                }
                let status = if c.ok { g.ok } else { g.warn };
                let detail_w = (w as usize).saturating_sub(10 + status.len() + 1);
                let detail = truncate_middle(&c.detail, detail_w);
                buf.set_string(x0, y, format!("{:<10}", c.label), dim_fade(theme, t));
                buf.set_string(x0 + 10, y, &detail, theme.text_fade(t));
                let st = if c.ok {
                    theme.accent_fade(t)
                } else {
                    Style::new().fg(theme.warn)
                };
                buf.set_string(x0 + w - status.len() as u16, y, status, st);
                y += 1;
            }
        }
    }
}

/// Static fallback for basic terminals: no emblem, plain text.
fn render_fallback(area: Rect, buf: &mut Buffer, theme: &Theme) {
    let id = &brand().identity;
    let cx = area.x + area.width / 2;
    let y = area.y + area.height.saturating_sub(2) / 2;
    center(buf, area, cx, y, &id.studio, theme.s_bold());
    let line = format!("ECU - POCKET OS v{}", ecu_core::VERSION);
    center(buf, area, cx, y + 1, &line, theme.s_accent());
}

fn dim_fade(theme: &Theme, t: f32) -> Style {
    if t >= 0.999 {
        theme.s_dim()
    } else {
        theme.text_fade(t * 0.55)
    }
}

fn spaced_words(s: &str) -> String {
    s.split_whitespace()
        .map(spaced)
        .collect::<Vec<_>>()
        .join("   ")
}

fn put(buf: &mut Buffer, x: u16, y: u16, ch: char, style: Style) {
    if let Some(cell) = buf.cell_mut((x, y)) {
        cell.set_char(ch);
        cell.set_style(style);
    }
}

fn center(buf: &mut Buffer, area: Rect, cx: u16, y: u16, s: &str, style: Style) {
    if y >= area.bottom() {
        return;
    }
    let w = s.chars().count() as u16;
    let x = cx.saturating_sub(w / 2).max(area.x);
    buf.set_stringn(x, y, s, area.right().saturating_sub(x) as usize, style);
}

/// Draw `s` centred, styling each character by its index (for typewriter
/// reveals). Characters whose style is fully transparent are skipped.
fn typewrite(
    buf: &mut Buffer,
    area: Rect,
    cx: u16,
    y: u16,
    s: &str,
    style_at: impl Fn(usize, usize) -> Style,
) {
    if y >= area.bottom() {
        return;
    }
    let n = s.chars().count();
    let x0 = cx.saturating_sub(n as u16 / 2).max(area.x);
    for (i, ch) in s.chars().enumerate() {
        let x = x0 + i as u16;
        if x >= area.right() {
            break;
        }
        let st = style_at(i, n.max(1));
        if st.fg == Some(ratatui::style::Color::Rgb(0, 0, 0)) {
            continue;
        }
        put(buf, x, y, ch, st);
    }
}

/// `C:\Users\…\ECU` style truncation to `max` characters.
pub fn truncate_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max || max < 5 {
        return s.chars().take(max).collect();
    }
    let keep = max - 1;
    let head = keep / 2;
    let tail = keep - head;
    let h: String = s.chars().take(head).collect();
    let t: String = s.chars().skip(n - tail).collect();
    format!("{h}…{t}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_selection() {
        assert_eq!(
            intro_kind(IntroMode::Full, false, true, 120, 40),
            IntroKind::Full
        );
        assert_eq!(
            intro_kind(IntroMode::Full, true, true, 120, 40),
            IntroKind::None
        );
        assert_eq!(
            intro_kind(IntroMode::Off, false, true, 120, 40),
            IntroKind::None
        );
        assert_eq!(
            intro_kind(IntroMode::Short, false, true, 120, 40),
            IntroKind::Short
        );
        assert_eq!(
            intro_kind(IntroMode::Full, false, false, 120, 40),
            IntroKind::Fallback
        );
        assert_eq!(
            intro_kind(IntroMode::Full, false, true, 50, 40),
            IntroKind::Fallback
        );
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate_middle("short", 10), "short");
        assert_eq!(
            truncate_middle("C:\\Users\\someone\\ECU", 10),
            "C:\\U…e\\ECU"
        );
        assert_eq!(truncate_middle("abcdefghij", 10).chars().count(), 10);
    }
}
