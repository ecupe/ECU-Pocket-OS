# Building ECU Pocket OS

## Prerequisites
- Rust stable (the toolchain is pinned by `rust-toolchain.toml`): `winget install Rustlang.Rustup`, or rustup.rs.
- Windows: Visual Studio or Build Tools with the "Desktop development with C++" workload (the MSVC linker).
- Python 3.11+ for the scripts. Pillow is needed only to regenerate the logo renditions.
- Node 18+ only for running the browser dashboard's unit tests.

## Everyday commands
```
cargo run                      # dashboard; uses ./dev-home as the portable home
cargo run -- hardware          # any subcommand
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
node --test "web/tests/*.test.js"
```
To update snapshots after an intentional UI change, run `INSTA_UPDATE=always cargo test -p ecu-tui`,
then review the diff of `crates/ecu-tui/src/snapshots/*.snap` before committing.

## Release build and package
```
cargo build --release --locked
python scripts/third_party_notices.py      # refresh THIRD-PARTY-NOTICES.md
python scripts/package.py                  # dist/ECU + dist/ecu-pocket-os-v<ver>.zip
```
`package.py` picks up the host build from `target/release` and any cross builds in
`target/<triple>/release`, or you can pass them with `--bin linux-x86_64=path/to/ecu`.

## Cross-compilation
CI (`.github/workflows/release.yml`) builds every target on native or cross runners. Locally:

| Target | Command | Needs |
|---|---|---|
| `aarch64-pc-windows-msvc` | `rustup target add aarch64-pc-windows-msvc` then `cargo build --release --target aarch64-pc-windows-msvc` | VS "MSVC ARM64 build tools" component |
| `x86_64-unknown-linux-musl` | inside WSL or Linux: `rustup target add x86_64-unknown-linux-musl` and `sudo apt install musl-tools` | Linux environment |
| macOS | build on a Mac or use CI | Xcode command-line tools |

## Copying to a USB drive
```
python scripts/export_to_usb.py --target E:\          # dry run: prints the plan
python scripts/export_to_usb.py --target E:\ --yes    # copy + verify checksums
```
The script refuses the system drive and non-removable drives, writes only inside `E:\ECU`, never
touches `E:\ECU\data` (your settings), and never formats anything. exFAT is the recommended file
system so that every OS can read the drive.
