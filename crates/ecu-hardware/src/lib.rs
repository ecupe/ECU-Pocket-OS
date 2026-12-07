//! # ecu-hardware
//!
//! Read-only host information through documented OS APIs (via `sysinfo`).
//!
//! Privacy: no serial numbers, MAC addresses, machine GUIDs, user names or
//! host names are collected. USB and battery serial numbers are never kept,
//! shown or logged (the enumeration libraries may read them in memory). The `sysinfo` crate is built without its
//! `network` and `user` features.
//!
//! Tests use [`FixtureSource`] so no real values are ever faked; the live
//! [`SysinfoSource`] is only checked for invariants.

mod model;
mod source;

pub use model::{
    BatteryInfo, BatteryState, CpuInfo, DiskInfo, GpuInfo, HardwareSnapshot, MemoryInfo, OsInfo,
    TempReading, UsbDevice, format_bytes, format_uptime,
};
pub use source::{FixtureSource, HardwareSource, SysinfoSource};
