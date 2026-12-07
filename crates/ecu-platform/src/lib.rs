//! # ecu-platform
//!
//! Low-level, dependency-free platform facts for ECU Pocket OS:
//!
//! * [`os`]   — operating system / CPU architecture detection.
//! * [`home`] — portable home resolution (where ECU may store its own data).
//! * [`term`] — terminal capability probing (TTY, colour depth, glyph support).
//!
//! Nothing in this crate writes to the host except [`home::Home::ensure_data_dir`],
//! which only ever touches the resolved portable home.

pub mod home;
pub mod os;
pub mod term;

pub use home::{Home, HomeMode, MARKER_FILE};
pub use os::{Arch, OsFamily, PlatformInfo};
pub use term::{ColorLevel, GlyphLevel, TermCaps};
