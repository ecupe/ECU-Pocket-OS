use std::path::Path;

use std::time::{Duration, Instant};

use sysinfo::{Components, DiskKind, Disks, Gpus, System};

use crate::model::*;

/// Anything that can produce a [`HardwareSnapshot`].
pub trait HardwareSource {
    /// Re-sample live values (CPU usage, memory, disks).
    fn refresh(&mut self);
    /// Current snapshot.
    fn snapshot(&self) -> HardwareSnapshot;
}

/// Live source backed by `sysinfo`. All calls are read-only.
pub struct SysinfoSource {
    system: Option<System>,
    disks: Option<Disks>,
    components: Option<Components>,
    samples: u32,
    /// GPUs, battery and USB change rarely and are slower to query, so they
    /// are refreshed at most every SLOW_REFRESH.
    gpus: Vec<GpuInfo>,
    battery: Option<BatteryInfo>,
    usb: Vec<UsbDevice>,
    slow_at: Option<Instant>,
}

const SLOW_REFRESH: Duration = Duration::from_secs(10);

impl SysinfoSource {
    /// Initialise and take a first sample. Never panics: any subsystem the OS
    /// refuses is simply reported as unavailable.
    pub fn new() -> Self {
        let mut s = Self {
            system: System::new().ok(),
            disks: Disks::new_with_refreshed_list().ok(),
            components: Components::new_with_refreshed_list().ok(),
            samples: 0,
            gpus: vec![],
            battery: None,
            usb: vec![],
            slow_at: None,
        };
        s.refresh();
        s
    }

    /// Take two samples `MINIMUM_CPU_UPDATE_INTERVAL` apart so CPU usage is
    /// meaningful (for one-shot CLI output).
    pub fn sampled() -> Self {
        let mut s = Self::new();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        s.refresh();
        s
    }
}

impl Default for SysinfoSource {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareSource for SysinfoSource {
    fn refresh(&mut self) {
        if let Some(sys) = self.system.as_mut() {
            sys.refresh_cpu_all();
            sys.refresh_memory();
        }
        if let Some(d) = self.disks.as_mut() {
            d.refresh(true);
        }
        if let Some(c) = self.components.as_mut() {
            c.refresh(true);
        }
        if self.slow_at.is_none_or(|t| t.elapsed() >= SLOW_REFRESH) {
            self.gpus = read_gpus();
            self.battery = read_battery();
            self.usb = read_usb();
            self.slow_at = Some(Instant::now());
        }
        self.samples = self.samples.saturating_add(1);
    }

