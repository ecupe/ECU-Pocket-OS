//! `ecu notes` — personal notes stored on the portable drive.

use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context as _, bail};
use ecu_core::notes::Notes;
use ecu_hardware::format_bytes;

use super::CmdResult;
use crate::cli::{NotesArgs, NotesCmd};
use crate::context::Context;
use crate::exit;

pub fn run(ctx: &Context, args: &NotesArgs) -> CmdResult {
    let s = &ctx.style;
    let notes = match Notes::open(&ctx.home) {
        Ok(n) => n,
        Err(ecu_core::CoreError::Ephemeral) => {
            eprintln!(
                "{} notes are stored on the drive, but ECU is in ephemeral mode (no ecu.portable found).",
                s.warn("unavailable:")
            );
            return Ok(exit::REFUSED);
        }
        Err(e) => return Err(e.into()),
    };

    match args
        .command
        .as_ref()
        .unwrap_or(&NotesCmd::List { json: false })
    {
        NotesCmd::List { json } => {
            let list = notes.list()?;
            if *json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else if list.is_empty() {
                println!("{}", s.dim("no notes yet: ecu notes new \"My first note\""));
            } else {
                for n in &list {
                    println!(
                        "  {}  {}  {}",
                        s.accent(&format!("{:<28}", n.id)),
                        super::printable(&n.title, false),
                        s.dim(&format!(
                            "{} {} {}",
                            ecu_core::logging::rfc3339_utc(n.modified)
                                .replace('T', " ")
                                .trim_end_matches('Z'),
                            s.dot(),
                            format_bytes(n.bytes)
                        ))
                    );
                }
                eprintln!(
                    "{}",
                    s.dim(&format!(
                        "{} note(s) in {}",
                        list.len(),
                        notes.dir().display()
                    ))
                );
            }
        }
        NotesCmd::New { title, text, edit } => {
            let body = match text {
                Some(t) => t.clone(),
                None if !std::io::stdin().is_terminal() => read_stdin()?,
                None => String::new(),
            };
            let meta = notes.create(title, &body)?;
            println!("{} created {}", s.ok_mark(), s.accent(&meta.id));
            log::info!(target: "ecu_cli", "note created");
            if *edit {
                open_editor(&notes.path_of(&meta.id)?)?;
            }
        }
        NotesCmd::Show { id } => {
            let note = notes.get(id)?;
            let body = if std::io::stdout().is_terminal() {
                super::printable(&note.body, true)
            } else {
                note.body.clone()
            };
            print!("{body}");
            if !note.body.ends_with('\n') {
                println!();
            }
        }
        NotesCmd::Edit { id } => {
            let path = notes.path_of(id)?;
            if !path.is_file() {
                bail!("no note `{id}` (see `ecu notes list`)");
            }
            open_editor(&path)?;
        }
        NotesCmd::Append { id, text } => {
            let text = match text {
                Some(t) => t.clone(),
                None if !std::io::stdin().is_terminal() => read_stdin()?,
                None => bail!("nothing to append: give TEXT or pipe text in"),
            };
            notes.append(id, &text)?;
            println!("{} appended to {}", s.ok_mark(), s.accent(id));
        }
        NotesCmd::Search { query, json } => {
            let hits = notes.search(query)?;
            if *json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else {
                for h in &hits {
                    println!(
                        "{}  {}",
                        s.accent(&h.meta.id),
                        super::printable(&h.meta.title, false)
                    );
                    for (line, text) in h.lines.iter().take(5) {
                        println!(
                            "  {}  {}",
                            s.dim(&format!("{line:>4}")),
                            super::printable(text, false)
                        );
                    }
                }
                eprintln!("{}", s.dim(&format!("{} note(s) match", hits.len())));
            }
            return Ok(if hits.is_empty() {
                exit::FAILURE
            } else {
                exit::OK
            });
        }
        NotesCmd::Rm { id } => {
            let moved = notes.remove(id)?;
            println!(
                "{} moved {} to the notes trash ({})",
                s.ok_mark(),
                s.accent(id),
                moved.display()
            );
            log::info!(target: "ecu_cli", "note moved to trash");
        }
        NotesCmd::Export { file, force } => {
            let json = notes.export_json()?;
            super::write_user_file(file, json.as_bytes(), *force)?;
            println!(
                "{} exported {} note(s) to {}",
                s.ok_mark(),
                notes.list()?.len(),
                file.display()
            );
            eprintln!(
                "{}",
                s.dim("open it in the browser dashboard: web/index.html → Notes → Import")
            );
        }
        NotesCmd::Import { file, overwrite } => {
            let mut json = String::new();
            std::fs::File::open(file)
                .and_then(|f| {
                    f.take(ecu_core::notes::MAX_IMPORT_BYTES + 1)
                        .read_to_string(&mut json)
                })
                .with_context(|| format!("cannot read {}", file.display()))?;
            if json.len() as u64 > ecu_core::notes::MAX_IMPORT_BYTES {
                bail!(
                    "{} is larger than 64 MiB; that is not a notes export",
                    file.display()
                );
            }
            let r = notes.import_json(&json, *overwrite)?;
            println!(
                "{} imported: {} added {d} {} updated {d} {} skipped{}",
                s.ok_mark(),
                r.added,
                r.updated,
                r.skipped,
                if r.skipped > 0 && !overwrite {
                    "  (existing notes kept; --overwrite replaces them)"
                } else {
                    ""
                },
                d = s.dot()
            );
        }
    }
    Ok(exit::OK)
}

fn read_stdin() -> anyhow::Result<String> {
    let mut buf = String::new();
    std::io::stdin()
        .take(ecu_core::notes::MAX_NOTE_BYTES as u64 + 1)
        .read_to_string(&mut buf)
        .context("input is not UTF-8 text")?;
    Ok(buf)
}

/// Open a note in a text editor and wait for it to close. Windows: Notepad,
/// by absolute path (a planted notepad.exe next to ecu.exe is never used).
/// Elsewhere: $VISUAL, $EDITOR, then nano or vi.
fn open_editor(path: &std::path::Path) -> anyhow::Result<()> {
    let (program, args): (PathBuf, Vec<String>) = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        (
            PathBuf::from(root).join("System32").join("notepad.exe"),
            vec![],
        )
    } else {
        let chosen = ["VISUAL", "EDITOR"]
            .iter()
            .find_map(|v| std::env::var(v).ok().filter(|s| !s.trim().is_empty()));
        match chosen {
            // $EDITOR may carry flags, e.g. "code --wait".
            Some(cmd) => {
                let mut parts = cmd.split_whitespace().map(str::to_owned);
                let prog = parts.next().unwrap_or_default();
                (PathBuf::from(prog), parts.collect())
            }
            None => {
                let nano = super::system_tool("nano", &["/usr/bin/nano", "/bin/nano"]);
                if nano.is_absolute() {
                    (nano, vec![])
                } else {
                    (
                        super::system_tool("vi", &["/usr/bin/vi", "/bin/vi"]),
                        vec![],
                    )
                }
            }
        }
    };
    let status = Command::new(&program)
        .args(&args)
        .arg(path)
        .status()
        .with_context(|| format!("could not start the editor {}", program.display()))?;
    if !status.success() {
        bail!("the editor exited with {status}");
    }
    Ok(())
}
