# Privacy

ECU Pocket OS is designed for your own devices and systems. It is offline-first and user-controlled.

## What ECU does not do
- **No network activity unless you opt in.** There is no telemetry, no update check, no crash
  reporting and no cloud feature, and no HTTP/TLS library is in the dependency tree. The network
  features work only after you run `ecu settings set network.enabled true` (default: false):
  - `ecu sec hosts` sends ICMP echo requests (pings) to a range you name.
  - `ecu home ssh`, `ecu home open` and `ecu home check` act on hosts you saved.
- **No automatic execution.** Nothing runs when the drive is inserted. There is no `autorun.inf`,
  installer, service, scheduled task or registry entry.
- **No elevation.** The Windows executable uses the default `asInvoker` manifest and never asks
  for administrator rights.
- **No identifiers collected.** No serial numbers, MAC addresses, machine GUIDs, user names or
  host names are read or stored.
- **No host writes.** ECU writes nothing outside its portable home.

## What ECU reads (read-only, only while running)
- **System:** OS name and version, kernel version and uptime.
- **CPU and memory:** CPU model, core counts, frequency and usage; memory and swap usage.
- **Graphics:** GPU name and memory.
- **Battery:** charge, state and time remaining.
- **Disks:** mounted volumes, as mount point, file system, capacity and free space only, never their
  contents.
- **USB devices:** vendor/product IDs and names as the OS lists them. ECU never keeps, shows or logs
  serial numbers. While listing devices and batteries, the libraries ECU uses (nusb,
  starship-battery) may read them in memory as part of the standard descriptors, and ECU discards
  them. Only read requests are made; no device is configured or written to.
- **Temperatures:** sensors where the OS exposes them. These values are shown on
screen or printed when you ask (`--json`). They are not saved.

`ecu hash` and the dashboard Hash tab read the file you choose in order to compute its checksum.
They never modify it.

## Files ECU can create

All of these live inside the portable home. That is the folder named by `--home`; otherwise the
folder that holds `ecu.portable`; otherwise `ECU_HOME`. A portable copy always prefers its own
marker over a host-wide `ECU_HOME`. ECU never writes through a symbolic link or junction, so
a link planted in `data/` cannot redirect writes elsewhere.

| File | When |
|---|---|
| `data/config.toml` | First run in a portable home, and `ecu settings set` |
| `data/logs/ecu.log` (+ `ecu.log.1`) | Each run, unless `log_level = "off"`. One line per command with the command name and, on failure, only an error category such as `io:NotFound`. Never file paths, contents or user names. |
| `data/.ecu-write-probe` | Created and deleted at once to check writability |
| `data/notes/*.md` (+ `notes/.trash/`) | When you create notes with `ecu notes`. Plain Markdown on the drive. Deleting moves a note to the trash folder. |
| `data/homelab.toml` | When you save hosts with `ecu home add`: names, host names/IPs, user names, ports, dashboard URLs and SSH key **paths**. Passwords, tokens and key contents are refused, including `user:password@` and `?token=` in URLs. |

In **ephemeral mode** (no portable home found) ECU writes nothing at all.

## Files the operating system may create
These are created by the OS, not by ECU, and are outside ECU's control:
- **Windows:** Prefetch entries (`C:\Windows\Prefetch\ECU.EXE-*.pf`) and recent-file or jump-list
  entries if launched from Explorer. SmartScreen may look up unsigned executables.
- **macOS:** `.DS_Store`, plus `._*` AppleDouble files on exFAT drives. Gatekeeper records a
  quarantine attribute on downloaded files.
- **Linux:** none known for a terminal program. Desktop environments may record recent files.

## Network tools (opt-in)
`ecu sec hosts <cidr>` sends one ICMP echo request per address (plus retries) to the range you
give it and listens for replies. Nothing else is sent.
- **Off by default.** Requires `network.enabled = true` in `data/config.toml`.
- **Scope.** Private, CGNAT/Tailscale, link-local and loopback ranges only, unless you pass
  `--allow-public` for a network you own or are authorized to test. Multicast and reserved space are
  always refused. At most 65 534 addresses (a /16) per sweep.
- **No privileges.** No administrator or root rights are used (Windows IcmpSendEcho; unprivileged
  ICMP sockets on Linux and macOS).
- **Nothing is stored about your network.** Results go to your terminal only. The log records the
  prefix length and counts (e.g. `prefix=/24 hosts=254 up=7`), never addresses.

## Home lab commands (opt-in)
`ecu home ssh` runs your system's OpenSSH client against a host you saved. Authentication is
handled by ssh itself, using your keys or agent; ECU never sees a password. `ecu home open` hands the
host's dashboard URL to your browser, and `ecu home check` makes TCP connections to its ssh, web and
service ports. All three need `network.enabled = true`. The log records only counts, never host names.

## Browser dashboard
`web/index.html` makes no network requests. A Content-Security-Policy restricts it to its own files.
It stores nothing: no cookies, no `localStorage`. Files you pick for checksums or notes imports are
read locally by the browser and never uploaded. The Notes panel keeps edits in the page until you
export them, as a download you start.

## Exiting
Press `q`, `Esc` or `Ctrl+C` in the dashboard. The terminal is restored and no process stays behind.
