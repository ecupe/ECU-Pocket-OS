//! Read-only folder summary: total size, largest files, sizes by type.
//!
//! Never follows symbolic links or junctions, never opens file contents,
//! and stops after [`MAX_ENTRIES`] entries so a huge tree cannot stall ECU.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Hard stop for very large trees.
pub const MAX_ENTRIES: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TypeTotal {
    /// Lowercase extension without the dot, or `(none)`.
    pub extension: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderSummary {
    pub root: PathBuf,
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    /// Largest files, biggest first.
    pub largest: Vec<FileEntry>,
    /// Extensions by total size, biggest first.
    pub by_type: Vec<TypeTotal>,
    /// Links and junctions that were skipped (not followed).
    pub links_skipped: u64,
    /// Entries that could not be read (permissions etc.).
    pub unreadable: u64,
    /// Folders on other filesystems (network shares, /proc…) that were not
    /// entered (Linux/macOS).
    pub other_filesystems_skipped: u64,
    /// `true` if MAX_ENTRIES was reached.
    pub truncated: bool,
}

/// Summarise `root`, keeping the `top` largest files and extensions.
pub fn summarize(root: &Path, top: usize) -> std::io::Result<FolderSummary> {
    let meta = fs::symlink_metadata(root)?;
    if !meta.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a folder",
        ));
    }
    let mut s = FolderSummary {
        root: root.to_path_buf(),
        files: 0,
        folders: 0,
        bytes: 0,
        largest: vec![],
        by_type: vec![],
        links_skipped: 0,
        unreadable: 0,
        other_filesystems_skipped: 0,
        truncated: false,
    };
    #[cfg(unix)]
    let root_dev = std::os::unix::fs::MetadataExt::dev(&meta);
    let mut types: HashMap<String, (u64, u64)> = HashMap::new();
    // Only the `top` largest files are kept: memory stays proportional to
    // `top`, not to the size of the tree.
    let mut largest: BinaryHeap<Reverse<(u64, PathBuf)>> = BinaryHeap::new();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;

    'walk: while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            s.unreadable += 1;
            continue;
        };
        for entry in entries {
            seen += 1;
            if seen > MAX_ENTRIES {
                s.truncated = true;
                break 'walk;
            }
            let Ok(entry) = entry else {
                s.unreadable += 1;
                continue;
            };
            let path = entry.path();
            // DirEntry::metadata does not follow links (junctions report as links too).
            let Ok(m) = entry.metadata() else {
                s.unreadable += 1;
                continue;
            };
            let ft = m.file_type();
            if ft.is_symlink() {
                s.links_skipped += 1;
            } else if ft.is_dir() {
                #[cfg(unix)]
                if std::os::unix::fs::MetadataExt::dev(&m) != root_dev {
                    s.other_filesystems_skipped += 1;
                    continue;
                }
                s.folders += 1;
                stack.push(path);
            } else if ft.is_file() {
                let len = m.len();
                s.files += 1;
                s.bytes += len;
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_else(|| "(none)".into());
                let t = types.entry(ext).or_default();
                t.0 += 1;
                t.1 += len;
                largest.push(Reverse((len, path)));
                if largest.len() > top {
                    largest.pop();
                }
            }
        }
    }

    let mut all: Vec<FileEntry> = largest
        .into_iter()
        .map(|Reverse((bytes, path))| FileEntry { path, bytes })
        .collect();
    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    s.largest = all;
    let mut by_type: Vec<TypeTotal> = types
        .into_iter()
        .map(|(extension, (files, bytes))| TypeTotal {
            extension,
            files,
            bytes,
        })
        .collect();
    by_type.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| a.extension.cmp(&b.extension))
    });
    by_type.truncate(top);
    s.by_type = by_type;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarises_a_tree() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        fs::write(d.path().join("big.iso"), vec![0u8; 5000]).unwrap();
        fs::write(d.path().join("a/notes.TXT"), b"hello").unwrap();
        fs::write(d.path().join("a/b/more.txt"), vec![1u8; 100]).unwrap();
        fs::write(d.path().join("a/b/README"), b"x").unwrap();
        let s = summarize(d.path(), 10).unwrap();
        assert_eq!((s.files, s.folders, s.bytes), (4, 2, 5106));
        assert_eq!(s.largest[0].bytes, 5000);
        assert!(s.largest[0].path.ends_with("big.iso"));
        let txt = s.by_type.iter().find(|t| t.extension == "txt").unwrap();
        assert_eq!(
            (txt.files, txt.bytes),
            (2, 105),
            "extensions are case-insensitive"
        );
        assert!(s.by_type.iter().any(|t| t.extension == "(none)"));
        assert!(!s.truncated);
    }

    #[test]
    fn top_limits_lists() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..5 {
            fs::write(d.path().join(format!("f{i}.bin")), vec![0u8; i * 10]).unwrap();
        }
        let s = summarize(d.path(), 2).unwrap();
        assert_eq!(s.largest.len(), 2);
        assert_eq!(s.largest[0].bytes, 40);
    }

    #[test]
    fn files_are_not_folders() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x");
        fs::write(&f, b"1").unwrap();
        assert!(summarize(&f, 5).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn junctions_are_not_followed() {
        let d = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.bin"), vec![0u8; 999]).unwrap();
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(d.path().join("link"))
            .arg(outside.path())
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let s = summarize(d.path(), 5).unwrap();
        assert_eq!((s.files, s.links_skipped), (0, 1));
    }
}
