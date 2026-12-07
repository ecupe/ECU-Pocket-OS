use ecu_core::commands::{find, planned_message};

use super::CmdResult;
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, name: &str) -> CmdResult {
    let info = find(name).expect("planned command is in the catalogue");
    eprintln!("{} {}", ctx.style.warn("planned:"), planned_message(info));
    eprintln!("{}", ctx.style.dim("See ROADMAP.md for the phase plan."));
    Ok(exit::PLANNED)
}