    fn snapshot(&self) -> HardwareSnapshot {
        let os = OsInfo {
            name: System::name().ok(),
            version: System::os_version().ok(),
            long_version: System::long_os_version().ok(),
            kernel: System::kernel_version().ok(),
            distribution_id: Some(System::distribution_id()).filter(|s| !s.is_empty()),
        };

        let have_usage = self.samples >= 2;
        let (cpu, memory) = match &self.system {
            Some(sys) => {
                let cpus = sys.cpus();
                let first = cpus.first();
                let cpu = CpuInfo {
                    brand: first
                        .map(|c| c.brand().trim().to_owned())
                        .unwrap_or_default(),
                    vendor: first
                        .map(|c| c.vendor_id().trim().to_owned())
                        .unwrap_or_default(),
                    arch: System::cpu_arch(),
                    logical_cores: cpus.len(),
                    physical_cores: System::physical_core_count().ok(),
                    frequency_mhz: first.map(|c| c.frequency()).filter(|f| *f > 0),
                    usage_percent: have_usage.then(|| sys.global_cpu_usage()),
                    per_core_percent: if have_usage {
                        cpus.iter().map(|c| c.usage()).collect()
                    } else {
                        vec![]
                    },
                };
                let memory = MemoryInfo {
                    total: sys.total_memory(),
                    used: sys.used_memory(),
                    available: sys.available_memory(),
                    swap_total: sys.total_swap(),
                    swap_used: sys.used_swap(),
                };
                (cpu, memory)
            }
            None => (CpuInfo::default(), MemoryInfo::default()),
        };

        let disks = self
            .disks
            .as_ref()
            .map(|ds| {
                ds.iter()
                    .map(|d| DiskInfo {
                        mount_point: d.mount_point().display().to_string(),
                        file_system: d.file_system().to_string_lossy().into_owned(),
                        kind: match d.kind() {
                            DiskKind::SSD => "SSD".into(),
                            DiskKind::HDD => "HDD".into(),
                            DiskKind::Unknown(_) => "unknown".into(),
                        },
                        removable: d.is_removable(),
                        total: d.total_space(),
                        available: d.available_space(),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let temperatures = self
            .components
            .as_ref()
            .map(|cs| {
                cs.iter()
                    .filter_map(|c| {
                        c.temperature()
                            .filter(|t| t.is_finite() && *t > -50.0 && *t < 150.0)
                            .map(|t| TempReading {
                                label: c.label().to_owned(),
                                celsius: t,
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();

        HardwareSnapshot {
            source: "sysinfo".into(),
            os,
            uptime_secs: System::uptime().ok(),
            cpu,
            memory,
            disks,
            temperatures,
            gpus: self.gpus.clone(),
            battery: self.battery.clone(),
            usb: self.usb.clone(),
        }
    }
}

fn read_gpus() -> Vec<GpuInfo> {
    let Ok(gpus) = Gpus::new_with_refreshed_list() else {
        return vec![];
    };
    let mut out: Vec<GpuInfo> = gpus
        .iter()
        .filter_map(|g| {
            let name = g.model()?.trim().to_owned();
            (!name.is_empty()).then(|| GpuInfo {
                name,
                vendor: g
                    .vendor()
                    .map(|v| v.trim().to_owned())
                    .filter(|v| !v.is_empty()),
                memory_total: g.total_memory().filter(|m| *m > 0),
            })
        })
        .collect();
    out.dedup_by(|a, b| a.name == b.name);
    out
}

fn read_battery() -> Option<BatteryInfo> {
    use starship_battery::units::ratio::percent;
    use starship_battery::units::time::second;

    let manager = starship_battery::Manager::new().ok()?;
    let battery = manager.batteries().ok()?.flatten().next()?;
    let state = match battery.state() {
        starship_battery::State::Charging => BatteryState::Charging,
        starship_battery::State::Discharging => BatteryState::Discharging,
        starship_battery::State::Full => BatteryState::Full,
        starship_battery::State::Empty => BatteryState::Empty,
        starship_battery::State::Paused => BatteryState::Paused,
        _ => BatteryState::Unknown,
    };
    let remaining = match state {
        BatteryState::Charging => battery.time_to_full(),
        BatteryState::Discharging => battery.time_to_empty(),
        _ => None,
    };
    Some(BatteryInfo {
        percent: battery.state_of_charge().get::<percent>().clamp(0.0, 100.0),
        state,
        time_remaining_secs: remaining
            .map(|t| t.get::<second>())
            .filter(|s| s.is_finite() && *s > 0.0)
            .map(|s| s as u64),
    })
}

fn read_usb() -> Vec<UsbDevice> {
    use nusb::MaybeFuture;

    let Ok(devices) = nusb::list_devices().wait() else {
        return vec![];
    };
    let mut out: Vec<UsbDevice> = devices
        // Class 9 = hubs (including root hubs): infrastructure, not devices.
        .filter(|d| d.class() != 9)
        .map(|d| UsbDevice {
            vendor_id: d.vendor_id(),
            product_id: d.product_id(),
            manufacturer: d
                .manufacturer_string()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            product: d
                .product_string()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
        })
        .collect();
    out.sort_by(|a, b| {
        a.display_name()
            .to_lowercase()
            .cmp(&b.display_name().to_lowercase())
    });
    out
}

/// Deterministic source loaded from a JSON fixture (tests, demos, and
/// platforms that cannot be tested on real hardware yet).
#[derive(Debug, Clone)]
pub struct FixtureSource {
    snapshot: HardwareSnapshot,
}

impl FixtureSource {
    pub fn from_json(name: &str, json: &str) -> Result<Self, serde_json::Error> {
        let mut snapshot: HardwareSnapshot = serde_json::from_str(json)?;
        snapshot.source = format!("fixture:{name}");
        Ok(Self { snapshot })
    }

    pub fn from_file(path: &Path) -> std::io::Result<Self> {
        let json = std::fs::read_to_string(path)?;
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self::from_json(&name, &json).map_err(std::io::Error::other)
    }

    pub fn new(snapshot: HardwareSnapshot) -> Self {
        Self { snapshot }
    }
}

impl HardwareSource for FixtureSource {
    fn refresh(&mut self) {}

    fn snapshot(&self) -> HardwareSnapshot {
        self.snapshot.clone()
    }
}
