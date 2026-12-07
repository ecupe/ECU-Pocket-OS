//! Colours and glyph repertoire for the dashboard, derived from the embedded
//! brand palette and the terminal's probed capabilities.

use ecu_core::brand::{Rgb, brand};
use ecu_core::config::ThemeName;
use ecu_platform::{ColorLevel, GlyphLevel};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;

/// Resolved colours.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: ThemeName,
    level: ColorLevel,
    accent_rgb: Rgb,
    pub accent: Color,
    pub accent_dim: Color,
    pub text: Color,
    pub dim: Color,
    pub line: Color,
    pub warn: Color,
    pub error: Color,
    pub bg: Color,
}

impl Theme {
    pub fn new(name: ThemeName, level: ColorLevel) -> Self {
        let b = brand();
        let t = b.theme(name.as_str());
        let p = b.palette;
        // Fallbacks for 16/256-colour terminals, per theme.
        let (basic_accent, idx_accent, idx_accent_dim) = match name {
            ThemeName::Phosphor => (Color::LightGreen, 84, 29),
            ThemeName::Mono => (Color::White, 231, 244),
            ThemeName::Neutral => (Color::Gray, 187, 101),
        };
        let pick = |rgb: Rgb, basic: Color, idx: u8| match level {
            ColorLevel::None => Color::Reset,
            ColorLevel::Basic => basic,
            ColorLevel::Ansi256 => Color::Indexed(idx),
            ColorLevel::TrueColor => Color::Rgb(rgb.0, rgb.1, rgb.2),
        };
        Self {
            name,
            level,
            accent_rgb: t.accent,
            accent: pick(t.accent, basic_accent, idx_accent),
            accent_dim: pick(t.accent_dim, Color::Green, idx_accent_dim),
            text: pick(p.text, Color::White, 255),
            dim: pick(p.text_dim, Color::DarkGray, 246),
            line: pick(p.line, Color::DarkGray, 237),
            warn: pick(p.warn, Color::Yellow, 215),
            error: pick(p.error, Color::LightRed, 203),
            bg: pick(p.background, Color::Black, 16),
        }
    }

    pub fn color_level(&self) -> ColorLevel {
        self.level
    }

    pub fn has_color(&self) -> bool {
        self.level != ColorLevel::None
    }

    pub fn s_accent(&self) -> Style {
        Style::new().fg(self.accent)
    }
    pub fn s_text(&self) -> Style {
        Style::new().fg(self.text)
    }
    pub fn s_dim(&self) -> Style {
        Style::new().fg(self.dim)
    }
    pub fn s_line(&self) -> Style {
        Style::new().fg(self.line)
    }
    pub fn s_warn(&self) -> Style {
        Style::new().fg(self.warn)
    }
    pub fn s_error(&self) -> Style {
        Style::new().fg(self.error)
    }
    pub fn s_bold(&self) -> Style {
        Style::new().fg(self.text).add_modifier(Modifier::BOLD)
    }

    /// Accent faded in from black: `t` in 0.0–1.0. Truecolor blends smoothly;
    /// other levels step dim → full.
    pub fn accent_fade(&self, t: f32) -> Style {
        self.fade(self.accent_rgb, self.accent, self.accent_dim, t)
    }

    /// Logo cream faded in from black (the emblem colour).
    pub fn emblem_fade(&self, t: f32) -> Style {
        self.fade(brand().palette.emblem, self.text, self.dim, t)
    }

    /// Text faded in from black.
    pub fn text_fade(&self, t: f32) -> Style {
        self.fade(brand().palette.text, self.text, self.dim, t)
    }

    fn fade(&self, rgb: Rgb, full: Color, half: Color, t: f32) -> Style {
        let t = t.clamp(0.0, 1.0);
        match self.level {
            ColorLevel::TrueColor => {
                let c = |v: u8| (f32::from(v) * t).round() as u8;
                Style::new().fg(Color::Rgb(c(rgb.0), c(rgb.1), c(rgb.2)))
            }
            ColorLevel::None => Style::new(),
            _ if t < 0.15 => Style::new().fg(self.bg),
            _ if t < 0.6 => Style::new().fg(half),
            _ => Style::new().fg(full),
        }
    }
}

/// Characters used for drawing at a given [`GlyphLevel`].
#[derive(Debug, Clone, Copy)]
pub struct Glyphs {
    pub level: GlyphLevel,
    pub gauge_on: char,
    pub gauge_tip: char,
    pub gauge_off: char,
    pub rule: char,
    pub dot: &'static str,
    pub live: &'static str,
    pub arrow: &'static str,
    pub emblem: &'static str,
    pub ok: &'static str,
    pub warn: &'static str,
    pub border: border::Set<'static>,
    /// 9 levels for per-core cells, empty → full.
    pub levels: [char; 9],
}

const ASCII_BORDER: border::Set<'static> = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

impl Glyphs {
    pub fn new(level: GlyphLevel) -> Self {
        match level {
            GlyphLevel::Ascii => Self {
                level,
                gauge_on: '=',
                gauge_tip: '>',
                gauge_off: '-',
                rule: '-',
                dot: "-",
                live: "*",
                arrow: ">",
                emblem: "^",
                ok: "ok",
                warn: "!!",
                border: ASCII_BORDER,
                levels: [' ', '.', '.', ':', ':', '=', '=', '#', '#'],
            },
            _ => Self {
                level,
                gauge_on: '━',
                gauge_tip: '╺',
                gauge_off: '─',
                rule: '─',
                dot: "·",
                live: "●",
                arrow: "▸",
                emblem: "▲",
                ok: "ok",
                warn: "warn",
                border: border::ROUNDED,
                levels: [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'],
            },
        }
    }

    pub fn braille(&self) -> bool {
        self.level == GlyphLevel::Full
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_is_reset() {
        let t = Theme::new(ThemeName::Phosphor, ColorLevel::None);
        assert_eq!(t.accent, Color::Reset);
        assert!(!t.has_color());
    }

    #[test]
    fn truecolor_uses_brand_palette() {
        let t = Theme::new(ThemeName::Phosphor, ColorLevel::TrueColor);
        let a = brand().theme("phosphor").accent;
        assert_eq!(t.accent, Color::Rgb(a.0, a.1, a.2));
        assert_eq!(t.accent_fade(0.0).fg, Some(Color::Rgb(0, 0, 0)));
        assert_eq!(t.accent_fade(1.0).fg, Some(t.accent));
    }

    #[test]
    fn themes_differ() {
        let a = Theme::new(ThemeName::Phosphor, ColorLevel::TrueColor).accent;
        let b = Theme::new(ThemeName::Mono, ColorLevel::TrueColor).accent;
        assert_ne!(a, b);
    }
}
