//! Personal notes stored on the portable drive as Markdown files:
//! `<home>/data/notes/<id>.md`. Plain files, so they stay readable without
//! ECU. Deleting moves a note to `notes/.trash/` instead of erasing it.
//!
//! Export/import uses a small JSON document (`"format": "ecu-notes"`) that the
//! offline browser dashboard can read and write too.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ecu_platform::Home;
use ecu_platform::home::refuse_link;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

pub const EXPORT_FORMAT: &str = "ecu-notes";
pub const EXPORT_VERSION: u32 = 1;
/// Largest single note accepted (1 MiB): notes are text, not file storage.
pub const MAX_NOTE_BYTES: usize = 1024 * 1024;
/// Most notes one import may add, and the largest export file read (64 MiB).
pub const MAX_IMPORT_NOTES: usize = 5_000;
pub const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

/// Summary of a note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteMeta {
    /// File name without `.md`; also the id used on the command line.
    pub id: String,
    pub title: String,
    /// Last modified, UNIX seconds.
    pub modified: u64,
    pub bytes: u64,
}

/// A note with its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    #[serde(flatten)]
    pub meta: NoteMeta,
    pub body: String,
}

/// A search hit: the note and its matching lines (1-based line numbers).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    pub meta: NoteMeta,
    pub lines: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

#[derive(Serialize, Deserialize)]
struct ExportDoc {
    format: String,
    version: u32,
    notes: Vec<ExportNote>,
}

#[derive(Serialize, Deserialize)]
struct ExportNote {
    id: String,
    title: String,
    #[serde(default)]
    modified: u64,
    body: String,
}

/// The notes folder of a portable home.
pub struct Notes {
    dir: PathBuf,
}

impl Notes {
    /// Open (creating if needed) `<home>/data/notes`. Errors in ephemeral mode.
    pub fn open(home: &Home) -> Result<Self> {
        let data = home.ensure_data_dir().map_err(|e| match home.data_dir() {
            None => CoreError::Ephemeral,
            Some(d) => CoreError::io(d, e),
        })?;
        let dir = data.join("notes");
        fs::create_dir_all(&dir).map_err(|e| CoreError::io(&dir, e))?;
        refuse_link(&dir).map_err(|e| CoreError::io(&dir, e))?;
        Ok(Self { dir })
    }

    /// Open the notes folder only if it already exists; never creates
    /// anything (used by the read-only dashboard view).
    pub fn open_existing(home: &Home) -> Option<Self> {
        let dir = home.data_dir()?.join("notes");
        (dir.is_dir() && !ecu_platform::home::is_link(&dir)).then_some(Self { dir })
    }

