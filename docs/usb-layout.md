# USB drive layout

```
E:\                       (exFAT recommended; any existing files are left alone)
└── ECU\
    ├── ecu.portable      marker: tells ecu this folder is its home
    ├── START-HERE.txt
    ├── ECU.cmd           Windows launcher: double-click → Windows Terminal window (x86_64/ARM64)
    ├── ECU.command       macOS launcher: double-click in Finder → Terminal.app
    ├── ecu.sh            Linux/macOS launcher for a terminal
    ├── shell\
    │   ├── ecu-shell.cmd  Windows ECU shell (dashboard, then an ECU prompt)
    │   └── env.sh         `. shell/env.sh` puts ecu on PATH (Linux/macOS)
    ├── bin\
    │   ├── windows-x86_64\ecu.exe
    │   ├── windows-aarch64\ecu.exe
    │   ├── linux-x86_64\ecu        (static musl)
    │   ├── linux-aarch64\ecu       (static musl; Raspberry Pi 64-bit)
    │   ├── macos-x86_64\ecu
    │   └── macos-aarch64\ecu
    ├── web\index.html    offline browser dashboard
    ├── docs\
    ├── data\             settings and logs (created and used by ecu)
    └── SHA256SUMS.txt
```

- Nothing runs on insertion. You start `ECU.cmd`, `ECU.command`, `ecu.sh` or `web/index.html` yourself.
- Double-clicking `ECU.cmd` opens the **ECU shell** in a new Windows Terminal window ("ECU Pocket OS",
  120×36): the dashboard first, then, after `q`, a `cmd` prompt with `ecu` on its PATH. Without
  Windows Terminal, or with `ECU_NO_WT=1`, the ECU shell opens in the current console instead.
  With arguments (`ECU.cmd hash file.iso`) it runs that one command. From inside an existing Windows
  Terminal it opens the dashboard in place.
- The Windows ECU shell uses `cmd.exe`, which needs no script policy changes. PowerShell would need
  its execution policy bypassed, and ECU does not get around OS restrictions. Type `powershell` at
  the ECU prompt to switch; `ecu` stays on the PATH.
- `ecu` finds its home by looking for `ecu.portable` up to three folders above the binary.
- Delete `data\` contents to reset ECU. Delete the whole `ECU\` folder to remove it completely.
- On Linux, if the drive is mounted `noexec`, see compatibility.md for the workaround.
