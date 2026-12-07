use clap::CommandFactory;
use ecu_core::commands::{COMMANDS, find};

use super::CmdResult;
use crate::cli::Cli;
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, command: Option<&str>) -> CmdResult {
    let s = &ctx.style;
    if let Some(name) = command {
        let mut root = Cli::command();
        return match root.find_subcommand_mut(name) {
            Some(sub) => {
                let mut sub = sub.clone().bin_name(format!("ecu {name}"));
                if let Some(info) = find(name).filter(|c| !c.available) {
                    println!(
                        "{}\n",
                        s.warn(&format!(
                            "planned for Phase {} — not available yet",
                            info.phase
                        ))
                    );
                }
                sub.print_long_help()?;
                Ok(exit::OK)
            }
            None => {
                eprintln!(
                    "{} unknown command `{name}` — run `ecu help` for the list",
                    s.error("error:")
                );
                Ok(exit::USAGE)
            }
        };
    }

    println!(
        "{}  {}",
        s.bold("MECU INTERACTIVE"),
        s.dim(&format!("ECU Pocket OS v{}", ecu_core::VERSION))
    );
    println!("{}\n", s.dim("Your digital toolkit. Everywhere."));
    println!("{} ecu [COMMAND] [OPTIONS]", s.label("usage", 10));
    println!(
        "{}\n",
        s.dim("           run `ecu` alone to open the interactive dashboard")
    );

    println!("{}", s.label("commands", 0));
    for c in COMMANDS.iter().filter(|c| c.available) {
        println!("  {}{}", s.accent(&format!("{:<11}", c.name)), c.summary);
    }
    println!("\n{}", s.label("planned", 0));
    for c in COMMANDS.iter().filter(|c| !c.available) {
        println!(
            "  {}{} {}",
            s.dim(&format!("{:<11}", c.name)),
            c.summary,
            s.dim(&format!("(Phase {})", c.phase))
        );
    }
    println!("\n{}", s.label("global options", 0));
    for (flag, text) in [
        ("--home <PATH>", "use this folder as the portable home"),
        ("--no-color", "disable colours (NO_COLOR is honoured too)"),
        ("--ascii", "plain ASCII drawing for basic terminals"),
        ("--no-intro", "skip the brand intro"),
    ] {
        println!("  {flag:<15}{text}");
    }
    println!("\n{}", s.label("exit codes", 0));
    println!(
        "  0 ok   1 failure or checksum mismatch   2 usage error   3 planned   4 disabled or refused"
    );
    println!(
        "\n{}",
        s.dim("`ecu help <command>` shows details for one command.")
    );
    Ok(exit::OK)
}
