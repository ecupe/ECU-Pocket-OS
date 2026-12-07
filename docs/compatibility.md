# Compatibility matrix

**Legend:** ✅ verified on real hardware · 🧪 CI-tested (built and tests run on a hosted runner) ·
🔨 built only · 🌐 browser mode only · ❓ unverified · ⛔ not supported

A cell changes only with evidence: a test log, a CI run, or a manual check recorded below with the date and device.

| Platform | Native `ecu` | Browser dashboard | Boot env | Notes |
|---|---|---|---|---|
| Windows 11 x86_64 | ✅ | ✅ headless Chrome | — | Unsigned exe: SmartScreen may warn. AppLocker or WDAC may block it, and that is respected. |
| Windows ARM64 | 🔨 built in releases (cross-compiled, not run) | ❓ | — | |
| Linux x86_64 (Ubuntu, Debian) | 🧪 tests pass on ubuntu-latest (glibc and musl); release binary ran under WSL2 | ❓ | Phase 10 | Static musl binary. A `noexec` mount blocks running from the drive. Not yet run on bare-metal Linux. |
| Linux ARM64 / Raspberry Pi 4/5 (64-bit OS) | 🔨 built in releases (cross, not run) | ❓ | Phase 10 | 32-bit Raspberry Pi OS (armv7) not built yet. |
| Steam Deck (desktop mode) | ❓ via linux-x86_64 | ❓ | ❓ | Run from Konsole. |
| macOS Intel | 🔨 built in releases (not run) | ❓ | ⛔ | Unsigned: needs a Gatekeeper override (see below). |
| macOS Apple Silicon | 🧪 tests pass on macos-latest (arm64) | ❓ | ⛔ | Same Gatekeeper note. |
| Android | ⛔ native | ❓ 🌐 | ⛔ | USB-OTG plus a file manager; `file://` and JS support vary by browser. |
| iOS / iPadOS | ⛔ | ❓ 🌐 | ⛔ | The Files app preview may not run JavaScript. Likely limited. |

## Feature availability by platform (v1.0.1, by design)

| Feature | Windows | Linux | macOS | Browser |
|---|---|---|---|---|
| OS, arch, CPU, memory, disks | ✓ | ✓ | ✓ | partial (browser-reported) |
| Temperatures | usually not exposed without admin | ✓ where `/sys` exposes sensors | limited | ✗ |
| File checksums | SHA-256/512, BLAKE3 | same | same | SHA-256 |
| Settings on drive | ✓ | ✓ | ✓ | ✗ (stores nothing) |
| GPU / battery / USB list | ✓ (verified: GPU and USB on the dev PC; desktop has no battery) | ✓ sysfs (untested on hardware) | ✓ IOKit (untested on hardware) | ✗ |
| `ecu home ssh` | Windows OpenSSH client (Optional feature) | system `ssh` | system `ssh` | ✗ |
| `ecu sec hosts` (opt-in ICMP) | ✓ IcmpSendEcho, no admin (verified 2026-12-06) | ✓ if `net.ipv4.ping_group_range` includes the user (default on Ubuntu/Debian/Fedora) | ✓ unprivileged ICMP sockets | ✗ |

## Evidence log

| Date | Device | Build | Result |
|---|---|---|---|
| 2026-12-06 | Windows 11 Home 26200, Intel i9-14900KF, 32 GB | debug + release, x86_64-pc-windows-msvc | `cargo test --workspace` green. Dashboard and intro ran in the Claude desktop Terminal panel (truecolor, braille). Ctrl+C restores the terminal. `ecu hardware` matched the machine. |
| 2026-12-06 | GitHub Actions, release run 47745968830 (tag v0.1.0, since withdrawn and superseded by v1.0.0) | all six targets | All builds succeeded. Full test suite passed on windows-latest, ubuntu-latest (x86_64-unknown-linux-musl) and macos-latest (aarch64-apple-darwin). The ARM64 Windows/Linux and Intel macOS binaries were built only. |
| 2026-12-06 | Same PC: release zip from GitHub | windows-x86_64 + linux-x86_64 artifacts | Zip checksum and every SHA256SUMS entry verified. The Windows binary ran in PORTABLE mode from the extracted folder. The static Linux binary ran under WSL2 (Kali): `version`, `hardware cpu` and `doctor` all worked (0 failures). WSL is not bare metal. |
| 2026-12-07 | Same PC, USB drive E: (FAT32) | ECU.cmd launcher (v1.0.1 fix) | Double-click launch from the drive opened ECU in Windows Terminal 1.24 (ecu.exe child of WindowsTerminal.exe, no error dialog). The v1.0.0 launcher failed with "argument was not expected: --size". |

## Known platform caveats

- **Linux `noexec` mounts.** Some distros mount removable media `noexec`. Copy `bin/linux-<arch>/ecu`
  to your home folder and run it from there with `--home /media/<you>/<drive>/ECU`.
- **macOS launcher.** Double-clicking `ECU.command` opens Terminal.app. For a downloaded copy, the
  first time, Control-click it, choose **Open**, and confirm.
- **macOS Gatekeeper.** Unsigned binaries are quarantined. After reviewing the checksum,
  `xattr -d com.apple.quarantine bin/macos-*/ecu` removes the quarantine for that file only.
- **Legacy Windows console.** Fonts such as Consolas lack braille glyphs. ECU detects this (no
  `WT_SESSION`) and uses the half-block eagle and block charts instead.
