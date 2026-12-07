//! Portable home resolution.
//!
//! ECU stores its own data (config, logs, later notes) only inside a *portable
//! home* that the user controls — normally the `ECU` folder on the USB drive.
//! Resolution order, first match wins:
//!
//! 1. An explicit override: the `--home <path>` flag, then the `ECU_HOME`
//!    environment variable.
//! 2. A marker file named [`MARKER_FILE`] in the executable's directory or up to
//!    [`MAX_PARENT_DEPTH`] parent directories (USB layout:
//!    `E:\ECU\bin\windows-x86_64\ecu.exe` with the marker at `E:\ECU\`).
//! 3. Otherwise [`HomeMode::Ephemeral`]: nothing is written anywhere.
//!
//! Resolution itself never writes. [`Home::ensure_data_dir`] is the only
//! function that creates anything, and only beneath the resolved home.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Name of the marker file that identifies a portable ECU home.
pub const MARKER_FILE: &str = "ecu.portable";

/// Name of the data folder inside the home.
pub const DATA_DIR: &str = "data";

/// Environment variable that overrides the home location.
pub const HOME_ENV: &str = "ECU_HOME";

/// How many directories above the executable's own directory are searched.
pub const MAX_PARENT_DEPTH: usize = 3;

/// How the home was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeMode {
    /// Set by `--home` or `ECU_HOME`.
    Override,
    /// Found via the `ecu.portable` marker next to (or above) the executable.
    Portable,
    /// No home: settings live in memory and nothing is written.
    Ephemeral,
}

impl HomeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Override => "OVERRIDE",
            Self::Portable => "PORTABLE",
            Self::Ephemeral => "EPHEMERAL",
        }
    }
}

impl fmt::Display for HomeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Where the override came from (for diagnostics).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeSource {
    Flag,
    Env,
    Marker(PathBuf),
    None,
}

/// Resolved portable home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub mode: HomeMode,
    pub source: HomeSource,
    /// The home folder. `None` in ephemeral mode.
    pub root: Option<PathBuf>,
}

/// Inputs to [`Home::resolve`], separated from the real process environment so
/// that resolution can be tested deterministically.
#[derive(Debug, Clone, Default)]
pub struct ResolveInputs {
    pub flag: Option<PathBuf>,
    pub env: Option<OsString>,
    pub exe: Option<PathBuf>,
}

impl ResolveInputs {
    /// Read the real process environment (`ECU_HOME`, `current_exe`).
    pub fn from_process(flag: Option<PathBuf>) -> Self {
        Self {
            flag,
            env: std::env::var_os(HOME_ENV).filter(|v| !v.is_empty()),
            exe: std::env::current_exe().ok(),
        }
    }
}

impl Home {
    /// Resolve using the real process environment.
    pub fn resolve_current(flag: Option<PathBuf>) -> Self {
        Self::resolve(&ResolveInputs::from_process(flag))
    }

    /// Pure resolution. Never writes to disk.
    pub fn resolve(inputs: &ResolveInputs) -> Self {
        if let Some(flag) = &inputs.flag {
            return Self {
                mode: HomeMode::Override,
                source: HomeSource::Flag,
                root: Some(absolutize(flag)),
            };
        }
        if let Some(env) = &inputs.env {
            return Self {
                mode: HomeMode::Override,
                source: HomeSource::Env,
                root: Some(absolutize(Path::new(env))),
            };
        }
        if let Some(marker) = inputs.exe.as_deref().and_then(find_marker) {
            let root = marker.parent().map(Path::to_path_buf);
            return Self {
                mode: HomeMode::Portable,
                source: HomeSource::Marker(marker),
                root,
            };
        }
        Self::ephemeral()
    }

    /// A home with no storage.
    pub fn ephemeral() -> Self {
        Self {
            mode: HomeMode::Ephemeral,
            source: HomeSource::None,
            root: None,
        }
    }

    /// `true` when ECU may persist data.
    pub fn is_persistent(&self) -> bool {
        self.root.is_some()
    }

    /// `<home>/data`, if there is a home.
    pub fn data_dir(&self) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join(DATA_DIR))
    }

    /// `<home>/data/config.toml`, if there is a home.
    pub fn config_path(&self) -> Option<PathBuf> {
        self.data_dir().map(|d| d.join("config.toml"))
    }

    /// `<home>/data/logs`, if there is a home.
    pub fn logs_dir(&self) -> Option<PathBuf> {
        self.data_dir().map(|d| d.join("logs"))
    }

    /// Create `<home>/data` (and the home itself in override mode) and check
    /// that it is writable. Returns the data dir. Errors in ephemeral mode.
    ///
    /// This is the only function in this crate that writes to disk.
    pub fn ensure_data_dir(&self) -> io::Result<PathBuf> {
        let data = self.data_dir().ok_or_else(|| {
            io::Error::new(io::ErrorKind::Unsupported, "ephemeral mode has no data dir")
        })?;
        fs::create_dir_all(&data)?;
        // Probe writability with a short-lived file inside our own data dir.
        let probe = data.join(".ecu-write-probe");
        fs::write(&probe, b"ok")?;
        fs::remove_file(&probe)?;
        Ok(data)
    }
}

