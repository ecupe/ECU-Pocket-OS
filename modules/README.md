# Optional modules

Kept separate from the core so the base toolkit stays small. Each folder will
become a crate or plugin when its phase starts.

| Module | Phase | Scope |
|---|---|---|
| `developer/` | 4 | JSON/XML formatting, regex tester, encoders, Git helpers |
| `homelab/` | 7 | SSH profiles, Proxmox/Ubuntu/Minecraft shortcuts. Uses system SSH and agents; never stores plaintext credentials. |
| `vault/` | 8 | Encrypted storage built on audited libraries (e.g. age), with manual lock and unlock |
| `ai/` | 9 | Optional llama.cpp-based offline assistant, with a RAM and storage evaluation first |
| `embedded/` | later | Read-only serial and board info for boards you own. Firmware writing only with separate, explicit authorization. |
