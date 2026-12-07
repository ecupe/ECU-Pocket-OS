//! # ecu-core
//!
//! Application core shared by every ECU Pocket OS front end (CLI, TUI):
//!
//! * [`brand`]    — embedded brand identity, palette and Eagle emblem.
//! * [`config`]   — `config.toml` model, validation and persistence.
//! * [`hash`]     — streaming file checksums (SHA-256, SHA-512, BLAKE3).
//! * [`logging`]  — minimal structured file logger (portable home only).
//! * [`commands`] — the command catalogue and roadmap phases.
//! * [`error`]    — error types.

pub mod brand;
pub mod commands;
pub mod config;
pub mod error;
pub mod hash;
pub mod homelab;
pub mod logging;
pub mod notes;

pub use error::{CoreError, Result};

/// Crate version shared by the whole workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One-line identity string, e.g. `ECU Pocket OS v1.0.1 · MECU Interactive`.
pub fn identity_line() -> String {
    format!("ECU Pocket OS v{VERSION} · MECU Interactive")
}
