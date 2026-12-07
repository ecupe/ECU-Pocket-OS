//! `ecu dev` — offline developer utilities, and `ecu files`.

use std::io::{IsTerminal, Read};
use std::path::Path;

use anyhow::{Context as _, bail};
use ecu_dev::{json, regex, xml};
use ecu_hardware::format_bytes;
use serde_json::json;

use super::CmdResult;
use crate::cli::{DevArgs, DevCmd, FilesArgs, InputArgs, JsonAction, XmlAction};
use crate::context::Context;
use crate::exit;

/// TEXT argument, `--file`, or piped stdin (in that order).
fn read_input(input: &InputArgs) -> anyhow::Result<Vec<u8>> {
    if let Some(text) = &input.text {
        return Ok(text.clone().into_bytes());
    }
    if let Some(path) = &input.file {
        let len = std::fs::metadata(path)
            .with_context(|| format!("cannot read {}", path.display()))?
            .len();
        if len > ecu_dev::MAX_INPUT as u64 {
            bail!(
                "{} is {}; the limit is {}",
                path.display(),
                format_bytes(len),
                format_bytes(ecu_dev::MAX_INPUT as u64)
            );
        }
        // metadata().len() is 0 for FIFOs and /dev files, so cap the read itself.
        let mut buf = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(ecu_dev::MAX_INPUT as u64 + 1).read_to_end(&mut buf))
            .with_context(|| format!("cannot read {}", path.display()))?;
        if buf.len() > ecu_dev::MAX_INPUT {
            bail!(
                "{} is larger than {}",
                path.display(),
                format_bytes(ecu_dev::MAX_INPUT as u64)
            );
        }
        return Ok(buf);
    }
    if !std::io::stdin().is_terminal() {
        let mut buf = Vec::new();
        std::io::stdin()
            .take(ecu_dev::MAX_INPUT as u64 + 1)
            .read_to_end(&mut buf)?;
        if buf.len() > ecu_dev::MAX_INPUT {
            bail!(
                "input is larger than {}",
                format_bytes(ecu_dev::MAX_INPUT as u64)
            );
        }
        return Ok(buf);
    }
    bail!("no input: give TEXT, --file <PATH>, or pipe data in")
}

fn read_text(input: &InputArgs) -> anyhow::Result<String> {
    let bytes = read_input(input)?;
    let text = String::from_utf8(bytes).context("input is not UTF-8 text")?;
    // Strip a UTF-8 byte-order mark (common in files saved by Windows editors).
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or(text))
}

