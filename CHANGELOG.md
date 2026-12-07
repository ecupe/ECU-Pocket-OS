# Changelog

All notable changes to ECU Pocket OS are recorded here ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)).

## [1.1.0] (2026-12-07)

The ECU shell, developer tools, notes on the drive, home lab profiles and more hardware info.

### Added
- **Hardware:** GPU, battery and USB devices in `ecu hardware` and the System tab. ECU never keeps,
  shows or logs serial numbers.
- **Developer tools:** `ecu dev json|xml|regex|encode|decode` and `ecu files <folder>`, from the new
  `ecu-dev` crate, plus a dashboard **Tools** tab with live base64/hex/URL/SHA-256 and a JSON check.
- **Notes on the drive:** `ecu notes list|new|show|edit|append|search|rm|export|import` (Markdown
  files in `data/notes`), a read-only **Notes** tab, and a browser **Notes** panel that imports and
  exports the same file.
- **Home lab:** `ecu home add|list|show|rm|ssh|open|check` with profiles in `data/homelab.toml`.
  Secrets are refused. `ssh`, `open` and `check` require the `network.enabled` opt-in.
- **ECU shell.** Double-clicking `ECU.cmd` (Windows) or `ECU.command` (macOS) opens the dashboard,
  and pressing `q` drops you to an `ECU` prompt instead of closing the window. `ecu` is on the PATH
  of that window only, and normal system commands work too. `shell/env.sh` does the same for any
  Linux or macOS terminal (`. shell/env.sh`).

### Security (from the pre-release review)
- `ecu home` refuses dashboard URLs that carry credentials (`user:password@`, `?token=`), and
  refusal messages never echo them.
- `ecu notes rm` refuses a linked `notes/.trash`, so a note can never be moved out of the drive.
- **ECU shell (Windows):** cmd no longer runs programs from the current folder; ECU's folder is
  appended to PATH, not prepended; `ecu.exe` and `cmd.exe` are started by absolute path. Files placed
  on the drive can no longer shadow `ssh`, `git` or `ping`.
- **Linux and macOS:** `env.sh` appends to PATH, and ECU starts `ssh`, `open`, `xdg-open` and
  editors without searching its own folder.
- Text from devices, imported notes and file names is stripped of terminal control characters.
- `--out` and `notes export` never write through links. Input, regex output and imports are size
  limited. `ecu files` keeps memory bounded and stays on one filesystem.
- Note ids can no longer be Windows device names (`con`, `nul`, `com1`, …).

## [1.0.1] (2026-12-07)

Bug-fix release for the Windows launcher.

### Fixed
- `ECU.cmd`: double-clicking showed a Windows Terminal error ("The following argument was not
  expected: --size"). Window options now come before the `new-tab` subcommand. A regression test
  covers the argument order, and the launch was verified for real from a USB drive.
- `scripts/package.py --dist <dir>`: the package test now builds in a temporary folder instead of
  overwriting `dist/`.

## [1.0.0] (2026-12-06)

First stable release. It replaces v0.1.0, whose GitHub release and tag were withdrawn.
Verified on real hardware: Windows 11 x86_64. Other platforms are built (and partly CI-tested);
see docs/compatibility.md.

### Added
- `ecu-sec` crate and `ecu sec hosts <cidr>`: an opt-in asynchronous ICMP ping sweep (tokio)
  with bounded concurrency, per-attempt timeout, retries, progress and `--json` output.
  No admin or root rights are needed: Windows IcmpSendEcho, unprivileged ICMP sockets on Linux
  and macOS.
- `network.enabled` setting (default `false`). Network commands refuse to run until it is set.
- Range policy: private, CGNAT/Tailscale, link-local and loopback ranges by default. Public ranges
  only with `--allow-public`. Multicast and reserved space are never swept. At most a /16.
- Exit code 4: disabled by settings or refused by policy.

### Changed
- Double-click launchers: `ECU.cmd` now opens ECU in its own Windows Terminal window
  (120×36, titled "ECU Pocket OS") when Windows Terminal is installed, falling back to the
  console. New `ECU.command` opens ECU in Terminal.app from macOS Finder.
- Channel is now **stable**: shown in the intro, `ecu version` and START-HERE.txt.
- `unsafe_code` lint is now `deny` (was `forbid`). The only exception is the Windows ICMP FFI
  module in ecu-sec.
- `deny.toml` allows tokio and socket2. HTTP and TLS stacks remain banned.

## [0.1.0] Developer Alpha (2026-12-06, withdrawn)

### Added
- `ecu` native binary: the MECU INTERACTIVE brand intro (eagle emblem, studio wordmark,
  ECU · POCKET OS product line and real boot checks) and a dashboard with Overview (CPU activity
  chart), System, Hash and Help tabs. It has three themes (phosphor, mono, neutral), three densities
  (expanded, compact, minimal) and an ASCII/no-colour fallback.
- CLI commands: `help`, `inspect`, `hardware`, `hash` (SHA-256, SHA-512, BLAKE3, `--verify`),
  `doctor`, `settings`, `web`, `version`. The planned commands exit with code 3.
- Portable home resolution: the `ecu.portable` marker, the `--home` flag and `ECU_HOME`, with an
  ephemeral mode that writes nothing.
- Read-only hardware snapshot via sysinfo, built without its network and user features.
- An offline browser dashboard (`web/`) with no network requests.
- Packaging (`scripts/package.py`), a safe USB export (`scripts/export_to_usb.py`, dry run by default)
  and a license-notice generator.
- GitHub Actions CI for Windows and Linux, plus a release matrix for Windows ARM64, Linux musl
  x86_64/aarch64 and macOS.

### Verified
- Windows 11 x86_64 (the development PC): every test passes, and the dashboard was run in the
  Terminal panel. Other platforms are untested on hardware; see docs/compatibility.md.
