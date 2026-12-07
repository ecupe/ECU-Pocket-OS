# Roadmap

| Phase | Scope | Status |
|---|---|---|
| 0 | Planning and environment verification | ✅ done (2026-12-06) |
| 1 | Rust application core and command system | ✅ |
| 2 | Interactive terminal UI: brand intro and dashboard | ✅ |
| 3 | Read-only hardware information: CPU, GPU, memory, disks, battery, USB, sensors | ✅ |
| 4 | File and developer utilities (`ecu hash`, `ecu dev`, `ecu files`, Tools tab) | ✅ |
| 5 | Universal offline browser dashboard (`notes` ✅ on the drive + browser panel; knowledge base) | 🟡 knowledge base to come |
| 6 | Cross-platform compilation (CI matrix) | 🟡 CI configured; hardware testing pending |
| 7 | Home lab integration (`home` ✅, `sec hosts` ✅, `network`) | 🟡 `ecu network` diagnostics to come |
| 8 | Optional encrypted storage (`vault`), audited crypto only | ⏳ |
| 9 | Optional offline AI (`ai`): llama.cpp evaluation | ⏳ |
| 10 | Bootable environment, tested in VMs before any physical install | ⏳ |
| 11 | Packaging, compatibility testing and release | ⏳ |

## Next up (proposed)

1. **Hardware testing.** Run v1.1 on Ubuntu (home lab), a Raspberry Pi, a Steam Deck and macOS, and
   record the results in `docs/compatibility.md`.
2. **Phase 7.** `ecu network`: user-initiated connectivity, DNS and latency checks against
   destinations you name.
3. **Phase 5.** An offline knowledge base (command references, guides) in the browser dashboard and
   the TUI.
4. **Phase 8.** An encrypted vault on the drive, using audited libraries only.
