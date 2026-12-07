use ecu_hardware::{HardwareSnapshot, HardwareSource, SysinfoSource, format_bytes, format_uptime};

use super::CmdResult;
use crate::cli::{HardwareArgs, Section};
use crate::context::Context;
use crate::exit;
use crate::style::Style;

pub fn run(ctx: &Context, args: &HardwareArgs) -> CmdResult {
    // Two samples so CPU usage is meaningful.
    let snap = SysinfoSource::sampled().snapshot();

    if args.json {
        let value = match args.section {
            None => serde_json::to_value(&snap)?,
            Some(Section::Os) => {
                serde_json::json!({ "os": snap.os, "uptime_secs": snap.uptime_secs })
            }
            Some(Section::Cpu) => serde_json::to_value(&snap.cpu)?,
            Some(Section::Memory) => serde_json::to_value(&snap.memory)?,
            Some(Section::Disks) => serde_json::to_value(&snap.disks)?,
            Some(Section::Temps) => serde_json::to_value(&snap.temperatures)?,
            Some(Section::Gpu) => serde_json::to_value(&snap.gpus)?,
            Some(Section::Battery) => serde_json::to_value(&snap.battery)?,
            Some(Section::Usb) => serde_json::to_value(&snap.usb)?,
        };
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(exit::OK);
    }

    let s = &ctx.style;
    let all = args.section.is_none();
    let show = |sec: Section| all || args.section == Some(sec);

    if show(Section::Os) {
        print_os(s, &snap);
    }
    if show(Section::Cpu) {
        print_cpu(s, &snap);
    }
    if show(Section::Gpu) {
        print_gpus(s, &snap);
    }
    if show(Section::Memory) {
        print_memory(s, &snap);
    }
    if show(Section::Disks) {
        print_disks(s, &snap);
    }
    if show(Section::Battery) {
        print_battery(s, &snap);
    }
    if show(Section::Usb) {
        print_usb(s, &snap);
    }
    if show(Section::Temps) {
        print_temps(s, &snap);
    }
    Ok(exit::OK)
}

fn print_os(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("system", 0));
    let os = snap
        .os
        .long_version
        .clone()
        .or_else(|| snap.os.name.clone())
        .unwrap_or_else(|| "unknown".into());
    println!("  {}{os}", s.dim(&format!("{:<10}", "os")));
    if let Some(k) = &snap.os.kernel {
        println!("  {}{k}", s.dim(&format!("{:<10}", "kernel")));
    }
    if let Some(u) = snap.uptime_secs {
        println!(
            "  {}{}",
            s.dim(&format!("{:<10}", "uptime")),
            format_uptime(u)
        );
    }
    println!();
}

fn print_cpu(s: &Style, snap: &HardwareSnapshot) {
    let c = &snap.cpu;
    println!("{}", s.label("processor", 0));
    println!(
        "  {}{}",
        s.dim(&format!("{:<10}", "model")),
        if c.brand.is_empty() {
            "unknown"
        } else {
            &c.brand
        }
    );
    let cores = match c.physical_cores {
        Some(p) => format!("{p} cores {} {} threads", s.dot(), c.logical_cores),
        None => format!("{} threads", c.logical_cores),
    };
    println!("  {}{cores}", s.dim(&format!("{:<10}", "cores")));
    println!("  {}{}", s.dim(&format!("{:<10}", "arch")), c.arch);
    if let Some(f) = c.frequency_mhz {
        println!(
            "  {}{:.2} GHz",
            s.dim(&format!("{:<10}", "clock")),
            f as f64 / 1000.0
        );
    }
    if let Some(u) = c.usage_percent {
        println!(
            "  {}{} {u:>5.1}%",
            s.dim(&format!("{:<10}", "usage")),
            s.gauge(f64::from(u) / 100.0, 28)
        );
    }
    println!();
}

fn print_memory(s: &Style, snap: &HardwareSnapshot) {
    let m = &snap.memory;
    println!("{}", s.label("memory", 0));
    println!(
        "  {}{} {} / {}",
        s.dim(&format!("{:<10}", "ram")),
        s.gauge(m.used_ratio(), 28),
        format_bytes(m.used),
        format_bytes(m.total)
    );
    if m.swap_total > 0 {
        println!(
            "  {}{} {} / {}",
            s.dim(&format!("{:<10}", "swap")),
            s.gauge(m.swap_ratio(), 28),
            format_bytes(m.swap_used),
            format_bytes(m.swap_total)
        );
    }
    println!();
}

fn print_disks(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("storage", 0));
    if snap.disks.is_empty() {
        println!("  {}", s.dim("no volumes reported"));
    }
    for d in &snap.disks {
        let tag = if d.removable { " removable" } else { "" };
        println!(
            "  {:<10}{} {} free of {}  {}",
            d.mount_point,
            s.gauge(d.used_ratio(), 20),
            format_bytes(d.available),
            format_bytes(d.total),
            s.dim(&format!("{}{tag}", d.file_system))
        );
    }
    println!();
}

fn print_gpus(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("graphics", 0));
    if snap.gpus.is_empty() {
        println!("  {}", s.dim("no graphics adapter reported"));
    }
    for g in &snap.gpus {
        let mem = g
            .memory_total
            .map(|m| format!("  {}", s.dim(&format_bytes(m))))
            .unwrap_or_default();
        println!("  {}{mem}", super::printable(&g.name, false));
    }
    println!();
}

fn print_battery(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("battery", 0));
    match &snap.battery {
        None => println!("  {}", s.dim("no battery (desktop or not reported)")),
        Some(b) => {
            let state = format!("{:?}", b.state).to_lowercase();
            let eta = b
                .time_remaining_secs
                .map(|t| format!(" {} {} left", s.dot(), format_uptime(t)))
                .unwrap_or_default();
            println!(
                "  {} {:>5.1}%  {}{eta}",
                s.gauge(f64::from(b.percent) / 100.0, 28),
                b.percent,
                s.dim(&state)
            );
        }
    }
    println!();
}

fn print_usb(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("usb devices", 0));
    if snap.usb.is_empty() {
        println!("  {}", s.dim("no USB devices reported"));
    }
    for d in &snap.usb {
        println!(
            "  {}  {}",
            s.dim(&d.id()),
            super::printable(&d.display_name(), false)
        );
    }
    println!();
}

fn print_temps(s: &Style, snap: &HardwareSnapshot) {
    println!("{}", s.label("sensors", 0));
    if snap.temperatures.is_empty() {
        println!("  {}", s.dim("not exposed by this OS to standard users"));
    }
    for t in &snap.temperatures {
        println!("  {:<24}{:.1} °C", t.label, t.celsius);
    }
    println!();
}
