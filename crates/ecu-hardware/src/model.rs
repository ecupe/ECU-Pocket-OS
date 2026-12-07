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

/// A graphics adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: Option<String>,
    /// Dedicated memory in bytes, when the OS reports it.
    pub memory_total: Option<u64>,
}

/// Charging state of a battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    Empty,
    Paused,
    Unknown,
}

/// A battery (laptops, handhelds such as the Steam Deck).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryInfo {
    /// State of charge, 0–100.
    pub percent: f32,
    pub state: BatteryState,
    /// Estimated seconds until empty (discharging) or full (charging).
    pub time_remaining_secs: Option<u64>,
}

/// A USB device, as listed by the OS. Read-only: devices are never opened,
/// and serial numbers are deliberately not collected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsbDevice {
    pub vendor_id: u16,
    pub product_id: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}

impl UsbDevice {
    /// `VVVV:PPPP` as used by lsusb and Device Manager.
    pub fn id(&self) -> String {
        format!("{:04x}:{:04x}", self.vendor_id, self.product_id)
    }

    /// Best human-readable name.
    pub fn display_name(&self) -> String {
        match (&self.manufacturer, &self.product) {
            (Some(m), Some(p)) if !p.starts_with(m.as_str()) => format!("{m} {p}"),
            (_, Some(p)) => p.clone(),
            (Some(m), None) => m.clone(),
            (None, None) => "unnamed device".into(),
        }
    }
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
    #[serde(default)]
    pub gpus: Vec<GpuInfo>,
    /// `None` on machines without a battery.
    #[serde(default)]
    pub battery: Option<BatteryInfo>,
    #[serde(default)]
    pub usb: Vec<UsbDevice>,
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
    fn usb_names_and_ids() {
        let d = |m: Option<&str>, p: Option<&str>| UsbDevice {
            vendor_id: 0x046d,
            product_id: 0xc52b,
            manufacturer: m.map(Into::into),
            product: p.map(Into::into),
        };
        assert_eq!(d(None, None).id(), "046d:c52b");
        assert_eq!(
            d(Some("Logitech"), Some("USB Receiver")).display_name(),
            "Logitech USB Receiver"
        );
        assert_eq!(
            d(Some("Logitech"), Some("Logitech Receiver")).display_name(),
            "Logitech Receiver"
        );
        assert_eq!(d(None, None).display_name(), "unnamed device");
    }

    #[test]
    fn older_fixtures_without_new_fields_still_load() {
        let json = r#"{"source":"","os":{},"uptime_secs":null,"cpu":{"brand":"x","vendor":"x","arch":"x",
            "logical_cores":1,"physical_cores":null,"frequency_mhz":null,"usage_percent":null,"per_core_percent":[]},
            "memory":{"total":1,"used":0,"available":1,"swap_total":0,"swap_used":0},"disks":[],"temperatures":[]}"#;
        let s: HardwareSnapshot = serde_json::from_str(json).unwrap();
        assert!(s.gpus.is_empty() && s.battery.is_none() && s.usb.is_empty());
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
