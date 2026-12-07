//! Terminal capability probing.
//!
//! Heuristics only — terminals do not reliably report their abilities. Every
//! guess can be overridden by the user (`NO_COLOR`, `--no-color`, `--ascii`,
//! `ECU_GLYPHS`, `ECU_COLOR`).

use std::collections::HashMap;
use std::fmt;
use std::io::IsTerminal;

/// Colour depth the terminal is believed to support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorLevel {
    None,
    Basic,
    Ansi256,
    TrueColor,
}

impl fmt::Display for ColorLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "no colour",
            Self::Basic => "16 colours",
            Self::Ansi256 => "256 colours",
            Self::TrueColor => "truecolor",
        })
    }
}

/// Which character repertoire is safe to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlyphLevel {
    /// Plain ASCII only (`+-|#.`).
    Ascii,
    /// Box drawing and block elements (`─│╭▀▄█`), present in nearly every
    /// monospace font including Consolas.
    Basic,
    /// Everything in `Basic` plus braille patterns and extra symbols.
    Full,
}

impl fmt::Display for GlyphLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ascii => "ascii",
            Self::Basic => "unicode",
            Self::Full => "unicode+braille",
        })
    }
}

/// Probed terminal capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCaps {
    pub stdout_tty: bool,
    pub stdin_tty: bool,
    pub color: ColorLevel,
    pub glyphs: GlyphLevel,
}

impl TermCaps {
    /// Probe the real process (environment variables + TTY checks).
    pub fn detect() -> Self {
        // `vars_os` + lossy conversion: `vars()` panics on non-Unicode values.
        let env: HashMap<String, String> = std::env::vars_os()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.to_string_lossy().into_owned(),
                )
            })
            .collect();
        Self::from_env(
            &env,
            std::env::consts::OS,
            std::io::stdout().is_terminal(),
            std::io::stdin().is_terminal(),
        )
    }

    /// Deterministic probe from an environment map (for tests).
    pub fn from_env(
        env: &HashMap<String, String>,
        os: &str,
        stdout_tty: bool,
        stdin_tty: bool,
    ) -> Self {
        let get = |k: &str| env.get(k).map(String::as_str).unwrap_or("");
        let term = get("TERM");
        let is_windows_terminal = !get("WT_SESSION").is_empty();
        let term_program = get("TERM_PROGRAM");

        // ---- colour ----
        let color = if env.contains_key("NO_COLOR") || term == "dumb" {
            ColorLevel::None
        } else if let Some(forced) = parse_color(get("ECU_COLOR")) {
            forced
        } else if matches!(get("COLORTERM"), "truecolor" | "24bit") || is_windows_terminal {
            ColorLevel::TrueColor
        } else if os == "windows" {
            // Windows 10 1909+ conhost supports 24-bit colour via VT sequences.
            ColorLevel::TrueColor
        } else if term.contains("256color") {
            ColorLevel::Ansi256
        } else if term.is_empty() || term == "linux" || term.starts_with("vt") {
            ColorLevel::Basic
        } else {
            ColorLevel::Ansi256
        };

        // ---- glyphs ----
        let glyphs = if let Some(forced) = parse_glyphs(get("ECU_GLYPHS")) {
            forced
        } else if term == "dumb" {
            GlyphLevel::Ascii
        } else if os == "windows" {
            // Windows Terminal ships Cascadia (has braille); legacy conhost may
            // use Consolas or raster fonts, which lack braille patterns.
            if is_windows_terminal || !term_program.is_empty() {
                GlyphLevel::Full
            } else {
                GlyphLevel::Basic
            }
        } else if term == "linux" {
            // Linux virtual console: limited font, box drawing usually OK.
            GlyphLevel::Basic
        } else {
            let locale = [get("LC_ALL"), get("LC_CTYPE"), get("LANG")]
                .into_iter()
                .find(|v| !v.is_empty())
                .unwrap_or("")
                .to_ascii_uppercase();
            if locale.contains("UTF-8") || locale.contains("UTF8") || os == "macos" {
                GlyphLevel::Full
            } else if locale.is_empty() || locale == "C" || locale == "POSIX" {
                GlyphLevel::Ascii
            } else {
                GlyphLevel::Basic
            }
        };

        Self {
            stdout_tty,
            stdin_tty,
            color,
            glyphs,
        }
    }

    /// `true` when an interactive full-screen UI can run.
    pub fn interactive(&self) -> bool {
        self.stdout_tty && self.stdin_tty
    }

    /// Apply user overrides from CLI flags.
    pub fn with_overrides(mut self, no_color: bool, ascii: bool) -> Self {
        if no_color {
            self.color = ColorLevel::None;
        }
        if ascii {
            self.glyphs = GlyphLevel::Ascii;
        }
        self
    }
}