    /// Open an existing folder directly (tests, tools).
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// File path of a note id (validated: no separators, no traversal).
    pub fn path_of(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(CoreError::InvalidValue {
                key: "note".into(),
                value: id.into(),
                expected: "a note id from `ecu notes list`".into(),
            });
        }
        Ok(self.dir.join(format!("{id}.md")))
    }

    /// All notes, most recently modified first.
    pub fn list(&self) -> Result<Vec<NoteMeta>> {
        let mut out = vec![];
        let entries = fs::read_dir(&self.dir).map_err(|e| CoreError::io(&self.dir, e))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if path.extension().and_then(|e| e.to_str()) != Some("md") || !valid_id(id) {
                continue;
            }
            let Ok(m) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !m.is_file() {
                continue; // skip links and folders
            }
            let title = read_capped(&path)
                .map(|t| title_of(&t, id))
                .unwrap_or_else(|_| id.to_owned());
            out.push(NoteMeta {
                id: id.to_owned(),
                title,
                modified: mtime(&m),
                bytes: m.len(),
            });
        }
        out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn get(&self, id: &str) -> Result<Note> {
        let path = self.path_of(id)?;
        refuse_link(&path).map_err(|e| CoreError::io(&path, e))?;
        let body = read_capped(&path)?;
        let m = fs::metadata(&path).map_err(|e| CoreError::io(&path, e))?;
        Ok(Note {
            meta: NoteMeta {
                id: id.to_owned(),
                title: title_of(&body, id),
                modified: mtime(&m),
                bytes: m.len(),
            },
            body,
        })
    }

    /// Create a note. The id is derived from the title and made unique.
    pub fn create(&self, title: &str, body: &str) -> Result<NoteMeta> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CoreError::InvalidValue {
                key: "title".into(),
                value: String::new(),
                expected: "a title".into(),
            });
        }
        let base = slugify(title);
        let mut id = base.clone();
        let mut n = 2;
        while self.path_of(&id)?.exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        let text = if body.trim_start().starts_with("# ") {
            body.to_owned()
        } else {
            format!("# {title}\n\n{}", body.trim_end_matches('\n'))
                .trim_end()
                .to_owned()
                + "\n"
        };
        self.write_new(&id, &text)?;
        Ok(self.get(&id)?.meta)
    }

    /// Append text to the end of a note.
    pub fn append(&self, id: &str, text: &str) -> Result<NoteMeta> {
        let mut note = self.get(id)?;
        if !note.body.ends_with('\n') {
            note.body.push('\n');
        }
        note.body.push_str(text.trim_end_matches('\n'));
        note.body.push('\n');
        self.replace(id, &note.body)?;
        Ok(self.get(id)?.meta)
    }

    /// Case-insensitive search in titles and bodies.
    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
        let q = query.to_lowercase();
        let mut hits = vec![];
        for meta in self.list()? {
            let Ok(note) = self.get(&meta.id) else {
                continue;
            };
            let lines: Vec<(usize, String)> = note
                .body
                .lines()
                .enumerate()
                .filter(|(_, l)| l.to_lowercase().contains(&q))
                .map(|(i, l)| (i + 1, l.trim().to_owned()))
                .collect();
            if !lines.is_empty() || meta.title.to_lowercase().contains(&q) {
                hits.push(SearchHit { meta, lines });
            }
        }
        Ok(hits)
    }

    /// Move a note to `notes/.trash/` (recoverable). Returns the new path.
    pub fn remove(&self, id: &str) -> Result<PathBuf> {
        let path = self.path_of(id)?;
        refuse_link(&path).map_err(|e| CoreError::io(&path, e))?;
        if !path.is_file() {
            return Err(CoreError::io(
                &path,
                std::io::Error::from(std::io::ErrorKind::NotFound),
            ));
        }
        refuse_link(&self.dir).map_err(|e| CoreError::io(&self.dir, e))?;
        let trash = self.dir.join(".trash");
        fs::create_dir_all(&trash).map_err(|e| CoreError::io(&trash, e))?;
        // A junction or symlink planted at .trash would move the note elsewhere.
        refuse_link(&trash).map_err(|e| CoreError::io(&trash, e))?;
        if !fs::symlink_metadata(&trash)
            .map(|m| m.is_dir())
            .unwrap_or(false)
        {
            return Err(CoreError::io(
                &trash,
                std::io::Error::other("notes trash is not a folder"),
            ));
        }
        let dest = trash.join(format!("{id}-{}.md", now()));
        fs::rename(&path, &dest).map_err(|e| CoreError::io(&path, e))?;
        Ok(dest)
    }

    /// Export every note as an `ecu-notes` JSON document.
    pub fn export_json(&self) -> Result<String> {
        let mut notes = vec![];
        for meta in self.list()? {
            let n = self.get(&meta.id)?;
            notes.push(ExportNote {
                id: n.meta.id,
                title: n.meta.title,
                modified: n.meta.modified,
                body: n.body,
            });
        }
        let doc = ExportDoc {
            format: EXPORT_FORMAT.into(),
            version: EXPORT_VERSION,
            notes,
        };
        Ok(serde_json::to_string_pretty(&doc).expect("export serializes"))
    }

    /// Import an `ecu-notes` document. Existing notes are kept unless
    /// `overwrite` is set (then they are replaced, the old text going to trash).
    pub fn import_json(&self, json: &str, overwrite: bool) -> Result<ImportReport> {
        let bad = |why: String| CoreError::InvalidValue {
            key: "import".into(),
            value: why,
            expected: "an ecu-notes export".into(),
        };
        let doc: ExportDoc = serde_json::from_str(json).map_err(|e| bad(e.to_string()))?;
        if doc.format != EXPORT_FORMAT || doc.version > EXPORT_VERSION {
            return Err(bad(format!("format {} v{}", doc.format, doc.version)));
        }
        if doc.notes.len() > MAX_IMPORT_NOTES {
            return Err(bad(format!(
                "{} notes (the limit is {MAX_IMPORT_NOTES} per import)",
                doc.notes.len()
            )));
        }
        let mut report = ImportReport::default();
        for n in doc.notes {
            if n.body.len() > MAX_NOTE_BYTES {
                report.skipped += 1;
                continue;
            }
            let id = if valid_id(&n.id) {
                n.id
            } else {
                slugify(&n.title)
            };
            let path = self.path_of(&id)?;
            if path.exists() {
                if overwrite {
                    self.remove(&id)?;
                    self.write_new(&id, &n.body)?;
                    report.updated += 1;
                } else {
                    report.skipped += 1;
                }
            } else {
                self.write_new(&id, &n.body)?;
                report.added += 1;
            }
        }
        Ok(report)
    }

    /// Write a brand-new file; never follows or truncates an existing one.
    fn write_new(&self, id: &str, text: &str) -> Result<()> {
        if text.len() > MAX_NOTE_BYTES {
            return Err(CoreError::InvalidValue {
                key: "note".into(),
                value: format!("{} bytes", text.len()),
                expected: "at most 1 MiB".into(),
            });
        }
        let path = self.path_of(id)?;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| CoreError::io(&path, e))?;
        f.write_all(text.as_bytes())
            .map_err(|e| CoreError::io(&path, e))
    }

    /// Replace an existing note atomically (temp file + rename).
    fn replace(&self, id: &str, text: &str) -> Result<()> {
        let path = self.path_of(id)?;
        refuse_link(&path).map_err(|e| CoreError::io(&path, e))?;
        let tmp = self.dir.join(format!(".{id}.md.tmp"));
        let _ = fs::remove_file(&tmp);
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| CoreError::io(&tmp, e))?;
        f.write_all(text.as_bytes())
            .map_err(|e| CoreError::io(&tmp, e))?;
        drop(f);
        fs::rename(&tmp, &path).map_err(|e| CoreError::io(&path, e))
    }
}

