# Storage budget (32 GB drive, ≈ 29.8 GiB usable)

These are configurable **soft budgets**, not partitions.

| Area | Budget | v1.0.1 actual |
|---|---|---|
| Bootable environments (Phase 10) | 8 GiB | 0 |
| Native applications and utilities | 5 GiB | ≈ 1.6 MB per binary (Windows x86_64 release); six targets total roughly 10–15 MB |
| Optional offline AI (Phase 9) | 4 GiB | 0 |
| Encrypted storage (Phase 8) | 3 GiB | 0 |
| Documentation and knowledge base | 2 GiB | < 1 MB |
| Browser dashboard | (in docs budget) | ≈ 0.2 MB |
| Free | ≈ 7.8 GiB | — |

`ecu doctor` reports free space on the volume holding the portable home. Whether a bootable layout
needs a separate partition (versus a Ventoy-style image file) is a Phase 10 decision, to be made
after VM testing.
