use ecu_core::config::settings_catalogue;

use super::CmdResult;
use crate::cli::{SettingsAction, SettingsArgs};
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &SettingsArgs) -> CmdResult {
    let s = &ctx.style;
    match args.action.as_ref().unwrap_or(&SettingsAction::Show) {
        SettingsAction::Show => {
            match &ctx.config.path {
                Some(p) => println!("{}\n", s.dim(&p.display().to_string())),
                None => println!(
                    "{}\n",
                    s.warn("ephemeral mode — defaults in memory, nothing is saved")
                ),
            }
            for (key, allowed) in settings_catalogue() {
                let value = ctx.config.config.get(key)?;
                println!(
                    "  {:<16}{}  {}",
                    key,
                    s.accent(&format!("{value:<10}")),
                    s.dim(&allowed)
                );
            }
            Ok(exit::OK)
        }
        SettingsAction::Path => match &ctx.config.path {
            Some(p) => {
                println!("{}", p.display());
                Ok(exit::OK)
            }
            None => {
                eprintln!("{} ephemeral mode: no config file", s.warn("note:"));
                Ok(exit::FAILURE)
            }
        },
        SettingsAction::Get { key } => {
            println!("{}", ctx.config.config.get(key)?);
            Ok(exit::OK)
        }
        SettingsAction::Set { key, value } => {
            let mut loaded = ctx.config.clone();
            loaded.config.set(key, value)?;
            loaded.save()?;
            println!("{} {key} = {}", s.ok_mark(), loaded.config.get(key)?);
            log::info!(target: "ecu_cli", "setting changed key={key}");
            Ok(exit::OK)
        }
    }
}
