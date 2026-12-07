# Security

## Reporting
ECU Pocket OS is a private MECU Interactive project. Report vulnerabilities directly to the project
director, and do not open public issues for security problems.

## Design principles
- Least privilege: there is no elevation, and every operation works as a standard user.
- Read-only by default: hardware diagnostics only read, and hashing never modifies files.
- Network features are opt-in (`network.enabled`, default false), user-initiated and limited to
  destinations the user names. `ecu sec hosts` enforces its range policy inside `ecu-sec` itself,
  before any packet is sent: private/CGNAT/link-local/loopback by default, public only with
  `--allow-public`, multicast/reserved never, max a /16, max 256 probes in flight.
- `ecu home` never stores secrets. `homelab.toml` refuses password, token and key fields, and
  rejects key contents in place of a path. Every profile field is validated (no leading `-`, no
  spaces or shell characters), and ssh is started with an argument list, not a shell, with the
  destination after `--`. On Windows, ssh, Notepad and explorer are started by absolute path, so
  copies planted on the drive are never run.
- Notes and profiles are written with `create_new` or temp-file-and-rename, never through links. Note
  ids are validated against path traversal, and import sanitises hostile ids.
- `unsafe` is denied workspace-wide. The single exception is `crates/ecu-sec/src/sys/win.rs`,
  which wraps three iphlpapi calls (IcmpCreateFile, IcmpSendEcho, IcmpCloseHandle) with a
  documented SAFETY argument for each block.
- No proprietary cryptography: the vault (Phase 8) will use established, audited libraries only.
- No firmware writing without a separate, device-specific, explicit authorization flow (Embedded module).
- Destructive tooling is fenced. `scripts/export_to_usb.py`:
  - dry-runs by default;
  - refuses system drives and drives the OS does not report as removable (Windows `GetDriveTypeW`,
    Linux `lsblk` RM/HOTPLUG, macOS `diskutil`);
  - resolves every path, and refuses symbolic links and junctions anywhere in the destination;
  - writes only inside `<drive>/ECU`, never modifies existing files in `ECU/data`, and never formats
    or partitions.
- Writes by `ecu` never follow links. The probe uses `create_new`, and config and log writes refuse
  link paths. `ecu web --open` launches the browser handler by absolute path.

## Supply chain
- Dependencies are pinned in `Cargo.lock` (`--locked` in CI).
- License policy (permissive only) is enforced by `scripts/third_party_notices.py --check` and `cargo-deny`.
- RustSec advisories are checked by `cargo-deny` in CI.
- Release archives ship with a `SHA256SUMS.txt` that covers every file.
- Binaries are currently **unsigned**. Expect SmartScreen and Gatekeeper warnings until code signing
  is decided (Phase 11).

## Host policy
ECU respects host security policy. If AppLocker, WDAC, Gatekeeper or a `noexec` mount blocks
the binary, that is the intended outcome. Use the browser dashboard instead; never work around the
policy.
