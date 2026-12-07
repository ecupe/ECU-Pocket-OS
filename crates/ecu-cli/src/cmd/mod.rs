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

/// Text from outside (USB device names, imported notes, file names) with
/// control characters removed, so it cannot inject terminal escape
/// sequences. `keep_lines` keeps newlines and tabs (for note bodies).
pub fn printable(s: &str, keep_lines: bool) -> String {
    s.chars()
        .filter(|c| !c.is_control() || (keep_lines && matches!(c, '\n' | '\t')))
        .collect()
}

/// A system program, found WITHOUT looking in the folder that holds ecu
/// (the drive): first the given absolute paths, then PATH minus ECU's own
/// folder, else the bare name.
pub fn system_tool(name: &str, preferred: &[&str]) -> std::path::PathBuf {
    use std::path::PathBuf;
    for p in preferred {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return pb;
        }
    }
    let own = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().and_then(|p| p.canonicalize().ok()));
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let is_own = own
                .as_ref()
                .is_some_and(|o| dir.canonicalize().ok().as_ref() == Some(o));
            let candidate = dir.join(name);
            if !is_own && candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from(name)
}

/// Write a file the user named (`--out`, `notes export`). Without `force`
/// it is created fresh (never overwriting, never following a link); with
/// `force` a link is refused and the file is replaced via temp + rename.
pub fn write_user_file(path: &std::path::Path, bytes: &[u8], force: bool) -> anyhow::Result<()> {
    use std::io::Write;
    let open_new = |p: &std::path::Path| {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(p)
    };
    if !force {
        let mut f = open_new(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                anyhow::anyhow!(
                    "{} already exists (use --force to overwrite)",
                    path.display()
                )
            } else {
                anyhow::anyhow!("cannot write {}: {e}", path.display())
            }
        })?;
        f.write_all(bytes)?;
        return Ok(());
    }
    ecu_platform::home::refuse_link(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.ecu-tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut f =
        open_new(&tmp).map_err(|e| anyhow::anyhow!("cannot write {}: {e}", tmp.display()))?;
    f.write_all(bytes)?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| anyhow::anyhow!("cannot write {}: {e}", path.display()))
}
