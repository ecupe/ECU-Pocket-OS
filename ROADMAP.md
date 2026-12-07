# Roadmap

| Phase | Scope | Status |
|---|---|---|
| 0 | Planning and environment verification | ✅ done (2026-12-06) |
| 1 | Rust application core and command system | ✅ v0.1.0 |
| 2 | Interactive terminal UI: brand intro and dashboard | ✅ v0.1.0 |
| 3 | Read-only hardware information: CPU, memory, disks, sensors | 🟡 partial. GPU, battery and USB devices to come |
| 4 | File and developer utilities (`ecu hash` ✅; `dev`, `files`) | 🟡 hash done |
| 5 | Universal offline browser dashboard (`notes`, knowledge base) | 🟡 dashboard v1 done |
| 6 | Cross-platform compilation (CI matrix) | 🟡 CI configured; hardware testing pending |
| 7 | Home lab integration (`home`, `network`; `sec hosts` ✅) | 🟡 opt-in ICMP host discovery done |
| 8 | Optional encrypted storage (`vault`), audited crypto only | ⏳ |
| 9 | Optional offline AI (`ai`): llama.cpp evaluation | ⏳ |
| 10 | Bootable environment, tested in VMs before any physical install | ⏳ |
| 11 | Packaging, compatibility testing and release | ⏳ |

## Next up (proposed)

1. **Hardware testing.** Run v0.1.0 on Ubuntu (home lab), a Raspberry Pi and macOS, and record the
   results in `docs/compatibility.md`.
2. **Phase 3 completion.** GPU name (sysinfo `gpu` feature), battery, and the USB device list (read-only).
3. **Phase 4.** `ecu dev`: JSON and XML format, regex tester, base64/hex/URL encoders. `ecu files`: a
   safe file browser with size summaries.
4. **Phase 5.** Personal notes stored on the drive (`ecu notes`) and shared with the browser
   dashboard through export and import.