fn parse_color(v: &str) -> Option<ColorLevel> {
    match v.to_ascii_lowercase().as_str() {
        "none" | "0" | "off" => Some(ColorLevel::None),
        "basic" | "16" => Some(ColorLevel::Basic),
        "256" => Some(ColorLevel::Ansi256),
        "truecolor" | "24bit" => Some(ColorLevel::TrueColor),
        _ => None,
    }
}

fn parse_glyphs(v: &str) -> Option<GlyphLevel> {
    match v.to_ascii_lowercase().as_str() {
        "ascii" => Some(GlyphLevel::Ascii),
        "basic" | "unicode" => Some(GlyphLevel::Basic),
        "full" => Some(GlyphLevel::Full),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn windows_terminal_is_full() {
        let c = TermCaps::from_env(&env(&[("WT_SESSION", "abc")]), "windows", true, true);
        assert_eq!(c.color, ColorLevel::TrueColor);
        assert_eq!(c.glyphs, GlyphLevel::Full);
        assert!(c.interactive());
    }

    #[test]
    fn legacy_conhost_avoids_braille() {
        let c = TermCaps::from_env(&env(&[]), "windows", true, true);
        assert_eq!(c.glyphs, GlyphLevel::Basic);
    }

    #[test]
    fn no_color_wins() {
        let c = TermCaps::from_env(
            &env(&[("NO_COLOR", ""), ("COLORTERM", "truecolor")]),
            "linux",
            true,
            true,
        );
        assert_eq!(c.color, ColorLevel::None);
    }

    #[test]
    fn dumb_terminal_is_plain() {
        let c = TermCaps::from_env(&env(&[("TERM", "dumb")]), "linux", true, true);
        assert_eq!((c.color, c.glyphs), (ColorLevel::None, GlyphLevel::Ascii));
    }

    #[test]
    fn linux_utf8_xterm() {
        let c = TermCaps::from_env(
            &env(&[("TERM", "xterm-256color"), ("LANG", "en_US.UTF-8")]),
            "linux",
            true,
            true,
        );
        assert_eq!((c.color, c.glyphs), (ColorLevel::Ansi256, GlyphLevel::Full));
    }

    #[test]
    fn linux_c_locale_is_ascii() {
        let c = TermCaps::from_env(
            &env(&[("TERM", "xterm"), ("LANG", "C")]),
            "linux",
            true,
            true,
        );
        assert_eq!(c.glyphs, GlyphLevel::Ascii);
    }

    #[test]
    fn env_overrides_and_flags() {
        let c = TermCaps::from_env(
            &env(&[("ECU_GLYPHS", "ascii"), ("ECU_COLOR", "16")]),
            "macos",
            true,
            false,
        );
        assert_eq!((c.color, c.glyphs), (ColorLevel::Basic, GlyphLevel::Ascii));
        assert!(!c.interactive());

        let c = TermCaps::from_env(&env(&[]), "macos", true, true).with_overrides(true, true);
        assert_eq!((c.color, c.glyphs), (ColorLevel::None, GlyphLevel::Ascii));
    }
}
