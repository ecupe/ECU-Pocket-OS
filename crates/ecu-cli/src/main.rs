//! `ecu` — ECU Pocket OS command-line entry point.
//!
//! Launched only by the user. With no command and an interactive terminal it
//! opens the dashboard; otherwise it runs one command and exits.

mod cli;
mod cmd;
mod context;
mod style;

use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, Cmd};
use crate::context::Context;

/// Process exit codes (documented in `ecu help`).
pub mod exit {
    pub const OK: u8 = 0;
    /// Command failed, or a checksum did not match.
    pub const FAILURE: u8 = 1;
    /// Invalid usage (clap also uses 2).
    pub const USAGE: u8 = 2;
    /// Command is planned for a later phase.
    pub const PLANNED: u8 = 3;
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let ctx = match Context::init(&cli) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ecu: {e:#}");
            return ExitCode::from(exit::FAILURE);
        }
    };
    log::info!(target: "ecu_cli", "start command={}", cli.command_name());

    let result = match &cli.command {
        None if ctx.caps.interactive() => cmd::dashboard::run(&ctx, &cli),
        None => cmd::help::run(&ctx, None),
        Some(Cmd::Dashboard) => cmd::dashboard::run(&ctx, &cli),
        Some(Cmd::Help { command }) => cmd::help::run(&ctx, command.as_deref()),
        Some(Cmd::Inspect(a)) => cmd::inspect::run(&ctx, a),
        Some(Cmd::Hardware(a)) => cmd::hardware::run(&ctx, a),
        Some(Cmd::Hash(a)) => cmd::hash::run(&ctx, a),
        Some(Cmd::Doctor(a)) => cmd::doctor::run(&ctx, a),
        Some(Cmd::Settings(a)) => cmd::settings::run(&ctx, a),
        Some(Cmd::Web(a)) => cmd::web::run(&ctx, a),
        Some(Cmd::Version(a)) => cmd::version::run(&ctx, a),
        Some(planned) => cmd::planned::run(&ctx, planned.name()),
    };

    let code = match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{} {e:#}", ctx.style.error("error:"));
            log::warn!(target: "ecu_cli", "command failed: {e}");
            exit::FAILURE
        }
    };
    log::logger().flush();
    ExitCode::from(code)
}
