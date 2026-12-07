//! Embedded brand identity: MECU INTERACTIVE (lead brand, Eagle logo) with
//! ECU as the product subname.
//!
//! Source files live in `assets/branding/` and are compiled into the binary,
//! so a portable build never needs to read them at runtime.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// Raw `brand.toml`, embedded at compile time.
pub const BRAND_TOML: &str = include_str!("../../../assets/branding/brand.toml");

/// Half-block rendition of the official MECU INTERACTIVE eagle emblem
/// (works with any Unicode font, including Consolas).
pub const EAGLE: &str = include_str!("../../../assets/branding/eagle.txt");

/// Braille rendition of the emblem (finer detail; needs braille glyphs).
pub const EAGLE_BRAILLE: &str = include_str!("../../../assets/branding/eagle-braille.txt");

/// Maximum emblem size so the intro fits an 80x24 terminal.
pub const EAGLE_MAX_COLS: usize = 44;
pub const EAGLE_MAX_ROWS: usize = 12;

/// 24-bit colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Parse `#RRGGBB`.
    pub fn parse(hex: &str) -> Option<Self> {
        let h = hex.strip_prefix('#')?;
        if h.len() != 6 || !h.is_ascii() {
            return None;
        }
        let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some(Self(c(0)?, c(2)?, c(4)?))
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        fn ch(v: u8) -> f64 {
            let c = f64::from(v) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * ch(self.0) + 0.7152 * ch(self.1) + 0.0722 * ch(self.2)
    }

    /// WCAG contrast ratio between two colours (1.0 – 21.0).
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Identity {
    pub studio: String,
    pub studio_short: String,
    pub product: String,
    pub subname: String,
    pub product_line: String,
    pub tagline: String,
    pub channel: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawPalette {
    background: String,
    surface: String,
    line: String,
    text: String,
    text_dim: String,
    emblem: String,
    warn: String,
    error: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawTheme {
    accent: String,
    accent_dim: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RawBrand {
    identity: Identity,
    palette: RawPalette,
    themes: BTreeMap<String, RawTheme>,
}

/// Shared neutral colours.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub line: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    /// Cream used by the official logo.
    pub emblem: Rgb,
    pub warn: Rgb,
    pub error: Rgb,
}

/// Per-theme accent colours.
#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub accent: Rgb,
    pub accent_dim: Rgb,
}

/// Parsed brand.
#[derive(Debug, Clone)]
pub struct Brand {
    pub identity: Identity,
    pub palette: Palette,
    pub themes: BTreeMap<String, ThemeColors>,
}

impl Brand {
    /// Parse a `brand.toml` document.
    pub fn parse(src: &str) -> Result<Self, String> {
        let raw: RawBrand = toml::from_str(src).map_err(|e| e.to_string())?;
        let rgb =
            |name: &str, v: &str| Rgb::parse(v).ok_or_else(|| format!("bad colour {name} = {v}"));
        let p = &raw.palette;
        let palette = Palette {
            background: rgb("background", &p.background)?,
            surface: rgb("surface", &p.surface)?,
            line: rgb("line", &p.line)?,
            text: rgb("text", &p.text)?,
            text_dim: rgb("text_dim", &p.text_dim)?,
            emblem: rgb("emblem", &p.emblem)?,
            warn: rgb("warn", &p.warn)?,
            error: rgb("error", &p.error)?,
        };
        let mut themes = BTreeMap::new();
        for (name, t) in raw.themes {
            themes.insert(
                name.clone(),
                ThemeColors {
                    accent: rgb(&format!("{name}.accent"), &t.accent)?,
                    accent_dim: rgb(&format!("{name}.accent_dim"), &t.accent_dim)?,
                },
            );
        }
        Ok(Self {
            identity: raw.identity,
            palette,
            themes,
        })
    }

    /// Accent colours for a theme, falling back to `phosphor`.
    pub fn theme(&self, name: &str) -> ThemeColors {
        self.themes
            .get(name)
            .or_else(|| self.themes.get("phosphor"))
            .copied()
            .unwrap_or(ThemeColors {
                accent: Rgb(0x3D, 0xFF, 0x8A),
                accent_dim: Rgb(0x1E, 0x80, 0x48),
            })
    }
}

/// The embedded brand, parsed once.
pub fn brand() -> &'static Brand {
    static BRAND: OnceLock<Brand> = OnceLock::new();
    BRAND.get_or_init(|| Brand::parse(BRAND_TOML).expect("embedded brand.toml must be valid"))
}

/// Emblem lines (trailing blank lines removed). `braille` selects the
/// higher-detail rendition.
pub fn eagle_lines(braille: bool) -> Vec<&'static str> {
    let src = if braille { EAGLE_BRAILLE } else { EAGLE };
    let mut lines: Vec<&str> = src.lines().collect();
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    lines
}

/// Width of an emblem rendition in terminal cells.
pub fn eagle_width(braille: bool) -> usize {
    eagle_lines(braille)
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_brand_parses_with_lead_brand_and_subname() {
        let b = brand();
        assert_eq!(b.identity.studio, "MECU INTERACTIVE");
        assert_eq!(b.identity.subname, "ECU");
        assert_eq!(b.identity.product_line, "ECU · POCKET OS");
        for t in ["phosphor", "mono", "neutral"] {
            assert!(b.themes.contains_key(t), "missing theme {t}");
        }
    }

    #[test]
    fn palette_meets_wcag_aa_on_black() {
        let b = brand();
        let bg = b.palette.background;
        let mut checks = vec![
            ("text", b.palette.text),
            ("text_dim", b.palette.text_dim),
            ("emblem", b.palette.emblem),
            ("warn", b.palette.warn),
            ("error", b.palette.error),
        ];
        for (n, t) in &b.themes {
            checks.push((n.as_str(), t.accent));
        }
        for (name, c) in checks {
            let ratio = c.contrast(bg);
            assert!(ratio >= 4.5, "{name} contrast {ratio:.2} < 4.5");
        }
    }

    #[test]
    fn eagle_fits_an_80x24_terminal() {
        for braille in [false, true] {
            let lines = eagle_lines(braille);
            assert!(!lines.is_empty());
            assert!(
                lines.len() <= EAGLE_MAX_ROWS,
                "eagle is {} rows",
                lines.len()
            );
            let w = eagle_width(braille);
            assert!(w <= EAGLE_MAX_COLS, "eagle is {w} cols");
        }
    }

    #[test]
    fn renditions_use_expected_glyphs() {
        assert!(
            EAGLE
                .chars()
                .all(|c| matches!(c, ' ' | '\n' | '▀' | '▄' | '█'))
        );
        assert!(
            EAGLE_BRAILLE
                .chars()
                .all(|c| c == ' ' || c == '\n' || ('\u{2800}'..='\u{28FF}').contains(&c))
        );
    }

    #[test]
    fn rgb_parse() {
        assert_eq!(Rgb::parse("#3DFF8A"), Some(Rgb(0x3D, 0xFF, 0x8A)));
        assert_eq!(Rgb::parse("3DFF8A"), None);
        assert_eq!(Rgb::parse("#3DFF8"), None);
        assert!((Rgb(255, 255, 255).contrast(Rgb(0, 0, 0)) - 21.0).abs() < 0.01);
    }

    #[test]
    fn unknown_theme_falls_back() {
        let t = brand().theme("nope");
        assert_eq!(t.accent, brand().theme("phosphor").accent);
    }
}
