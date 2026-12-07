# Compatibility matrix

**Legend:** ✅ verified on real hardware · 🧪 CI-tested (built and tests run on a hosted runner) ·
🔨 built only · 🌐 browser mode only · ❓ unverified · ⛔ not supported

A cell changes only with evidence: a test log, a CI run, or a manual check recorded below with the date and device.

| Platform | Native `ecu` | Browser dashboard | Boot env | Notes |
|---|---|---|---|---|
| Windows 11 x86_64 | ✅ | ✅ headless Chrome | — | Unsigned exe: SmartScreen may warn. AppLocker or WDAC may block it, and that is respected. |
| Windows ARM64 | 🔨 (CI cross-build) | ❓ | — | |
| Linux x86_64 (Ubuntu, Debian) | 🧪 (pending first CI run) | ❓ | Phase 10 | Static musl binary. A `noexec` mount blocks running from the drive. |
| Linux ARM64 / Raspberry Pi 4/5 (64-bit OS) | 🧪 (pending first CI run) | ❓ | Phase 10 | 32-bit Raspberry Pi OS (armv7) not built yet. |
| Steam Deck (desktop mode) | ❓ via linux-x86_64 | ❓ | ❓ | Run from Konsole. |
| macOS Intel | 🔨 (CI cross-build) | ❓ | ⛔ | Unsigned: needs a Gatekeeper override (see below). |
| macOS Apple Silicon | 🧪 (pending first CI run) | ❓ | ⛔ | Same Gatekeeper note. |
| Android | ⛔ native | ❓ 🌐 | ⛔ | USB-OTG plus a file manager; `file://` and JS support vary by browser. |
| iOS / iPadOS | ⛔ | ❓ 🌐 | ⛔ | The Files app preview may not run JavaScript. Likely limited. |

## Feature availability by platform (v0.1.0, by design)

| Feature | Windows | Linux | macOS | Browser |
|---|---|---|---|---|
| OS, arch, CPU, memory, disks | ✓ | ✓ | ✓ | partial (browser-reported) |
| Temperatures | usually not exposed without admin | ✓ where `/sys` exposes sensors | limited | ✗ |
| File checksums | SHA-256/512, BLAKE3 | same | same | SHA-256 |
| Settings on drive | ✓ | ✓ | ✓ | ✗ (stores nothing) |

## Evidence log

| Date | Device | Build | Result |
|---|---|---|---|
| 2026-12-06 | Windows 11 Home 26200, Intel i9-14900KF, 32 GB | debug + release, x86_64-pc-windows-msvc | `cargo test --workspace` green. Dashboard and intro ran in the Claude desktop Terminal panel (truecolor, braille). Ctrl+C restores the terminal. `ecu hardware` matched the machine. |

## Known platform caveats

- **Linux `noexec` mounts.** Some distros mount removable media `noexec`. Copy `bin/linux-<arch>/ecu`
  to your home folder and run it from there with `--home /media/<you>/<drive>/ECU`.
- **macOS Gatekeeper.** Unsigned binaries are quarantined. After reviewing the checksum,
  `xattr -d com.apple.quarantine bin/macos-*/ecu` removes the quarantine for that file only.
- **Legacy Windows console.** Fonts such as Consolas lack braille glyphs. ECU detects this (no
  `WT_SESSION`) and uses the half-block eagle and block charts instead.
