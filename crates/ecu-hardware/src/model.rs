use serde::{Deserialize, Serialize};

/// Operating system details reported at runtime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OsInfo {
    pub name: Option<String>,
    pub version: Option<String>,
    pub long_version: Option<String>,
    pub kernel: Option<String>,
    pub distribution_id: Option<String>,
}

/// CPU details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CpuInfo {
    pub brand: String,
    pub vendor: String,
    /// Architecture reported by the OS (may differ from the binary's under emulation).
    pub arch: String,
    pub logical_cores: usize,
    pub physical_cores: Option<usize>,
    pub frequency_mhz: Option<u64>,
    /// Overall usage in percent, if at least two samples were taken.
    pub usage_percent: Option<f32>,
    /// Per-logical-core usage in percent (empty until sampled twice).
    pub per_core_percent: Vec<f32>,
}

/// Memory figures in bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MemoryInfo {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

impl MemoryInfo {
    /// Used fraction 0.0–1.0.
    pub fn used_ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f64 / self.total as f64
        }
    }

    pub fn swap_ratio(&self) -> f64 {
        if self.swap_total == 0 {
            0.0
        } else {
            self.swap_used as f64 / self.swap_total as f64
        }
    }
}

/// One mounted volume (capacity only — contents are never read).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskInfo {
    pub mount_point: String,
    pub file_system: String,
    pub kind: String,
    pub removable: bool,
    pub total: u64,
    pub available: u64,
}

impl DiskInfo {
    pub fn used_ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.total - self.available.min(self.total)) as f64 / self.total as f64
        }
    }
}

/// A temperature sensor reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempReading {
    pub label: String,
    pub celsius: f32,
}

/// Everything ECU knows about the host at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HardwareSnapshot {
    /// `sysinfo` or `fixture:<name>`.
    pub source: String,
    pub os: OsInfo,
    pub uptime_secs: Option<u64>,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub disks: Vec<DiskInfo>,
    /// Empty when the OS does not expose sensors to unprivileged users.
    pub temperatures: Vec<TempReading>,
}

/// Human-readable binary size, e.g. `31.7 GiB`.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// Compact uptime, e.g. `3d 4h`, `3h 12m`, `42m`.
pub fn format_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, (secs % 86_400) / 3600, (secs % 3600) / 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(34_037_563_392), "31.7 GiB");
    }

    #[test]
    fn uptime() {
        assert_eq!(format_uptime(59), "0m");
        assert_eq!(format_uptime(11_520), "3h 12m");
        assert_eq!(format_uptime(273_600), "3d 4h");
    }

    #[test]
    fn ratios_handle_zero() {
        assert_eq!(MemoryInfo::default().used_ratio(), 0.0);
        let d = DiskInfo {
            mount_point: "/".into(),
            file_system: "ext4".into(),
            kind: "SSD".into(),
            removable: false,
            total: 100,
            available: 25,
        };
        assert!((d.used_ratio() - 0.75).abs() < 1e-9);
    }
}
