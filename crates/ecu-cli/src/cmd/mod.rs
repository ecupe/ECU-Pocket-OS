pub mod dashboard;
pub mod dev;
pub mod doctor;
pub mod hardware;
pub mod hash;
pub mod help;
pub mod home;
pub mod inspect;
pub mod notes;
pub mod planned;
pub mod sec;
pub mod settings;
pub mod version;
pub mod web;

/// The `network.enabled` opt-in. Returns an exit code (after explaining) if
/// network features are disabled, `None` if the command may proceed.
pub fn network_gate(ctx: &crate::context::Context) -> Option<u8> {
    if ctx.config.config.network.enabled {
        return None;
    }
    let s = &ctx.style;
    eprintln!(
        "{} network features are disabled (they are opt-in).",
        s.warn("disabled:")
    );
    if ctx.config.path.is_some() {
        eprintln!("Enable them with:  ecu settings set network.enabled true");
    } else {
        eprintln!(
            "ECU is in ephemeral mode, so the setting cannot be saved; run ECU from its portable folder."
        );
    }
    Some(crate::exit::REFUSED)
}

/// Result of a command: an exit code, or an error printed by `main`.
pub type CmdResult = anyhow::Result<u8>;
