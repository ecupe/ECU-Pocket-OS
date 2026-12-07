# Privacy

ECU Pocket OS is designed for your own devices and systems. It is offline-first and user-controlled.

## What ECU does not do
- **No network activity.** v0.1.0 contains no networking code, and its dependency tree has no
  networking crates (sysinfo is built without its `network` feature). There is no telemetry,
  no update check and no crash reporting.
- **No automatic execution.** Nothing runs when the drive is inserted. There is no `autorun.inf`,
  installer, service, scheduled task or registry entry.
- **No elevation.** The Windows executable uses the default `asInvoker` manifest and never asks
  for administrator rights.
- **No identifiers collected.** No serial numbers, MAC addresses, machine GUIDs, user names or
  host names are read or stored.
- **No host writes.** ECU writes nothing outside its portable home.

## What ECU reads (read-only, only while running)
OS name and version, kernel version, uptime, CPU model, core counts, frequency and usage, memory
and swap usage, mounted volumes (mount point, file system, capacity and free space only, never
their contents), and temperature sensors where the OS exposes them. These values are shown on
screen or printed when you ask (`--json`). They are not saved.

`ecu hash` and the dashboard Hash tab read the file you choose in order to compute its checksum.
They never modify it.

## Files ECU can create

All of these live inside the portable home (the folder that holds `ecu.portable`, or
`--home`/`ECU_HOME`):

| File | When |
|---|---|
| `data/config.toml` | First run in a portable home, and `ecu settings set` |
| `data/logs/ecu.log` (+ `ecu.log.1`) | Each run, unless `log_level = "off"`. One line per command. No file paths or contents at the default level. |
| `data/.ecu-write-probe` | Created and deleted at once to check writability |

In **ephemeral mode** (no portable home found) ECU writes nothing at all.

## Files the operating system may create
These are created by the OS, not by ECU, and are outside ECU's control:
- **Windows:** Prefetch entries (`C:\Windows\Prefetch\ECU.EXE-*.pf`) and recent-file or jump-list
  entries if launched from Explorer. SmartScreen may look up unsigned executables.
- **macOS:** `.DS_Store`, plus `._*` AppleDouble files on exFAT drives. Gatekeeper records a
  quarantine attribute on downloaded files.
- **Linux:** none known for a terminal program. Desktop environments may record recent files.

## Browser dashboard
`web/index.html` makes no network requests. A Content-Security-Policy restricts it to its own files.
It stores nothing by default: no cookies, no `localStorage`. Files you pick for checksums are read
locally by the browser and never uploaded.

## Exiting
Press `q`, `Esc` or `Ctrl+C` in the dashboard. The terminal is restored and no process stays behind.
