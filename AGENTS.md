# AGENTS.md: ECU Pocket OS

ECU Pocket OS (MECU Interactive) is a portable, offline-first toolkit that runs from a USB drive.
This file is for AI coding agents (Codex and others). It mirrors `CLAUDE.md`; keep the two in sync.

## Operating boundaries (non-negotiable)

Never add code that does any of the following:
- runs automatically on USB insertion (no autorun.inf), impersonates a keyboard, installs in the
  background, persists itself, or hides processes;
- escalates privileges, requests admin or elevation, bypasses OS restrictions, or disables security
  software;
- collects credentials or transmits data (no telemetry, updates or cloud calls). Network code lives
  in `ecu-sec` and `ecu home` (gated by `cmd::network_gate`), is **opt-in** (`network.enabled`, default false), runs only when the user starts a command,
  and only against destinations the user names. Discovery is limited to private/CGNAT/link-local/loopback
  ranges unless the user passes `--allow-public`; multicast/reserved space is never swept; max a /16;
- writes to the host. ECU writes only inside the resolved portable home (`<home>/data`), and nothing
  in ephemeral mode;
- formats, partitions or writes to disks or firmware.

Hardware diagnostics stay read-only, and no unique identifiers are collected (serials, MACs, GUIDs,
user or host names).

## Build and test

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace            # snapshot updates: INSTA_UPDATE=always, then review the .snap diffs
node --test "web/tests/*.test.js"
python -m unittest discover -s scripts/tests
python scripts/third_party_notices.py --check   # dependency licenses must be permissive
python scripts/package.py
```

- `.cargo/config.toml` sets `ECU_HOME=dev-home`, so `cargo run` writes only to `./dev-home` (git-ignored).
- Integration tests must set their own temporary `ECU_HOME`.

## Crate map

- `ecu-platform`: std only. OS and arch detection, `Home::resolve`, `TermCaps`.
- `ecu-core`: brand (`assets/branding/*` embedded), config, hashing, logging, `commands::COMMANDS`
  (the single command catalogue).
- `ecu-hardware`: the `HardwareSource` trait, `SysinfoSource` and `FixtureSource`. sysinfo is built
  without its `network` and `user` features.
- `ecu-tui`: the intro (a pure function of time) and the dashboard (`app.rs` holds state, `ui.rs`
  draws).
- `ecu-cli`: the clap tree in `cli.rs`, one file per command in `cmd/`.
- `ecu-dev`: pure offline developer tools (json, xml, regex, codec, read-only folder walker).
- `ecu-sec`: opt-in network tools (tokio ICMP sweep, CIDR and range policy). `src/sys/win.rs` is the
  only module allowed `unsafe` (Windows IcmpSendEcho FFI); keep every other crate free of `unsafe`.

## Conventions

- **License.** The product is proprietary. Dependencies must be MIT, Apache-2.0, BSD, ISC, Zlib or
  Unicode, never GPL or LGPL. Run the notices check after adding one.
- **Dependencies.** Prefer std. Record every new dependency and why in `DECISIONS.md`.
- **Honesty.** Never fake hardware values or claim platform compatibility without evidence. Fixtures
  must say they are fixtures (`source = "fixture:…"`). `docs/compatibility.md` changes only with
  evidence.
- **Brand.** MECU INTERACTIVE with the Eagle is the lead brand, and ECU is the subname. Colours come
  from `assets/branding/brand.toml`.
- **Commits.** Small and tested, on `main`.
