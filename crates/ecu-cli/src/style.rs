//! Minimal ANSI styling for line-mode output, matching the dashboard palette.

use ecu_core::brand::{Rgb, brand};
use ecu_core::config::ThemeName;
use ecu_platform::{ColorLevel, GlyphLevel, TermCaps};

#[derive(Debug, Clone, Copy)]
pub struct Style {
    color: ColorLevel,
    glyphs: GlyphLevel,
    accent: Rgb,
}

impl Style {
    pub fn new(caps: TermCaps, theme: ThemeName) -> Self {
        let color = if caps.stdout_tty {
            caps.color
        } else {
            ColorLevel::None
        };
        Self {
            color,
            glyphs: caps.glyphs,
            accent: brand().theme(theme.as_str()).accent,
        }
    }

    fn paint(&self, s: &str, rgb: Rgb, basic: &str) -> String {
        match self.color {
            ColorLevel::None => s.to_owned(),
            ColorLevel::Basic | ColorLevel::Ansi256 => format!("\x1b[{basic}m{s}\x1b[0m"),
            ColorLevel::TrueColor => format!("\x1b[38;2;{};{};{}m{s}\x1b[0m", rgb.0, rgb.1, rgb.2),
        }
    }

    pub fn accent(&self, s: &str) -> String {
        self.paint(s, self.accent, "92")
    }
    pub fn dim(&self, s: &str) -> String {
        self.paint(s, brand().palette.text_dim, "90")
    }
    pub fn warn(&self, s: &str) -> String {
        self.paint(s, brand().palette.warn, "93")
    }
    pub fn error(&self, s: &str) -> String {
        self.paint(s, brand().palette.error, "91")
    }
    pub fn bold(&self, s: &str) -> String {
        if self.color == ColorLevel::None {
            s.to_owned()
        } else {
            format!("\x1b[1m{s}\x1b[0m")
        }
    }

    /// Letter-spaced, dim, uppercase label padded to `width` cells.
    pub fn label(&self, s: &str, width: usize) -> String {
        let spaced: String = s
            .to_uppercase()
            .chars()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let pad = width.saturating_sub(spaced.chars().count());
        format!("{}{}", self.dim(&spaced), " ".repeat(pad))
    }

    /// Dim key padded to `width` cells (no letter spacing).
    pub fn key(&self, s: &str, width: usize) -> String {
        format!(
            "{}{}",
            self.dim(s),
            " ".repeat(width.saturating_sub(s.chars().count()))
        )
    }

    /// Hairline gauge `━━━━━━╺─────` of `width` cells.
    pub fn gauge(&self, ratio: f64, width: usize) -> String {
        let ratio = ratio.clamp(0.0, 1.0);
        let filled = (ratio * width as f64).round() as usize;
        let (on, tip, off) = if self.glyphs == GlyphLevel::Ascii {
            ('=', '>', '-')
        } else {
            ('━', '╺', '─')
        };
        let mut bar_on: String = std::iter::repeat_n(on, filled.saturating_sub(1)).collect();
        if filled > 0 {
            bar_on.push(if filled == width { on } else { tip });
        }
        let bar_off: String = std::iter::repeat_n(off, width - filled).collect();
        format!("{}{}", self.accent(&bar_on), self.dim(&bar_off))
    }

    pub fn ok_mark(&self) -> String {
        self.accent(if self.glyphs == GlyphLevel::Ascii {
            "ok"
        } else {
            "✓"
        })
    }
    pub fn warn_mark(&self) -> String {
        self.warn(if self.glyphs == GlyphLevel::Ascii {
            "!!"
        } else {
            "!"
        })
    }
    pub fn fail_mark(&self) -> String {
        self.error(if self.glyphs == GlyphLevel::Ascii {
            "xx"
        } else {
            "✗"
        })
    }
    pub fn dot(&self) -> &'static str {
        if self.glyphs == GlyphLevel::Ascii {
            "-"
        } else {
            "·"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(glyphs: GlyphLevel) -> Style {
        Style {
            color: ColorLevel::None,
            glyphs,
            accent: Rgb(0, 0, 0),
        }
    }

    #[test]
    fn gauge_shapes() {
        let s = plain(GlyphLevel::Full);
        assert_eq!(s.gauge(0.0, 4), "────");
        assert_eq!(s.gauge(0.5, 4), "━╺──");
        assert_eq!(s.gauge(1.0, 4), "━━━━");
        assert_eq!(plain(GlyphLevel::Ascii).gauge(0.5, 4), "=>--");
    }

    #[test]
    fn label_spacing() {
        assert_eq!(plain(GlyphLevel::Full).label("cpu", 8), "C P U   ");
    }
}
