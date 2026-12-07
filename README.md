<p align="center"><img src="assets/branding/mecu-logo-transparent.png" alt="MECU INTERACTIVE" width="420"></p>

<h3 align="center">ECU · POCKET OS</h3>
<p align="center"><em>Your digital toolkit. Everywhere.</em><br>
v1.0.1 · MECU Interactive</p>

---

ECU Pocket OS is a portable, offline-first toolkit that lives on a USB drive.
You plug the drive in, start ECU yourself, and get a polished terminal
dashboard: read-only hardware information, file checksums, and an offline
browser dashboard. It needs **no administrator rights**, makes **no network
connections unless you opt in** (`network.enabled`), and writes only to its own folder on the drive.

| Mode | What it is | Status |
|---|---|---|
| **Native** (`ecu`) | Rust terminal app: brand intro, dashboard, CLI | ✅ v1.0.1, verified on Windows x86_64 |
| **Browser** (`web/index.html`) | Self-contained offline dashboard for any modern browser | ✅ v1.0.1 |
| **Bootable** | Optional Linux live environment | Phase 10 (VM-tested first) |

See [docs/compatibility.md](docs/compatibility.md) for what has actually been tested on each platform.

## Quick start (from the USB drive)

```
Windows        double-click ECU.cmd       → ECU shell in Windows Terminal (falls back to the console)
macOS          double-click ECU.command   → ECU shell in Terminal.app
Linux          ./ecu.sh   or   . shell/env.sh   (puts ecu on PATH for that terminal)
Any browser    open web/index.html
```

The **ECU shell** opens the dashboard first. Press `q` to reach an `ECU` prompt where `ecu`
commands and normal system commands both work (`ecu hash file.iso`, `ecu sec hosts …`,
`ipconfig`, `ssh`, `git`). Type `ecu` to reopen the dashboard and `exit` to close the window.
`ecu` is on the PATH of that window only, so nothing on the host changes.

Nothing runs automatically when you insert the drive. No operating system allows that for USB
drives, and ECU's rules forbid it. One double-click is as close as it gets.

## Commands

```
ecu                     open the dashboard (brand intro → Overview · System · Hash · Help)
ecu help [command]      list commands, or details for one
ecu inspect [--json]    platform, portable home, terminal
ecu hardware [cpu|memory|disks|os|temps] [--json]
ecu hash <file> [--algo sha256|sha512|blake3] [--verify <digest>]
ecu doctor [--json]     environment health check (read-only)
ecu settings [show|path|get|set]
ecu web [--open]        locate / open the offline browser dashboard
ecu sec hosts <cidr>    opt-in ICMP host discovery on your own network
                        (first: ecu settings set network.enabled true)
ecu version [--json]
```

`network`, `home`, `dev`, `files`, `notes`, `vault` and `ai` are registered
but planned for later phases (exit code 3). Global flags: `--home <path>`,
`--no-color`, `--ascii`, `--no-intro`.

Dashboard keys: `1`–`4` tabs · `t` theme · `c` density · `?` help · `q` quit.

## Building from source

Requires Rust stable (see `rust-toolchain.toml`). On Windows you also need the
MSVC build tools.

```
cargo build --release          # → target/release/ecu(.exe)
cargo test --workspace         # unit, integration and snapshot tests
node --test "web/tests/*.test.js"          # browser dashboard logic
python scripts/package.py      # → dist/ECU and dist/ecu-pocket-os-v1.0.1.zip
```

For details, cross-compilation and copying to a drive, see
[docs/building.md](docs/building.md).

## Repository map

| Path | Purpose |
|---|---|
| `crates/ecu-platform` | OS and arch detection, portable home resolution, terminal capabilities |
| `crates/ecu-core` | Brand, config, hashing, logging, command catalogue |
| `crates/ecu-hardware` | Read-only hardware snapshot (sysinfo) and test fixtures |
| `crates/ecu-tui` | Brand intro and dashboard (Ratatui) |
| `crates/ecu-cli` | The `ecu` binary |
| `crates/ecu-sec` | Opt-in network tools: tokio ICMP sweep, CIDR and range policy |
| `web/` | Offline browser dashboard |
| `assets/branding/` | MECU INTERACTIVE logo, terminal renditions, palette |
| `scripts/` | Packaging, USB export, license notices |
| `modules/`, `native/`, `boot/`, `tools/` | Future phases (see ROADMAP.md) |

Project documents: [ROADMAP](ROADMAP.md) · [DECISIONS](DECISIONS.md) ·
[PRIVACY](PRIVACY.md) · [SECURITY](SECURITY.md) · [CHANGELOG](CHANGELOG.md) ·
[docs/architecture.md](docs/architecture.md)

---

Proprietary software © 2026 MECU Interactive. All rights reserved. See [LICENSE](LICENSE)
and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
