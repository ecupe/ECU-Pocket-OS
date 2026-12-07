//! Minimal structured file logger.
//!
//! * Writes only to `<home>/data/logs/ecu.log` — never to the host.
//! * One line per event: `2026-12-06T14:32:00Z INFO target: message`.
//! * Rotates once at 1 MiB (`ecu.log` → `ecu.log.1`).
//! * Callers must not log file contents, credentials or hostnames.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::config::LogLevel;

/// Rotate when the log grows past this size.
pub const MAX_LOG_BYTES: u64 = 1024 * 1024;

struct FileLogger {
    level: LevelFilter,
    file: Mutex<File>,
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= self.level && metadata.target().starts_with("ecu")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format_line(
            now_unix(),
            record.level(),
            record.target(),
            &record.args().to_string(),
        );
        if let Ok(mut f) = self.file.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

/// Map the config log level to a `log` filter.
pub fn level_filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Off => LevelFilter::Off,
        LogLevel::Error => LevelFilter::Error,
        LogLevel::Warn => LevelFilter::Warn,
        LogLevel::Info => LevelFilter::Info,
        LogLevel::Debug => LevelFilter::Debug,
    }
}

/// Install the file logger writing into `logs_dir`. Returns the log path.
/// Does nothing (and returns `Ok(None)`) when the level is `off`.
pub fn init(logs_dir: &Path, level: LogLevel) -> std::io::Result<Option<PathBuf>> {
    let filter = level_filter(level);
    if filter == LevelFilter::Off {
        return Ok(None);
    }
    fs::create_dir_all(logs_dir)?;
    ecu_platform::home::refuse_link(logs_dir)?;
    let path = logs_dir.join("ecu.log");
    ecu_platform::home::refuse_link(&path)?;
    ecu_platform::home::refuse_link(&path.with_extension("log.1"))?;
    rotate_if_needed(&path)?;
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    let logger = FileLogger {
        level: filter,
        file: Mutex::new(file),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(filter);
    }
    Ok(Some(path))
}

fn rotate_if_needed(path: &Path) -> std::io::Result<()> {
    if fs::metadata(path)
        .map(|m| m.len() > MAX_LOG_BYTES)
        .unwrap_or(false)
    {
        fs::rename(path, path.with_extension("log.1"))?;
    }
    Ok(())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Format one log line (public for testing).
pub fn format_line(unix: u64, level: Level, target: &str, msg: &str) -> String {
    let msg = msg.replace(['\r', '\n'], " ");
    format!("{} {:<5} {target}: {msg}\n", rfc3339_utc(unix), level)
}

/// Format UNIX seconds as `YYYY-MM-DDTHH:MM:SSZ` (UTC) without a date crate.
pub fn rfc3339_utc(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339_utc(1_796_565_296), "2026-12-06T13:54:56Z");
    }

    #[test]
    fn lines_are_single_line() {
        let l = format_line(0, Level::Warn, "ecu_cli", "two\nlines");
        assert_eq!(l, "1970-01-01T00:00:00Z WARN  ecu_cli: two lines\n");
    }

    #[test]
    fn rotation() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ecu.log");
        fs::write(&p, vec![b'x'; (MAX_LOG_BYTES + 1) as usize]).unwrap();
        rotate_if_needed(&p).unwrap();
        assert!(!p.exists());
        assert!(dir.path().join("ecu.log.1").exists());
    }
}