/// Title: the first `# heading`, else the first non-empty line, else the id.
pub fn title_of(body: &str, id: &str) -> String {
    let first = body.lines().map(str::trim).find(|l| !l.is_empty());
    match first {
        Some(l) if l.starts_with('#') => l.trim_start_matches('#').trim().to_owned(),
        Some(l) => l.chars().take(80).collect(),
        None => id.to_owned(),
    }
}

/// File-name-safe id from a title: lowercase letters/digits joined by `-`,
/// at most 60 characters, never a Windows reserved device name.
pub fn slugify(title: &str) -> String {
    let mut s = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let mut s: String = s.trim_end_matches('-').chars().take(60).collect();
    s = s.trim_end_matches('-').to_owned();
    if s.is_empty() {
        s = "note".into();
    }
    const RESERVED: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if RESERVED.contains(&s.as_str()) {
        s = format!("note-{s}");
    }
    s
}

/// Ids are slugs: letters, digits and `-` only.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= 70
        && id.chars().all(|c| c.is_alphanumeric() || c == '-')
        && !id.starts_with('-')
        && !is_reserved_name(id)
}

/// Windows device names (CON, NUL, COM1, LPT¹, …) cannot be file names.
fn is_reserved_name(id: &str) -> bool {
    let l = id.to_lowercase();
    if matches!(l.as_str(), "con" | "prn" | "aux" | "nul") {
        return true;
    }
    let mut chars = l.chars();
    let prefix: String = chars.by_ref().take(3).collect();
    let rest: String = chars.collect();
    (prefix == "com" || prefix == "lpt")
        && matches!(
            rest.as_str(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
}

/// Read a note, refusing anything larger than MAX_NOTE_BYTES (a note file
/// replaced by something huge must not exhaust memory).
fn read_capped(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut buf = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_NOTE_BYTES as u64 + 1).read_to_string(&mut buf))
        .map_err(|e| CoreError::io(path, e))?;
    if buf.len() > MAX_NOTE_BYTES {
        return Err(CoreError::io(
            path,
            std::io::Error::other("note is larger than 1 MiB"),
        ));
    }
    Ok(buf)
}

