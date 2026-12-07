use serde_json::json;

use super::CmdResult;
use crate::cli::JsonArgs;
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &JsonArgs) -> CmdResult {
    let home_root = ctx.home.root.as_ref().map(|p| p.display().to_string());
    let data_dir = ctx.home.data_dir().map(|p| p.display().to_string());
    let config = ctx.config.path.as_ref().map(|p| p.display().to_string());

    if args.json {
        let v = json!({
            "version": ecu_core::VERSION,
            "platform": {
                "os": ctx.platform.os.slug(),
                "arch": ctx.platform.arch.slug(),
                "family": ctx.platform.family,
                "target": ctx.platform.target_slug(),
            },
            "home": {
                "mode": ctx.home.mode.label().to_lowercase(),
                "root": home_root,
                "data_dir": data_dir,
                "config": config,
            },
            "terminal": {
                "interactive": ctx.caps.interactive(),
                "color": ctx.caps.color.to_string(),
                "glyphs": ctx.caps.glyphs.to_string(),
            },
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(exit::OK);
    }

    let s = &ctx.style;
    let d = s.dot();
    println!("{}\n", s.bold(&ecu_core::identity_line()));
    println!(
        "  {}{} {d} {}   {}",
        s.label("platform", 18),
        ctx.platform.os,
        ctx.platform.arch,
        s.dim(&format!("binary {}", ctx.platform.target_slug()))
    );
    println!(
        "  {}{}  {}",
        s.label("home", 18),
        s.accent(ctx.home.mode.label()),
        home_root
            .as_deref()
            .unwrap_or("none — nothing will be written")
    );
    if let Some(dd) = &data_dir {
        println!("  {}{dd}", s.label("data", 18));
    }
    if let Some(c) = &config {
        println!("  {}{c}", s.label("config", 18));
    }
    println!(
        "  {}{} {d} {} {d} {}",
        s.label("terminal", 18),
        ctx.caps.color,
        ctx.caps.glyphs,
        if ctx.caps.interactive() {
            "interactive"
        } else {
            "non-interactive"
        }
    );
    Ok(exit::OK)
}
