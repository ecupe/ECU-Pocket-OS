use std::path::PathBuf;

use ecu_hardware::{FixtureSource, HardwareSource, SysinfoSource};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

#[test]
fn all_fixtures_load_and_are_labelled() {
    for name in [
        "hardware-windows-x86_64",
        "hardware-linux-x86_64",
        "hardware-pi-aarch64",
    ] {
        let src = FixtureSource::from_file(&fixture(&format!("{name}.json"))).unwrap();
        let snap = src.snapshot();
        assert_eq!(snap.source, format!("fixture:{name}"));
        assert!(snap.cpu.logical_cores >= 1);
        assert!(snap.memory.total > 0);
        assert!(snap.memory.used <= snap.memory.total);
    }
}

#[test]
fn pi_fixture_models_unsampled_cpu() {
    let s = FixtureSource::from_file(&fixture("hardware-pi-aarch64.json"))
        .unwrap()
        .snapshot();
    assert_eq!(s.cpu.usage_percent, None);
    assert!(s.cpu.per_core_percent.is_empty());
}

/// Live smoke test: only invariants, never specific values.
#[test]
fn live_sysinfo_invariants() {
    let mut src = SysinfoSource::new();
    let first = src.snapshot();
    assert_eq!(first.source, "sysinfo");
    assert!(first.cpu.logical_cores >= 1, "at least one CPU");
    assert!(first.memory.total > 0, "some memory");
    assert!(first.memory.used <= first.memory.total);
    assert_eq!(first.cpu.usage_percent, None, "usage needs two samples");

    std::thread::sleep(sysinfo_interval());
    src.refresh();
    let second = src.snapshot();
    let usage = second.cpu.usage_percent.expect("usage after two samples");
    assert!((0.0..=100.0 * second.cpu.logical_cores as f32).contains(&usage));
    assert_eq!(second.cpu.per_core_percent.len(), second.cpu.logical_cores);

    // snapshot serialises and contains no host name field
    let json = serde_json::to_string(&second).unwrap();
    assert!(!json.contains("host_name"));
}

fn sysinfo_interval() -> std::time::Duration {
    std::time::Duration::from_millis(250)
}
