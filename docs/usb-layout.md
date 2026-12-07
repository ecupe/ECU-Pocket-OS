# USB drive layout

```
E:\                       (exFAT recommended; any existing files are left alone)
└── ECU\
    ├── ecu.portable      marker: tells ecu this folder is its home
    ├── START-HERE.txt
    ├── ECU.cmd           Windows launcher (picks x86_64 or ARM64)
    ├── ecu.sh            Linux/macOS launcher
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

- Nothing runs on insertion. You start `ECU.cmd`, `ecu.sh` or `web/index.html` yourself.
- `ecu` finds its home by looking for `ecu.portable` up to three folders above the binary.
- Delete `data\` contents to reset ECU. Delete the whole `ECU\` folder to remove it completely.
- On Linux, if the drive is mounted `noexec`, see compatibility.md for the workaround.