pub fn run(ctx: &Context, args: &DevArgs) -> CmdResult {
    let s = &ctx.style;
    match &args.command {
        DevCmd::Json {
            action,
            input,
            indent,
        } => {
            let text = read_text(input)?;
            let result = match action {
                JsonAction::Format => json::format(&text, *indent).map(|o| println!("{o}")),
                JsonAction::Minify => json::minify(&text).map(|o| println!("{o}")),
                JsonAction::Validate => json::validate(&text).map(|v| {
                    println!(
                        "{} valid JSON {d} {} {d} depth {} {d} {} values",
                        s.ok_mark(),
                        v.root,
                        v.depth,
                        v.values,
                        d = s.dot()
                    )
                }),
            };
            if let Err(e) = result {
                eprintln!("{} {e}", s.fail_mark());
                return Ok(exit::FAILURE);
            }
        }
        DevCmd::Xml {
            action,
            input,
            indent,
        } => {
            let text = read_text(input)?;
            let result = match action {
                XmlAction::Format => xml::format(&text, *indent).map(|o| println!("{o}")),
                XmlAction::Validate => xml::validate(&text).map(|v| {
                    println!(
                        "{} well-formed XML {d} root <{}> {d} {} elements {d} depth {}",
                        s.ok_mark(),
                        v.root,
                        v.elements,
                        v.depth,
                        d = s.dot()
                    )
                }),
            };
            if let Err(e) = result {
                eprintln!("{} {e}", s.fail_mark());
                return Ok(exit::FAILURE);
            }
        }
        DevCmd::Regex {
            pattern,
            input,
            ignore_case,
            multi_line,
            limit,
            json,
        } => {
            let text = read_text(input)?;
            let opts = regex::Options {
                case_insensitive: *ignore_case,
                multi_line: *multi_line,
                limit: *limit,
            };
            let matches = match regex::test(pattern, &text, opts) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("{} invalid pattern: {e}", s.error("error:"));
                    return Ok(exit::USAGE);
                }
            };
            if *json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &json!({ "pattern": pattern, "matches": matches })
                    )?
                );
            } else {
                for m in &matches {
                    let groups: Vec<String> = m
                        .groups
                        .iter()
                        .map(|g| {
                            let label = g.name.clone().unwrap_or_else(|| g.index.to_string());
                            format!(
                                "{label}={}",
                                super::printable(g.text.as_deref().unwrap_or("∅"), false)
                            )
                        })
                        .collect();
                    println!(
                        "  {}  {}  {}",
                        s.dim(&format!("L{:<4}{:>6}..{:<6}", m.line, m.start, m.end)),
                        s.accent(&super::printable(&m.text, false)),
                        s.dim(&groups.join("  "))
                    );
                }
                eprintln!("{}", s.dim(&format!("{} match(es)", matches.len())));
            }
            // grep-like: exit 1 when nothing matched.
            return Ok(if matches.is_empty() {
                exit::FAILURE
            } else {
                exit::OK
            });
        }
        DevCmd::Encode { codec, input } => {
            let data = read_input(input)?;
            println!("{}", codec.encode(&data));
        }
        DevCmd::Decode {
            codec,
            input,
            out,
            force,
        } => {
            let text = read_text(input)?;
            let bytes = match codec.decode(&text) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("{} {e}", s.fail_mark());
                    return Ok(exit::FAILURE);
                }
            };
            match out {
                Some(path) => write_new(path, &bytes, *force)?,
                None => match String::from_utf8(bytes) {
                    Ok(t) => println!("{t}"),
                    Err(e) => {
                        eprintln!(
                            "{} decoded {} of binary data; write it to a file with --out <PATH>",
                            s.warn("binary:"),
                            format_bytes(e.as_bytes().len() as u64)
                        );
                        return Ok(exit::FAILURE);
                    }
                },
            }
        }
    }
    Ok(exit::OK)
}

/// Write decoded bytes to a file the user named; never overwrite unless --force.
fn write_new(path: &Path, bytes: &[u8], force: bool) -> anyhow::Result<()> {
    super::write_user_file(path, bytes, force)?;
    eprintln!(
        "wrote {} to {}",
        format_bytes(bytes.len() as u64),
        path.display()
    );
    Ok(())
}

pub fn files(ctx: &Context, args: &FilesArgs) -> CmdResult {
    let s = &ctx.style;
    let summary = ecu_dev::files::summarize(&args.path, args.top)
        .with_context(|| format!("cannot summarise {}", args.path.display()))?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(exit::OK);
    }
    println!(
        "{}\n  {} in {} files {d} {} folders{}\n",
        s.label("folder", 0),
        s.accent(&format_bytes(summary.bytes)),
        summary.files,
        summary.folders,
        if summary.truncated {
            s.warn("  (stopped early: very large tree)")
        } else {
            String::new()
        },
        d = s.dot()
    );
    println!("{}", s.label("largest files", 0));
    for f in &summary.largest {
        let rel = f.path.strip_prefix(&args.path).unwrap_or(&f.path);
        println!(
            "  {:>10}  {}",
            format_bytes(f.bytes),
            super::printable(&rel.display().to_string(), false)
        );
    }
    println!("\n{}", s.label("by type", 0));
    for t in &summary.by_type {
        let share = if summary.bytes == 0 {
            0.0
        } else {
            t.bytes as f64 / summary.bytes as f64
        };
        println!(
            "  {:<10} {} {:>10}  {}",
            t.extension,
            s.gauge(share, 20),
            format_bytes(t.bytes),
            s.dim(&format!("{} files", t.files))
        );
    }
    if summary.links_skipped + summary.unreadable > 0 {
        println!(
            "\n  {}",
            s.dim(&format!(
                "{} link(s) not followed {} {} unreadable",
                summary.links_skipped,
                s.dot(),
                summary.unreadable
            ))
        );
    }
    Ok(exit::OK)
}
