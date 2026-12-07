use std::path::{Path, PathBuf};
use std::process::Command;

use super::CmdResult;
use crate::cli::WebArgs;
use crate::context::Context;
use crate::exit;

/// Find `web/index.html`: next to the portable home, or above the executable
/// (USB layout `ECU/bin/<target>/ecu` → `ECU/web`, dev layout
/// `target/debug/ecu` → `web`).
pub fn locate(ctx: &Context) -> Option<PathBuf> {
    let mut candidates = vec![];
    if let Some(root) = &ctx.home.root {
        candidates.push(root.join("web").join("index.html"));
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            let Some(d) = dir else { break };
            candidates.push(d.join("web").join("index.html"));
            dir = d.parent();
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn run(ctx: &Context, args: &WebArgs) -> CmdResult {
    let s = &ctx.style;
    let Some(index) = locate(ctx) else {
        eprintln!(
            "{} offline dashboard not found (expected web/index.html beside the ECU folder)",
            s.error("error:")
        );
        return Ok(exit::FAILURE);
    };
    let index = index.canonicalize().unwrap_or(index);
    println!("{}", display_path(&index));
    if args.open {
        open_target(&display_path(&index))?;
        eprintln!("{} handed to the default browser", s.ok_mark());
    } else {
        eprintln!(
            "{}",
            s.dim("open this file in any browser, or run `ecu web --open`")
        );
    }
    Ok(exit::OK)
}

fn display_path(p: &Path) -> String {
    // Strip the Windows verbatim prefix added by canonicalize.
    let s = p.display().to_string();
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    s.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(s)
}

/// Explicit, user-requested hand-off of a file path or http(s) URL to the
/// OS default handler (the browser).
pub fn open_target(target: &str) -> anyhow::Result<()> {
    let status = if cfg!(windows) {
        // Absolute path: a bare name would let a planted explorer.exe next to
        // ecu.exe on the drive run instead of the system one.
        let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Command::new(PathBuf::from(windir).join("explorer.exe"))
            .arg(target)
            .status()
    } else if cfg!(target_os = "macos") {
        Command::new(super::system_tool("open", &["/usr/bin/open"]))
            .arg(target)
            .status()
    } else {
        Command::new(super::system_tool(
            "xdg-open",
            &["/usr/bin/xdg-open", "/usr/local/bin/xdg-open"],
        ))
        .arg(target)
        .status()
    };
    // explorer.exe returns 1 even on success, so only spawn failures count.
    status
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("could not launch the browser: {e}"))
}
