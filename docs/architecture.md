# Architecture

```
            ┌──────────────┐
            │   ecu-cli    │  clap command tree, JSON output, exit codes
            └──────┬───────┘
         ┌─────────┼──────────┬──────────────┐
         ▼         ▼          ▼              ▼
   ┌──────────┐ ┌────────┐ ┌────────────┐ ┌──────────────┐
   │ ecu-tui  │ │ecu-core│ │ecu-hardware│ │ ecu-platform │
   │ intro +  │ │ brand  │ │ snapshot   │ │ os/arch      │
   │ dashboard│ │ config │ │ sysinfo /  │ │ home resolve │
   │ (ratatui)│ │ hash   │ │ fixtures   │ │ term caps    │
   └──────────┘ │ logging│ └────────────┘ │ (std only)   │
                │ catalog│                └──────────────┘
                └────────┘
                     ▲
              ┌──────┴──────┐
              │   ecu-sec   │  opt-in: tokio ICMP sweep, CIDR + range policy
              │  (tokio,    │  Windows: IcmpSendEcho (only unsafe module)
              │   socket2)  │  Unix: unprivileged ICMP datagram sockets
              └─────────────┘
```

`ecu-cli` depends on `ecu-sec` and checks `network.enabled` before calling it.
`ecu-sec` applies the range policy before sending anything.

**Startup** (`ecu-cli/src/context.rs`):
1. Detect the platform.
2. Resolve the home (flag → `ECU_HOME` → `ecu.portable` marker → ephemeral).
3. Probe the terminal.
4. Load the config. In a persistent home a default config is created inside `data/`; in ephemeral
   mode defaults are used.
5. Start the file logger, in a persistent home only.
6. Dispatch the command. With no command on an interactive terminal, this means the dashboard.

**Dashboard** (`ecu-tui`):
- **Intro.** `Intro::render(elapsed, …)` is a pure function of time, so it can be tested frame by frame.
  Boot checks show real values. Any key skips it.
- **App.** `App` holds state and input handling. `ui::draw` renders. The event loop polls input every
  100 ms and refreshes the hardware snapshot every second.
- **Hashing.** Hashing runs on a background thread with an atomic progress counter and cancel flag.
- **Terminal safety.** The terminal is restored on exit, on error, and from a panic hook.

**Portability:**
- Brand assets are embedded at compile time.
- Linux builds are static musl binaries.
- The release profile uses thin LTO, strip and `panic = "abort"`, giving roughly 1.6 MB on Windows
  x86_64.
