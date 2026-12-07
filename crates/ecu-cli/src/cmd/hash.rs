use std::io::{IsTerminal, Write};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use ecu_core::hash::{hash_file, normalize_hex, verify};
use serde_json::json;

use super::CmdResult;
use crate::cli::HashArgs;
use crate::context::Context;
use crate::exit;

/// Files larger than this show a progress line on stderr.
const PROGRESS_THRESHOLD: u64 = 16 * 1024 * 1024;

pub fn run(ctx: &Context, args: &HashArgs) -> CmdResult {
    let s = &ctx.style;
    let algo = args.algo.unwrap_or(ctx.config.config.hash_algorithm);

    if let Some(expected) = &args.verify {
        match normalize_hex(expected) {
            Some(hex) if hex.len() == algo.hex_len() => {}
            Some(hex) => anyhow::bail!(
                "expected digest has {} hex characters but {} digests have {}",
                hex.len(),
                algo.label(),
                algo.hex_len()
            ),
            None => anyhow::bail!("expected digest is not hexadecimal"),
        }
    }

    let size = std::fs::metadata(&args.file)
        .with_context(|| format!("cannot read {}", args.file.display()))?
        .len();
    let show_progress = !args.json && size > PROGRESS_THRESHOLD && std::io::stderr().is_terminal();
    let start = Instant::now();
    let mut last = Instant::now();
    let digest = hash_file(&args.file, algo, |done| {
        if show_progress && last.elapsed() > Duration::from_millis(120) {
            last = Instant::now();
            let pct = done as f64 / size.max(1) as f64;
            eprint!("\r  {} {:>5.1}%", s.gauge(pct, 30), pct * 100.0);
            let _ = std::io::stderr().flush();
        }
        true
    })
    .with_context(|| format!("cannot hash {}", args.file.display()))?;
    if show_progress {
        eprint!("\r{}\r", " ".repeat(44));
    }
    let elapsed = start.elapsed();

    let verified = args.verify.as_deref().map(|e| verify(e, &digest.digest));

    if args.json {
        let v = json!({
            "path": args.file.display().to_string(),
            "algorithm": algo.name(),
            "digest": digest.digest,
            "bytes": digest.bytes,
            "verified": verified,
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
    } else {
        // `<digest>  <file>` — the same layout as sha256sum / SHA256SUMS.
        println!("{}  {}", digest.digest, args.file.display());
        eprintln!(
            "{}",
            s.dim(&format!(
                "{} {} {} {} {:.2}s",
                algo.label(),
                s.dot(),
                ecu_hardware::format_bytes(digest.bytes),
                s.dot(),
                elapsed.as_secs_f64()
            ))
        );
        match verified {
            Some(true) => eprintln!("{} {}", s.ok_mark(), s.accent("checksum matches")),
            Some(false) => eprintln!("{} {}", s.fail_mark(), s.error("checksum DOES NOT match")),
            None => {}
        }
    }
    log::info!(target: "ecu_cli", "hash algo={} bytes={} verified={:?}", algo.name(), digest.bytes, verified);
    Ok(if verified == Some(false) {
        exit::FAILURE
    } else {
        exit::OK
    })
}