/// Look for [`MARKER_FILE`] in the executable's directory and up to
/// [`MAX_PARENT_DEPTH`] parents. Returns the marker's path.
pub fn find_marker(exe: &Path) -> Option<PathBuf> {
    let mut dir = exe.parent()?;
    for _ in 0..=MAX_PARENT_DEPTH {
        let candidate = dir.join(MARKER_FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = dir.parent()?;
    }
    None
}

fn absolutize(p: &Path) -> PathBuf {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(p))
            .unwrap_or_else(|_| p.to_path_buf())
    };
    // Drop `.` components so `.\dev-home` displays as `...\dev-home`.
    joined
        .components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn layout(marker_at: Option<&str>) -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let exe_dir = tmp.path().join("ECU/bin/windows-x86_64");
        fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("ecu.exe");
        fs::write(&exe, b"").unwrap();
        if let Some(rel) = marker_at {
            fs::write(tmp.path().join(rel).join(MARKER_FILE), b"").unwrap();
        }
        (tmp, exe)
    }

    fn inputs(exe: &Path) -> ResolveInputs {
        ResolveInputs {
            exe: Some(exe.to_path_buf()),
            ..Default::default()
        }
    }

    #[test]
    fn marker_two_levels_up_is_usb_layout() {
        let (tmp, exe) = layout(Some("ECU"));
        let home = Home::resolve(&inputs(&exe));
        assert_eq!(home.mode, HomeMode::Portable);
        assert_eq!(home.root.as_deref(), Some(tmp.path().join("ECU").as_path()));
        assert_eq!(
            home.config_path().unwrap(),
            tmp.path().join("ECU/data/config.toml")
        );
    }

    #[test]
    fn marker_next_to_exe() {
        let (tmp, exe) = layout(Some("ECU/bin/windows-x86_64"));
        let home = Home::resolve(&inputs(&exe));
        assert_eq!(home.mode, HomeMode::Portable);
        assert_eq!(
            home.root.unwrap(),
            tmp.path().join("ECU/bin/windows-x86_64")
        );
    }

    #[test]
    fn marker_beyond_max_depth_is_ignored() {
        let tmp = TempDir::new().unwrap();
        let exe_dir = tmp.path().join("a/b/c/d/e");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::write(tmp.path().join("a").join(MARKER_FILE), b"").unwrap();
        // exe dir = e; parents searched: e, d, c, b  (depth 3) — `a` is too far.
        let home = Home::resolve(&inputs(&exe_dir.join("ecu")));
        assert_eq!(home.mode, HomeMode::Ephemeral);
    }

    #[test]
    fn no_marker_means_ephemeral_and_no_paths() {
        let (_tmp, exe) = layout(None);
        let home = Home::resolve(&inputs(&exe));
        assert_eq!(home.mode, HomeMode::Ephemeral);
        assert!(!home.is_persistent());
        assert!(home.data_dir().is_none());
        assert!(home.ensure_data_dir().is_err());
    }

    #[test]
    fn marker_directory_is_not_a_marker() {
        let (tmp, exe) = layout(None);
        fs::create_dir_all(tmp.path().join("ECU").join(MARKER_FILE)).unwrap();
        assert_eq!(Home::resolve(&inputs(&exe)).mode, HomeMode::Ephemeral);
    }

    #[test]
    fn flag_beats_env_beats_marker() {
        let (tmp, exe) = layout(Some("ECU"));
        let flag = tmp.path().join("flag-home");
        let env = tmp.path().join("env-home");

        let all = ResolveInputs {
            flag: Some(flag.clone()),
            env: Some(env.clone().into_os_string()),
            exe: Some(exe.clone()),
        };
        let h = Home::resolve(&all);
        assert_eq!(
            (h.mode, h.source, h.root),
            (HomeMode::Override, HomeSource::Flag, Some(flag))
        );

        let env_only = ResolveInputs { flag: None, ..all };
        let h = Home::resolve(&env_only);
        assert_eq!(
            (h.mode, h.source, h.root),
            (HomeMode::Override, HomeSource::Env, Some(env))
        );
    }

    #[test]
    fn relative_override_is_absolute_and_clean() {
        let h = Home::resolve(&ResolveInputs {
            flag: Some(PathBuf::from("./some/./home")),
            ..Default::default()
        });
        let root = h.root.unwrap();
        assert!(root.is_absolute());
        assert!(
            !root
                .components()
                .any(|c| matches!(c, std::path::Component::CurDir))
        );
        assert!(root.ends_with("some/home"));
    }

    #[test]
    fn resolve_does_not_write() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("not-created");
        let h = Home::resolve(&ResolveInputs {
            flag: Some(target.clone()),
            ..Default::default()
        });
        assert!(h.is_persistent());
        assert!(!target.exists(), "resolution must not create directories");
    }

    #[test]
    fn ensure_data_dir_creates_only_inside_home() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("home");
        let h = Home::resolve(&ResolveInputs {
            flag: Some(root.clone()),
            ..Default::default()
        });
        let data = h.ensure_data_dir().unwrap();
        assert_eq!(data, root.join(DATA_DIR));
        assert!(data.is_dir());
        // probe file is cleaned up
        assert_eq!(fs::read_dir(&data).unwrap().count(), 0);
    }
}
