# Architecture decisions

Short records of decisions and why they were made. Newest last.

### D1: Rust workspace with five small crates (2026-12-06)
`ecu-platform` (std only), `ecu-core`, `ecu-hardware`, `ecu-tui`, `ecu-cli`. Platform facts stay
dependency-free and testable, and the TUI stays separate from the CLI. There is no `ecu-network`
crate until Phase 7: no empty crates.

### D2: Portable home via a marker file, ephemeral otherwise (2026-12-06; order revised the same day)
Resolution order: `--home` flag, then the `ecu.portable` marker (next to the binary or up to 3 parents
above it, USB layout `ECU/bin/<target>/ecu`), then `ECU_HOME`, then **ephemeral** mode, which writes
nothing. The marker beats `ECU_HOME` so a USB copy never redirects its data onto a host that happens
to set the variable (security review finding). The alternative of OS config directories was rejected because it would write to the
host.

### D3: Dependencies (2026-12-06)
All dependencies are permissive, as required for proprietary distribution, and enforced by
`scripts/third_party_notices.py --check` and `cargo-deny` in CI.

| Crate | Why |
|---|---|
| sysinfo 0.40 (`system`, `disk`, `component` only) | Cross-platform read-only hardware info. The `network` and `user` features are off for privacy. |
| ratatui 0.30 (crossterm backend, no default features) | Terminal UI |
| clap 4 (derive) | CLI parsing, help and validation |
| sha2, blake3, hex | Audited hash implementations |
| serde, toml, serde_json | Config and JSON output |
| thiserror, anyhow, log | Errors and logging facade (the logger is ~100 lines of our own) |
| dev: tempfile, assert_cmd, predicates, insta | Tests |

No async runtime, SQLite or WebAssembly yet, because no feature needs them.

### D4: Static musl builds for Linux (2026-12-06)
A single Linux binary per architecture that runs across distributions (Ubuntu, Raspberry Pi OS,
SteamOS) without glibc version issues.

### D5: Brand assets embedded at build time (2026-12-06)
`brand.toml` and the eagle renditions are `include_str!`'d, so a portable build never reads assets at
runtime. The terminal eagle comes in two renditions: braille (fine detail, for fonts with braille
glyphs) and half-block (for any Unicode font, including legacy-console Consolas). Both are generated
from the official logo by `tools/python/logo_to_ansi.py`.

### D6: No wall clock in the dashboard header (2026-12-06)
The standard library has no local-timezone support, and a timezone crate would add size and
platform risk. The header shows a live indicator and the home mode instead.

### D7: Browser dashboard uses classic scripts, not ES modules (2026-12-06)
Chromium blocks module scripts loaded from `file://`. No build step and no CDN; a CSP meta tag
enforces `default-src 'self'`. No `localStorage` by default, because it would leave data on the host.

### D8: ecu-sec — opt-in ICMP host discovery on tokio (2026-12-06)
Requested by the project director, superseding the v0.1 "no network discovery" rule with an opt-in one.
- **Opt-in.** `network.enabled` (default false) gates every network command. A misspelt key under
  `[network]` is a config error, so a typo can never look like it enabled anything.
- **No privileges.** Raw ICMP sockets need admin/root, which ECU never uses. Windows has no unprivileged
  ICMP sockets, so it uses the IcmpSendEcho API through Microsoft's `windows` crate (already a
  dependency via sysinfo). Linux and macOS use unprivileged ICMP datagram sockets (`socket2` +
  tokio). `surge-ping` was rejected because it falls back to raw sockets on Windows; `winping` because
  it is unmaintained and depends on a forked winapi.
- **`unsafe_code` relaxed from `forbid` to `deny`.** One module (`ecu-sec/src/sys/win.rs`) carries
  `#[allow(unsafe_code)]` for the FFI calls.
- **Scope policy lives in the library.** No front end can bypass it: private/CGNAT/link-local/loopback
  by default, public only with `--allow-public`, reserved/multicast never, max a /16.
- **tokio** (rt, time, sync, net, macros) is used only in ecu-sec. The CLI stays synchronous and calls
  `sweep_blocking`, which builds a private runtime per sweep.
- **IPv6** sweeps are out of scope: a /64 cannot be enumerated.

### D9: v1.1 features (2026-12-07)
- **New dependencies, all permissive:**
  - `starship-battery` (ISC; the maintained fork of `battery`)
  - `nusb` (MIT/Apache; pure-Rust USB enumeration; ECU reads only IDs and names)
  - `quick-xml` (MIT; never resolves external entities)
  - `regex` (linear-time, no catastrophic backtracking)
  - `base64`
  - sysinfo's `gpu` feature

  `serde_json` gains `preserve_order`, so `ecu dev json` keeps key order.
- **Notes are plain Markdown files** in `data/notes`, readable without ECU. Deleting moves a note to
  `.trash`. The `ecu-notes` JSON export is shared with the browser dashboard, which stores nothing
  itself.
- **The dashboard is read-only for notes and home lab.** Edits happen in the ECU shell, so the TUI
  never writes files.
- **Home lab profiles hold no secrets.** ssh does the authentication; ECU only builds a validated
  argument list. Network-touching subcommands share `network_gate` with `ecu sec`.
- **The Windows ECU shell is `cmd.exe /k`.** PowerShell would need an execution-policy bypass,
  which ECU's rules forbid.

