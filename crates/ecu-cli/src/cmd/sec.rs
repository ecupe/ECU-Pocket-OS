//! `ecu sec` — opt-in security tools for networks you own.

use std::io::{IsTerminal, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecu_sec::sweep::sweep_blocking;
use ecu_sec::{IcmpProber, Ipv4Net, Prober, RangeClass, ScopePolicy, SecError, SweepConfig};
use serde_json::json;

use super::CmdResult;
use crate::cli::{HostsArgs, SecArgs, SecCmd};
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &SecArgs) -> CmdResult {
    match &args.command {
        SecCmd::Hosts(a) => hosts(ctx, a),
    }
}

fn hosts(ctx: &Context, args: &HostsArgs) -> CmdResult {
    let s = &ctx.style;

    // 1. Opt-in gate: nothing is sent unless the user enabled network features.
    if !ctx.config.config.network.enabled {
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
        return Ok(exit::REFUSED);
    }

    // 2. Parse and check the range before touching the network.
    let net: Ipv4Net = match args.cidr.parse() {
        Ok(n) => n,
        Err(e) => return Ok(report_error(ctx, &e)),
    };
    let config = SweepConfig {
        concurrency: args.concurrency,
        timeout: Duration::from_millis(args.timeout_ms),
        retries: args.retries,
    };
    let policy = ScopePolicy {
        allow_public: args.allow_public,
    };
    if let Err(e) = config
        .validate()
        .and_then(|()| policy.check(&net).map(drop))
    {
        return Ok(report_error(ctx, &e));
    }
    let class = policy.check(&net)?;
    if class == RangeClass::Public {
        eprintln!(
            "{} sweeping public range {net}. Only scan networks you own or are explicitly authorized to test.",
            s.warn("authorization:")
        );
    }

    // 3. ICMP back end (no elevation on any platform).
    let prober = match IcmpProber::new() {
        Ok(p) => Arc::new(p),
        Err(e) => return Ok(report_error(ctx, &e)),
    };

    let total = net.host_count();
    let show_progress = !args.json && std::io::stderr().is_terminal() && total > 1;
    if !args.json {
        eprintln!(
            "{}",
            s.dim(&format!(
                "sweeping {net} {d} {total} host{} {d} {} {d} {} parallel {d} timeout {} ms {d} {} retr{}",
                if total == 1 { "" } else { "s" },
                prober.method(),
                config.concurrency,
                args.timeout_ms,
                config.retries,
                if config.retries == 1 { "y" } else { "ies" },
                d = s.dot()
            ))
        );
    }

    let mut last_draw = Instant::now();
    let mut found = 0u64;
    let report = sweep_blocking(net, policy, prober, config, |r, done, total| {
        found += u64::from(r.up);
        if show_progress && (last_draw.elapsed() > Duration::from_millis(100) || done == total) {
            last_draw = Instant::now();
            let ratio = done as f64 / total as f64;
            eprint!("\r  {} {done}/{total}  {found} up ", s.gauge(ratio, 30));
            let _ = std::io::stderr().flush();
        }
    });
    if show_progress {
        eprint!("\r{}\r", " ".repeat(60));
    }
    let report = match report {
        Ok(r) => r,
        Err(e) => return Ok(report_error(ctx, &e)),
    };
    let up = report.responded().count();
    // Log counts only: never addresses (they describe the user's network).
    log::info!(target: "ecu_cli", "sec hosts prefix=/{} hosts={} up={} errors={}", net.prefix(), total, up, report.errors);

    if args.json {
        let results: Vec<_> = report.results.iter().filter(|r| args.all || r.up).collect();
        let v = json!({
            "cidr": net.to_string(),
            "class": report.class.to_string(),
            "method": report.method,
            "hosts_scanned": total,
            "responded": up,
            "errors": report.errors,
            "elapsed_ms": report.elapsed.as_millis() as u64,
            "results": results,
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(exit::OK);
    }

    for r in report.results.iter().filter(|r| args.all || r.up) {
        if r.up {
            let rtt = r.rtt_ms.unwrap_or(0.0);
            let rtt = if rtt < 1.0 {
                "<1 ms".to_owned()
            } else {
                format!("{rtt:.0} ms")
            };
            println!("  {:<16} {}  {:>7}", r.ip.to_string(), s.accent("up"), rtt);
        } else {
            println!("  {:<16} {}", r.ip.to_string(), s.dim("no reply"));
        }
    }
    let d = s.dot();
    let errors = if report.errors > 0 {
        format!(" {d} {} local error(s)", report.errors)
    } else {
        String::new()
    };
    eprintln!(
        "\n{}",
        s.dim(&format!(
            "{up} of {total} responded {d} {:.1}s{errors}",
            report.elapsed.as_secs_f64()
        ))
    );
    eprintln!(
        "{}",
        s.dim("hosts that block ICMP (many firewalls do) appear as no reply")
    );
    Ok(exit::OK)
}

fn report_error(ctx: &Context, e: &SecError) -> u8 {
    let s = &ctx.style;
    if e.is_policy() {
        eprintln!("{} {e}", s.warn("refused:"));
        exit::REFUSED
    } else if e.is_usage() {
        eprintln!("{} {e}", s.error("error:"));
        exit::USAGE
    } else {
        eprintln!("{} {e}", s.error("error:"));
        exit::FAILURE
    }
}
