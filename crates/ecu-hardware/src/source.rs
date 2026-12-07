use std::path::Path;

use sysinfo::{Components, DiskKind, Disks, System};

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
}

impl SysinfoSource {
    /// Initialise and take a first sample. Never panics: any subsystem the OS
    /// refuses is simply reported as unavailable.
    pub fn new() -> Self {
        let mut s = Self {
            system: System::new().ok(),
            disks: Disks::new_with_refreshed_list().ok(),
            components: Components::new_with_refreshed_list().ok(),
            samples: 0,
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
        }
    }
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
