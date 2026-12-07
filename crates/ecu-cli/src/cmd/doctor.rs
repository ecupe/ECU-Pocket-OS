use std::path::Path;

use ecu_hardware::{DiskInfo, HardwareSource, SysinfoSource, format_bytes};
use ecu_platform::{GlyphLevel, HomeMode};
use serde::Serialize;

use super::CmdResult;
use crate::cli::JsonArgs;
use crate::context::Context;
use crate::exit;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub area: &'static str,
    pub status: Status,
    pub detail: String,
}

fn check(area: &'static str, status: Status, detail: impl Into<String>) -> Check {
    Check {
        area,
        status,
        detail: detail.into(),
    }
}

pub fn run(ctx: &Context, args: &JsonArgs) -> CmdResult {
    let checks = gather(ctx);
    let failed = checks.iter().any(|c| c.status == Status::Fail);

    if args.json {
        println!("{}", serde_json::to_string_pretty(&checks)?);
    } else {
        let s = &ctx.style;
        println!(
            "{}\n",
            s.bold(&format!("ECU doctor {} v{}", s.dot(), ecu_core::VERSION))
        );
        for c in &checks {
            let mark = match c.status {
                Status::Ok => s.ok_mark(),
                Status::Warn => s.warn_mark(),
                Status::Fail => s.fail_mark(),
            };
            println!("  {mark}  {}{}", s.key(c.area, 17), c.detail);
        }
        let warns = checks.iter().filter(|c| c.status == Status::Warn).count();
        println!(
            "\n  {}",
            s.dim(&format!(
                "{} checks {} {} warning(s) {} {} failure(s) {} only ECU's own data folder was touched",
                checks.len(),
                s.dot(),
                warns,
                s.dot(),
                checks.iter().filter(|c| c.status == Status::Fail).count(),
                s.dot()
            ))
        );
    }
    Ok(if failed { exit::FAILURE } else { exit::OK })
}

fn gather(ctx: &Context) -> Vec<Check> {
    let mut out = vec![];

    out.push(check(
        "binary",
        Status::Ok,
        format!(
            "v{} {} {} {}",
            ecu_core::VERSION,
            ctx.platform.target_slug(),
            ctx.style.dot(),
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        ),
    ));

    // ---- home / storage ----
    match ctx.home.mode {
        HomeMode::Ephemeral => out.push(check(
            "portable home",
            Status::Warn,
            "none found — running ephemeral (place ecu.portable in the ECU folder)",
        )),
        mode => {
            let root = ctx.home.root.as_ref().expect("persistent home has a root");
            out.push(check(
                "portable home",
                Status::Ok,
                format!("{} {}", mode.label(), root.display()),
            ));
            match ctx.home.ensure_data_dir() {
                Ok(d) => out.push(check(
                    "data folder",
                    Status::Ok,
                    format!("{} writable", d.display()),
                )),
                Err(e) => out.push(check(
                    "data folder",
                    Status::Fail,
                    format!("not writable: {e}"),
                )),
            }
        }
    }

    if let Some(log) = &ctx.log_path {
        out.push(check("log file", Status::Ok, log.display().to_string()));
    }

    // ---- config ----
    match (&ctx.config.path, ctx.config.warnings.is_empty()) {
        (None, _) => out.push(check("config", Status::Ok, "defaults (ephemeral)")),
        (Some(p), true) => out.push(check(
            "config",
            Status::Ok,
            format!("{} valid", p.display()),
        )),
        (Some(_), false) => out.push(check(
            "config",
            Status::Warn,
            ctx.config.warnings.join("; "),
        )),
    }

    // ---- hardware / free space ----
    let snap = SysinfoSource::new().snapshot();
    if snap.cpu.logical_cores > 0 && snap.memory.total > 0 {
        out.push(check(
            "hardware access",
            Status::Ok,
            format!(
                "{} threads {} {} RAM",
                snap.cpu.logical_cores,
                ctx.style.dot(),
                format_bytes(snap.memory.total)
            ),
        ));
    } else {
        out.push(check(
            "hardware access",
            Status::Warn,
            "CPU or memory information unavailable",
        ));
    }
    out.push(if snap.temperatures.is_empty() {
        check(
            "sensors",
            Status::Ok,
            "temperatures not exposed (normal on Windows without admin)",
        )
    } else {
        check(
            "sensors",
            Status::Ok,
            format!("{} temperature sensor(s)", snap.temperatures.len()),
        )
    });
    if let Some(root) = &ctx.home.root {
        match disk_for(root, &snap.disks) {
            Some(d) => {
                let status = if d.available < 256 * 1024 * 1024 {
                    Status::Warn
                } else {
                    Status::Ok
                };
                out.push(check(
                    "free space",
                    status,
                    format!(
                        "{} free of {} on {} ({})",
                        format_bytes(d.available),
                        format_bytes(d.total),
                        d.mount_point,
                        d.file_system
                    ),
                ));
            }
            None => out.push(check(
                "free space",
                Status::Warn,
                "could not match the home to a volume",
            )),
        }
    }

    // ---- terminal ----
    let caps = ctx.caps;
    let size = ecu_tui::terminal_size()
        .map(|(w, h)| format!(" {} {w}x{h}", ctx.style.dot()))
        .unwrap_or_default();
    out.push(check(
        "terminal",
        if caps.glyphs == GlyphLevel::Ascii {
            Status::Warn
        } else {
            Status::Ok
        },
        format!(
            "{} {} {} {} {}{size}",
            caps.color,
            ctx.style.dot(),
            caps.glyphs,
            ctx.style.dot(),
            if caps.interactive() {
                "interactive"
            } else {
                "non-interactive"
            }
        ),
    ));

    // ---- web dashboard ----
    out.push(match super::web::locate(ctx) {
        Some(p) => check("web dashboard", Status::Ok, p.display().to_string()),
        None => check(
            "web dashboard",
            Status::Warn,
            "web/index.html not found next to this build",
        ),
    });

    // ---- privacy posture (static facts about this build) ----
    out.push(check(
        "privacy",
        Status::Ok,
        "no telemetry, no elevation, no host writes",
    ));
    out.push(if ctx.config.config.network.enabled {
        check(
            "network",
            Status::Ok,
            "enabled: only `ecu sec` sends packets, and only when you run it",
        )
    } else {
        check(
            "network",
            Status::Ok,
            "disabled (opt-in: ecu settings set network.enabled true)",
        )
    });
    out
}

/// Volume whose mount point is the longest prefix of `path`.
fn disk_for<'a>(path: &Path, disks: &'a [DiskInfo]) -> Option<&'a DiskInfo> {
    let norm = |s: &str| {
        let s = s.strip_prefix(r"\\?\").unwrap_or(s).replace('\\', "/");
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let target = norm(&path.display().to_string());
    disks
        .iter()
        .filter(|d| target.starts_with(&norm(&d.mount_point)))
        .max_by_key(|d| d.mount_point.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(mount: &str) -> DiskInfo {
        DiskInfo {
            mount_point: mount.into(),
            file_system: "fs".into(),
            kind: "SSD".into(),
            removable: false,
            total: 1,
            available: 1,
        }
    }

    #[test]
    fn longest_prefix_wins() {
        let disks = [disk("/"), disk("/media/usb")];
        let d = disk_for(Path::new("/media/usb/ECU"), &disks).unwrap();
        assert_eq!(d.mount_point, "/media/usb");
        let d = disk_for(Path::new("/home/me"), &disks).unwrap();
        assert_eq!(d.mount_point, "/");
    }
}
