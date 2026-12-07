use anyhow::Context as _;
use ecu_hardware::SysinfoSource;

use super::CmdResult;
use crate::cli::Cli;
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, cli: &Cli) -> CmdResult {
    if !ctx.caps.interactive() {
        eprintln!(
            "{} the dashboard needs an interactive terminal — try `ecu help`",
            ctx.style.error("error:")
        );
        return Ok(exit::USAGE);
    }
    let options = ecu_tui::Options {
        platform: ctx.platform.clone(),
        home: ctx.home.clone(),
        config: ctx.config.clone(),
        caps: ctx.caps,
        skip_intro: cli.no_intro,
    };
    ecu_tui::run(options, Box::new(SysinfoSource::new())).context("dashboard")?;
    Ok(exit::OK)
}
