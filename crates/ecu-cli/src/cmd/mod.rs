pub mod dashboard;
pub mod dev;
pub mod doctor;
pub mod hardware;
pub mod hash;
pub mod help;
pub mod inspect;
pub mod notes;
pub mod planned;
pub mod sec;
pub mod settings;
pub mod version;
pub mod web;

/// Result of a command: an exit code, or an error printed by `main`.
pub type CmdResult = anyhow::Result<u8>;
