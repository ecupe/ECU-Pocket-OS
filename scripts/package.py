#!/usr/bin/env python3
"""Assemble the portable ECU folder and a release zip.

    python scripts/package.py                       # host build from target/release
    python scripts/package.py --bin linux-x86_64=path/to/ecu --bin ...

Output (inside ./dist, or the folder given with --dist; nothing else is touched):
    dist/ECU/                      the folder you copy to the USB drive
    dist/ecu-pocket-os-v<ver>.zip  the same folder, zipped
Stdlib only. Nothing is written outside dist/.
"""
from __future__ import annotations

import argparse
import hashlib
import platform
import shutil
import sys
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
OUT = DIST / "ECU"
DOCS = ["README.md", "PRIVACY.md", "SECURITY.md", "CHANGELOG.md", "THIRD-PARTY-NOTICES.md", "LICENSE"]
DOC_DIR_FILES = ["compatibility.md", "usb-layout.md", "building.md", "storage-budget.md"]

# Files that must keep the exec bit inside the zip (Linux/macOS).
EXECUTABLES = ("ecu", "ecu.sh", "ECU.command")

TRIPLES = {
    "x86_64-pc-windows-msvc": "windows-x86_64",
    "aarch64-pc-windows-msvc": "windows-aarch64",
    "x86_64-unknown-linux-musl": "linux-x86_64",
    "aarch64-unknown-linux-musl": "linux-aarch64",
    "x86_64-apple-darwin": "macos-x86_64",
    "aarch64-apple-darwin": "macos-aarch64",
}


def version() -> str:
    data = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    return data["workspace"]["package"]["version"]


def channel() -> str:
    brand = tomllib.loads((ROOT / "assets" / "branding" / "brand.toml").read_text(encoding="utf-8"))
    return brand["identity"]["channel"]


def host_slug() -> str:
    os_name = {"Windows": "windows", "Linux": "linux", "Darwin": "macos"}[platform.system()]
    arch = {"AMD64": "x86_64", "x86_64": "x86_64", "ARM64": "aarch64", "aarch64": "aarch64", "arm64": "aarch64"}[
        platform.machine()
    ]
    return f"{os_name}-{arch}"


