# Testing

## Automated
| Layer | Where | What |
|---|---|---|
| Unit | each crate's `src/` | OS mapping, home resolution (marker depth, overrides, ephemeral, no writes during resolution), terminal capability heuristics, config parse/set/save, hash known-answer vectors and streaming, log formatting and rotation, brand palette WCAG AA contrast, emblem size limits |
| Hardware | `crates/ecu-hardware/tests` | JSON fixtures (Windows, Linux, Pi-like) for logic. The live `SysinfoSource` is checked only for invariants (cores ≥ 1, memory > 0); exact values are never faked. |
| TUI | `crates/ecu-tui/src/tests.rs` | `TestBackend` renders of every tab at 120×40, 80×24, 50×16 and 20×8, plus ASCII mode, theme and density. Intro key frames come from a fake clock. `insta` snapshots hold the text layout. |
| CLI | `crates/ecu-cli/tests/cli.rs` | Every command run end to end against a temporary home: JSON schemas, exit codes (0/1/2/3), checksum match and mismatch, settings persistence, ephemeral mode writes nothing |
| Web | `web/tests` | `node --test`: SHA-256 vectors, unit conversion, JSON tools, themes, and a privacy check (no external URLs) |
| Scripts | `scripts/tests` | `python -m unittest discover -s scripts/tests`: export safety (junctions and symlinks refused, path traversal, case-insensitive protection of `data/`, system drive refused) |
| Licenses | `scripts/third_party_notices.py --check`, `cargo-deny` | Permissive licenses only; no networking crates |

## Manual release checklist (record results in compatibility.md)
1. Copy `dist/ECU` to a scratch folder or a USB drive. Run `ECU.cmd` as a **standard user**.
2. The intro plays, and any key skips it. The dashboard shows **PORTABLE** and the correct home path.
3. CPU model, thread count and RAM match Task Manager (or `lscpu` and `free -h`).
4. `ecu hash <file>` matches `Get-FileHash -Algorithm SHA256 <file>` (or `sha256sum`).
5. Rename `ecu.portable` and run again: the dashboard shows **EPHEMERAL**, and a before/after listing
   shows no new files anywhere.
6. Open `web/index.html` from the drive. All panels work, and the browser network log shows zero requests.
7. Run in both Windows Terminal and the legacy console host (conhost). `q` and `Ctrl+C` restore the terminal.