fn mtime(m: &fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes() -> (tempfile::TempDir, Notes) {
        let d = tempfile::tempdir().unwrap();
        let n = Notes::at(d.path());
        (d, n)
    }

    #[test]
    fn slugs_and_ids() {
        assert_eq!(slugify("Proxmox: VLAN setup!"), "proxmox-vlan-setup");
        assert_eq!(slugify("Configuración Ñandú"), "configuración-ñandú");
        assert_eq!(slugify("   "), "note");
        assert_eq!(slugify("CON"), "note-con");
        assert_eq!(slugify(&"x".repeat(100)).len(), 60);
        assert!(valid_id("proxmox-2"));
        for bad in ["", "../x", "a/b", "a\\b", "-x", "a.b", "a b"] {
            assert!(!valid_id(bad), "{bad:?} accepted");
        }
    }

    #[test]
    fn create_get_list_append() {
        let (_d, n) = notes();
        let a = n.create("Home lab", "pve at 192.168.1.10").unwrap();
        assert_eq!((a.id.as_str(), a.title.as_str()), ("home-lab", "Home lab"));
        let b = n.create("Home lab", "second").unwrap();
        assert_eq!(b.id, "home-lab-2", "ids are unique");
        let note = n.get("home-lab").unwrap();
        assert_eq!(note.body, "# Home lab\n\npve at 192.168.1.10\n");
        n.append("home-lab", "router: 192.168.1.1").unwrap();
        assert!(
            n.get("home-lab")
                .unwrap()
                .body
                .ends_with("192.168.1.10\nrouter: 192.168.1.1\n")
        );
        assert_eq!(n.list().unwrap().len(), 2);
    }

    #[test]
    fn search_is_case_insensitive_with_line_numbers() {
        let (_d, n) = notes();
        n.create("Servers", "Proxmox on 10\nminecraft on 11")
            .unwrap();
        n.create("Other", "nothing here").unwrap();
        let hits = n.search("PROXMOX").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].lines, vec![(3, "Proxmox on 10".to_owned())]);
        assert_eq!(n.search("servers").unwrap().len(), 1, "title matches count");
    }

    #[test]
    fn remove_goes_to_trash() {
        let (d, n) = notes();
        n.create("Temp", "x").unwrap();
        let moved = n.remove("temp").unwrap();
        assert!(moved.starts_with(d.path().join(".trash")) && moved.is_file());
        assert!(n.list().unwrap().is_empty());
        assert!(n.get("temp").is_err());
    }

    #[test]
    fn traversal_is_rejected() {
        let (_d, n) = notes();
        assert!(n.get("../../secret").is_err());
        assert!(n.remove("..").is_err());
        assert!(n.path_of("a/b").is_err());
    }

    #[test]
    fn export_import_round_trip() {
        let (_d, a) = notes();
        a.create("One", "first").unwrap();
        a.create("Two", "second").unwrap();
        let json = a.export_json().unwrap();
        assert!(json.contains("\"format\": \"ecu-notes\""));

        let (_d2, b) = notes();
        assert_eq!(
            b.import_json(&json, false).unwrap(),
            ImportReport {
                added: 2,
                updated: 0,
                skipped: 0
            }
        );
        assert_eq!(b.get("one").unwrap().body, a.get("one").unwrap().body);
        assert_eq!(
            b.import_json(&json, false).unwrap().skipped,
            2,
            "existing notes kept"
        );
        assert_eq!(b.import_json(&json, true).unwrap().updated, 2);
        assert!(
            b.import_json("{\"format\":\"other\",\"version\":1,\"notes\":[]}", false)
                .is_err()
        );
        assert!(b.import_json("not json", false).is_err());
    }

    #[test]
    fn import_sanitises_hostile_ids() {
        let (d, n) = notes();
        let doc = r#"{"format":"ecu-notes","version":1,"notes":[{"id":"../../evil","title":"Evil note","body":"x"}]}"#;
        n.import_json(doc, false).unwrap();
        assert!(
            d.path().join("evil-note.md").is_file(),
            "id replaced by a slug of the title"
        );
        assert!(!d.path().parent().unwrap().join("evil.md").exists());
    }

    #[test]
    fn reserved_device_names_are_not_ids() {
        for bad in ["con", "NUL", "com1", "lpt9", "com\u{b9}"] {
            assert!(!valid_id(bad), "{bad} accepted");
        }
        assert!(valid_id("con-notes") && valid_id("com10") && valid_id("console"));
    }

    #[cfg(windows)]
    #[test]
    fn linked_trash_is_refused_and_note_stays() {
        let (d, n) = notes();
        n.create("Secret plans", "x").unwrap();
        let outside = tempfile::tempdir().unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(d.path().join(".trash"))
            .arg(outside.path())
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok);
        assert!(n.remove("secret-plans").is_err());
        assert!(d.path().join("secret-plans.md").is_file(), "note stays put");
        assert_eq!(
            fs::read_dir(outside.path()).unwrap().count(),
            0,
            "nothing moved through the junction"
        );
    }

    #[test]
    fn oversized_note_files_are_not_read_whole() {
        let (d, n) = notes();
        fs::write(d.path().join("huge.md"), vec![b'a'; MAX_NOTE_BYTES + 10]).unwrap();
        assert!(n.get("huge").is_err());
        assert_eq!(
            n.list().unwrap()[0].title,
            "huge",
            "listing still works, using the id as title"
        );
    }

    #[test]
    fn titles() {
        assert_eq!(title_of("# Hello\nbody", "x"), "Hello");
        assert_eq!(title_of("\n\nplain first line\n", "x"), "plain first line");
        assert_eq!(title_of("", "id"), "id");
    }
}
