use serde_json::json;

use super::CmdResult;
use crate::cli::JsonArgs;
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &JsonArgs) -> CmdResult {
    let b = &ecu_core::brand::brand().identity;
    if args.json {
        let v = json!({
            "product": b.product,
            "studio": b.studio,
            "version": ecu_core::VERSION,
            "channel": b.channel,
            "target": ctx.platform.target_slug(),
            "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(exit::OK);
    }
    let s = &ctx.style;
    println!("{}", ecu_core::identity_line());
    println!(
        "{}",
        s.dim(&format!(
            "{} {} {} {} {}",
            b.channel,
            s.dot(),
            ctx.platform.target_slug(),
            s.dot(),
            if cfg!(debug_assertions) {
                "debug build"
            } else {
                "release build"
            }
        ))
    );
    Ok(exit::OK)
}
