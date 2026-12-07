//! `ecu home` — home lab profiles: SSH, web dashboards, port checks.
//!
//! Profiles live on the drive (data/homelab.toml) and never contain secrets.
//! Commands that touch the network (ssh, open, check) require the
//! `network.enabled` opt-in, like `ecu sec`.

use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};
use ecu_core::homelab::{HomeLab, HostKind, HostProfile};

use super::CmdResult;
use crate::cli::{HomeArgs, HomeCmd};
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &HomeArgs) -> CmdResult {
    let s = &ctx.style;
    let mut lab = HomeLab::load(&ctx.home)?;
    let default = HomeCmd::List { json: false };
    match args.command.as_ref().unwrap_or(&default) {
        HomeCmd::List { json } => {
            if *json {
                println!("{}", serde_json::to_string_pretty(&lab.hosts)?);
            } else if lab.hosts.is_empty() {
                println!(
                    "{}",
                    s.dim("no saved hosts yet: ecu home add pve root@192.168.1.10 --kind proxmox")
                );
            } else {
                for h in &lab.hosts {
                    let web = h
                        .web_url()
                        .map(|w| format!("  {}", s.dim(&w)))
                        .unwrap_or_default();
                    println!(
                        "  {}  {:<10} {}{}{web}",
                        s.accent(&format!("{:<14}", h.name)),
                        h.kind.as_str(),
                        h.destination(),
                        if h.port == 22 {
                            String::new()
                        } else {
                            format!(":{}", h.port)
                        }
                    );
                }
            }
        }
        HomeCmd::Show { name } => {
            let h = get(&lab, name)?;
            println!("{}", toml::to_string(h)?);
            println!(
                "{} ssh {}",
                s.dim("connects with:"),
                h.ssh_args(&[]).join(" ")
            );
        }
        HomeCmd::Add {
            name,
            target,
            kind,
            web,
            identity,
            note,
        } => {
            if !ctx.home.is_persistent() {
                eprintln!(
                    "{} host profiles are saved on the drive, but ECU is in ephemeral mode.",
                    s.warn("unavailable:")
                );
                return Ok(exit::REFUSED);
            }
            let (user, host, port) = HostProfile::parse_target(target)?;
            let kind = kind.unwrap_or(HostKind::Other);
            let profile = HostProfile {
                name: name.clone(),
                host,
                port: port.unwrap_or(22),
                user,
                kind,
                web: web.clone(),
                identity: identity.as_ref().map(|p| p.display().to_string()),
                note: note.clone(),
            };
            lab.add(profile)?;
            lab.save(&ctx.home)?;
            println!(
                "{} saved {} ({} profiles)",
                s.ok_mark(),
                s.accent(name),
                lab.hosts.len()
            );
            log::info!(target: "ecu_cli", "home profile saved count={}", lab.hosts.len());
        }
        HomeCmd::Rm { name } => {
            lab.remove(name)?;
            lab.save(&ctx.home)?;
            println!("{} removed {}", s.ok_mark(), s.accent(name));
        }
        HomeCmd::Ssh { name, command } => {
            if let Some(code) = super::network_gate(ctx) {
                return Ok(code);
            }
            let h = get(&lab, name)?;
            h.validate()?;
            let ssh = ssh_program()?;
            log::info!(target: "ecu_cli", "home ssh started");
            let status = Command::new(&ssh)
                .args(h.ssh_args(command))
                .status()
                .with_context(|| format!("could not start {}", ssh.display()))?;
            return Ok(status
                .code()
                .map(|c| c.clamp(0, 255) as u8)
                .unwrap_or(exit::FAILURE));
        }
        HomeCmd::Open { name } => {
            if let Some(code) = super::network_gate(ctx) {
                return Ok(code);
            }
            let h = get(&lab, name)?;
            let Some(url) = h.web_url() else {
                bail!("`{name}` has no web dashboard; add one with --web when saving it");
            };
            super::web::open_target(&url)?;
            println!("{} opened {}", s.ok_mark(), url);
        }
        HomeCmd::Check { name, timeout_ms } => {
            if let Some(code) = super::network_gate(ctx) {
                return Ok(code);
            }
            let hosts: Vec<&HostProfile> = match name {
                Some(n) => vec![get(&lab, n)?],
                None => lab.hosts.iter().collect(),
            };
            if hosts.is_empty() {
                println!("{}", s.dim("no saved hosts to check"));
                return Ok(exit::OK);
            }
            let timeout = Duration::from_millis((*timeout_ms).clamp(100, 10_000));
            let mut open_count = 0;
            let mut total = 0;
            for h in hosts {
                let mut parts = vec![];
                for (label, port) in h.check_ports() {
                    total += 1;
                    let result = probe(&h.host, port, timeout);
                    match result {
                        Ok(ms) => {
                            open_count += 1;
                            parts.push(format!("{}:{port} {} {ms} ms", label, s.accent("open")));
                        }
                        Err(why) => parts.push(format!("{}:{port} {}", label, s.dim(&why))),
                    }
                }
                println!(
                    "  {}  {}",
                    s.accent(&format!("{:<14}", h.name)),
                    parts.join("   ")
                );
            }
            log::info!(target: "ecu_cli", "home check ports={total} open={open_count}");
        }
    }
    Ok(exit::OK)
}

fn get<'a>(lab: &'a HomeLab, name: &str) -> anyhow::Result<&'a HostProfile> {
    lab.get(name)
        .with_context(|| format!("no saved host `{name}` (see `ecu home list`)"))
}

/// One TCP connect attempt: Ok(milliseconds) or a short reason.
fn probe(host: &str, port: u16, timeout: Duration) -> Result<u128, String> {
    let addrs: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|_| "name not found".to_owned())?
        .collect();
    let addr = addrs.first().ok_or("name not found")?;
    let start = Instant::now();
    match TcpStream::connect_timeout(addr, timeout) {
        Ok(_) => Ok(start.elapsed().as_millis()),
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Err("no answer".into()),
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Err("closed".into()),
        Err(_) => Err("unreachable".into()),
    }
}

/// The system OpenSSH client. On Windows by absolute path, so an `ssh.exe`
/// planted next to ecu.exe on the drive is never run.
fn ssh_program() -> anyhow::Result<PathBuf> {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let p = PathBuf::from(root)
            .join("System32")
            .join("OpenSSH")
            .join("ssh.exe");
        if p.is_file() {
            return Ok(p);
        }
        bail!(
            "the Windows OpenSSH client is not installed (Settings → System → Optional features → OpenSSH Client)"
        );
    }
    Ok(super::system_tool(
        "ssh",
        &[
            "/usr/bin/ssh",
            "/usr/local/bin/ssh",
            "/opt/homebrew/bin/ssh",
        ],
    ))
}