def discover() -> dict[str, Path]:
    found: dict[str, Path] = {}
    for triple, slug in TRIPLES.items():
        exe = "ecu.exe" if "windows" in triple else "ecu"
        p = ROOT / "target" / triple / "release" / exe
        if p.is_file():
            found[slug] = p
    host = host_slug()
    exe = "ecu.exe" if host.startswith("windows") else "ecu"
    p = ROOT / "target" / "release" / exe
    if p.is_file() and host not in found:
        found[host] = p
    return found


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--bin", action="append", default=[], metavar="SLUG=PATH", help="add a binary, e.g. linux-x86_64=ecu")
    ap.add_argument("--no-zip", action="store_true")
    ap.add_argument("--dist", type=Path, default=ROOT / "dist", help="output folder (default: ./dist)")
    args = ap.parse_args()
    global DIST, OUT
    DIST = args.dist.resolve()
    OUT = DIST / "ECU"

    ver = version()
    bins = discover()
    for spec in args.bin:
        slug, _, path = spec.partition("=")
        if slug not in TRIPLES.values() or not Path(path).is_file():
            sys.exit(f"bad --bin {spec!r}")
        bins[slug] = Path(path)
    if not bins:
        sys.exit("no binaries found — run `cargo build --release` first")

    # Safety: only ever delete our own output folder inside ./dist.
    if DIST.is_symlink() or OUT.is_symlink():
        sys.exit("refusing: the output folder or its ECU folder is a link")
    if OUT.exists():
        # Only ever delete <output>/ECU, and only if it really is a previous package.
        if OUT.resolve().parent != DIST or not (OUT / "ecu.portable").is_file():
            sys.exit(f"refusing to delete {OUT}: it does not look like an ECU package")
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)  # DIST is created as needed

    for slug, src in sorted(bins.items()):
        dst = OUT / "bin" / slug / ("ecu.exe" if slug.startswith("windows") else "ecu")
        dst.parent.mkdir(parents=True)
        shutil.copy2(src, dst)
        if not slug.startswith("windows"):
            dst.chmod(0o755)

    shutil.copytree(ROOT / "web", OUT / "web", ignore=shutil.ignore_patterns("tests", "*.test.js", "node_modules"))
    (OUT / "docs").mkdir()
    for name in DOCS:
        if (ROOT / name).is_file():
            shutil.copy2(ROOT / name, OUT / "docs" / name)
    for name in DOC_DIR_FILES:
        if (ROOT / "docs" / name).is_file():
            shutil.copy2(ROOT / "docs" / name, OUT / "docs" / name)
    # Normalise launcher line endings regardless of how git checked them out.
    for name, eol in (("ECU.cmd", b"\r\n"), ("ecu.sh", b"\n"), ("ECU.command", b"\n")):
        raw = (ROOT / "scripts" / "launchers" / name).read_bytes()
        (OUT / name).write_bytes(eol.join(raw.replace(b"\r\n", b"\n").split(b"\n")))
    for name in ("ecu.sh", "ECU.command"):
        (OUT / name).chmod(0o755)
    # ECU shell support files: .cmd with CRLF, everything else LF.
    (OUT / "shell").mkdir()
    for src in sorted((ROOT / "scripts" / "launchers" / "shell").iterdir()):
        eol = b"\r\n" if src.suffix == ".cmd" else b"\n"
        raw = src.read_bytes().replace(b"\r\n", b"\n").split(b"\n")
        (OUT / "shell" / src.name).write_bytes(eol.join(raw))

    (OUT / "ecu.portable").write_text(
        f"# ECU Pocket OS portable marker — MECU Interactive\n"
        f"# The presence of this file tells `ecu` that this folder is its home.\n"
        f"# ECU stores settings and logs only in the data/ folder next to it.\n"
        f"version = \"{ver}\"\n",
        encoding="utf-8",
        newline="\n",
    )
    data = OUT / "data"
    data.mkdir()
    (data / "README.txt").write_text(
        "ECU stores its settings (config.toml) and logs (logs/) here.\n"
        "Delete this folder's contents at any time to reset ECU.\n",
        encoding="utf-8",
    )
    platforms = ", ".join(sorted(bins))
    (OUT / "START-HERE.txt").write_text(
        f"""MECU INTERACTIVE
ECU · POCKET OS  v{ver} ({channel()})
Your digital toolkit. Everywhere.

Nothing on this drive runs by itself. Start it yourself:

  Windows        double-click ECU.cmd       ECU shell in Windows Terminal: dashboard, then a prompt
  macOS          double-click ECU.command   ECU shell in Terminal (first time: Control-click > Open)
  Linux          ./ecu.sh in a terminal     or  . shell/env.sh  to put ecu on your PATH
  Any browser    open web/index.html        works without installing anything

In the ECU shell, press q in the dashboard to reach the prompt, where `ecu`
commands and normal system commands both work. Type `ecu` to reopen the
dashboard and `exit` to close the window.

Builds in this package: {platforms}

ECU needs no administrator rights, makes no network connections, and only
writes inside the data/ folder next to this file (wherever you put this
folder: a USB drive, or your disk if you unzip it there). See docs/PRIVACY.md.
Verify the download: SHA256SUMS.txt lists a checksum for every file
(check with:  ecu hash <file> --verify <digest>).
""",
        encoding="utf-8",
    )

    files = sorted(p for p in OUT.rglob("*") if p.is_file())
    sums = "".join(f"{sha256(p)}  {p.relative_to(OUT).as_posix()}\n" for p in files)
    (OUT / "SHA256SUMS.txt").write_text(sums, encoding="utf-8", newline="\n")

    total = sum(p.stat().st_size for p in OUT.rglob("*") if p.is_file())
    print(f"assembled {OUT}  ({len(files) + 1} files, {total / 1024 / 1024:.1f} MiB)  builds: {platforms}")

    if not args.no_zip:
        zpath = DIST / f"ecu-pocket-os-v{ver}.zip"
        with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for p in sorted(OUT.rglob("*")):
                arc = Path("ECU") / p.relative_to(OUT)
                if p.is_dir():
                    continue
                info = zipfile.ZipInfo.from_file(p, arc.as_posix())
                if p.name in EXECUTABLES:
                    info.external_attr = (0o755 & 0xFFFF) << 16
                with p.open("rb") as f:
                    z.writestr(info, f.read(), zipfile.ZIP_DEFLATED)
        (DIST / f"{zpath.name}.sha256").write_text(f"{sha256(zpath)}  {zpath.name}\n", encoding="utf-8", newline="\n")
        print(f"wrote {zpath}  ({zpath.stat().st_size / 1024 / 1024:.1f} MiB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
