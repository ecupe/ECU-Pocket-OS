//! # ecu-dev
//!
//! Offline developer utilities for ECU Pocket OS. Everything here is pure,
//! local and read-only with respect to the files it inspects.
//!
//! * [`json`]  — format, minify and validate JSON (key order preserved).
//! * [`xml`]   — format and validate XML.
//! * [`regex`] — test a regular expression against text.
//! * [`codec`] — base64, hex and URL (percent) encoding.
//! * [`files`] — read-only folder summary: sizes, largest files, types.

pub mod codec;
pub mod files;
pub mod json;
pub mod regex;
pub mod xml;

/// Largest input the in-memory tools accept (64 MiB).
pub const MAX_INPUT: usize = 64 * 1024 * 1024;

/// A location in text input, 1-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    /// Line and column (in characters) of a byte offset.
    pub fn of_offset(text: &str, offset: usize) -> Self {
        let offset = offset.min(text.len());
        let before = &text[..text.floor_char_boundary(offset)];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        Self { line, column }
    }
}

impl std::fmt::Display for Position {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions() {
        let t = "ab\ncdé\nf";
        assert_eq!(Position::of_offset(t, 0), Position { line: 1, column: 1 });
        assert_eq!(Position::of_offset(t, 3), Position { line: 2, column: 1 });
        assert_eq!(
            Position::of_offset(t, 7),
            Position { line: 2, column: 4 },
            "é is one column"
        );
        assert_eq!(Position::of_offset(t, 999).line, 3);
    }
}
