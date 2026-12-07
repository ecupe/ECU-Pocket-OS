#!/usr/bin/env python3
"""Copy the packaged ECU folder (dist/ECU) onto a removable drive.

    python scripts/export_to_usb.py --target E:\\          # dry run: shows the plan
    python scripts/export_to_usb.py --target E:\\ --yes    # actually copy

Safety rules:
  * Dry run unless --yes is given.
  * Refuses the system drive and any drive the OS does not report as
    removable / hot-pluggable (Windows: GetDriveTypeW; Linux: lsblk RM/HOTPLUG;
    macOS: diskutil). If removability cannot be determined, it refuses.
  * Writes only inside <target>/ECU. Every path is resolved and must stay
    inside it; symbolic links and junctions are never followed, written
    through or deleted through — the script refuses to continue if it finds one.
  * Existing files in <target>/ECU/data (your settings and logs) are never
    modified or deleted (matched case-insensitively).
  * Never formats, partitions or modifies the drive in any other way.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "dist" / "ECU"
PRESERVE = "data"  # user data on the drive is never overwritten or removed


class Refused(Exception):
    pass


# ---------------------------------------------------------------- removability

def is_removable_windows(path: Path) -> bool:
    import ctypes

    DRIVE_REMOVABLE = 2
    drive = path.drive + "\\"
    return ctypes.windll.kernel32.GetDriveTypeW(ctypes.c_wchar_p(drive)) == DRIVE_REMOVABLE


def is_removable_linux(path: Path) -> bool:
    try:
        src = subprocess.run(["findmnt", "-no", "SOURCE", "--target", str(path)],
                             capture_output=True, text=True, check=True).stdout.strip()
        out = subprocess.run(["lsblk", "-nso", "RM,HOTPLUG", src],
                             capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return False
    # -s walks up to the parent disk; any "1" in RM or HOTPLUG means removable/USB.
    return any(tok == "1" for tok in out.split())


def is_removable_macos(path: Path) -> bool:
    try:
        out = subprocess.run(["diskutil", "info", str(path)], capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return False
    info = {k.strip(): v.strip() for k, _, v in (l.partition(":") for l in out.splitlines()) if v}
    return (
        info.get("Removable Media") in ("Removable", "Yes")
        or info.get("Protocol") == "USB"
        or info.get("Device Location") == "External"
    )


def check_target(target: Path) -> None:
    if not target.is_dir():
        raise Refused(f"{target} is not an existing folder")
    if is_link(target):
        raise Refused(f"{target} is a link")
    real = target.resolve()
    if os.name == "nt":
        system = os.environ.get("SystemDrive", "C:").upper()
        if real.drive.upper() == system:
            raise Refused(f"{real.drive} is the system drive")
        if not is_removable_windows(real):
            raise Refused(f"{real.drive} is not reported as a removable drive")
    elif sys.platform == "darwin":
        if not str(real).startswith("/Volumes/") or not is_removable_macos(real):
            raise Refused(f"{real} is not a removable/external volume (diskutil)")
    else:
        if not str(real).startswith(("/media/", "/run/media/", "/mnt/")) or not is_removable_linux(real):
            raise Refused(f"{real} is not on a removable/hot-plug device (lsblk RM/HOTPLUG)")


# ---------------------------------------------------------------- link safety

def is_link(p: Path) -> bool:
    try:
        return p.is_symlink() or (hasattr(p, "is_junction") and p.is_junction())
    except OSError:
        return True  # unreadable: treat as unsafe


def safe_dest_path(dest_real: Path, rel: Path) -> Path:
    """Return dest/rel after checking that no component is a link and that the
    resolved location stays inside dest. Raises Refused otherwise."""
    p = dest_real
    for part in rel.parts:
        p = p / part
        if p.exists() or p.is_symlink():
            if is_link(p):
                raise Refused(f"{p} is a link — refusing to write through it")
    resolved = p.resolve()
    if not resolved.is_relative_to(dest_real):
        raise Refused(f"{p} resolves outside {dest_real}")
    return p


def walk_files(base: Path):
    """Yield files under base without following links. Raises on any link."""
    for dirpath, dirnames, filenames in os.walk(base, followlinks=False):
        d = Path(dirpath)
        for name in dirnames + filenames:
            if is_link(d / name):
                raise Refused(f"{d / name} is a link — remove it before exporting")
        for name in filenames:
            yield d / name


def preserved(rel: Path) -> bool:
    return rel.parts[0].casefold() == PRESERVE


def digest(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


# ---------------------------------------------------------------- plan / apply

def plan(dest: Path) -> tuple[list[tuple[Path, Path]], list[Path]]:
    copies: list[tuple[Path, Path]] = []
    stale: list[Path] = []
    wanted = set()
    for src in sorted(walk_files(SRC)):
        rel = src.relative_to(SRC)
        wanted.add(Path(*[p.casefold() for p in rel.parts]))
        dst = dest / rel
        if preserved(rel) and (dst.exists() or any((dest / c).exists() for c in case_variants(dest, rel))):
            continue  # never touch existing user data
        if dst.exists():
            if not dst.is_file():
                raise Refused(f"{dst} exists and is not a file")
            if dst.stat().st_size == src.stat().st_size and digest(dst) == digest(src):
                continue
        copies.append((src, dst))
    if dest.exists():
        for p in walk_files(dest):
            rel = p.relative_to(dest)
            if preserved(rel):
                continue
            if Path(*[x.casefold() for x in rel.parts]) not in wanted:
                stale.append(p)
    return copies, stale


def case_variants(dest: Path, rel: Path) -> list[Path]:
    """Existing top-level folders in dest whose name matches rel.parts[0] case-insensitively."""
    if not dest.exists():
        return []
    first = rel.parts[0].casefold()
    return [Path(e.name, *rel.parts[1:]) for e in dest.iterdir() if e.name.casefold() == first]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target", required=True, help="root of the USB drive, e.g. E:\\ or /media/me/USB")
    ap.add_argument("--yes", action="store_true", help="perform the copy (default is a dry run)")
    ap.add_argument("--prune", action="store_true",
                    help="also remove files in <target>/ECU that are no longer in the package (never data/)")
    args = ap.parse_args()

    if not SRC.is_dir():
        print("dist/ECU not found — run `python scripts/package.py` first", file=sys.stderr)
        return 1
    target = Path(args.target)
    try:
        check_target(target)
        dest = target / "ECU"
        if dest.exists() or dest.is_symlink():
            if is_link(dest):
                raise Refused(f"{dest} is a link")
            if not dest.is_dir():
                raise Refused(f"{dest} exists and is not a folder")
        dest_real = dest.resolve()
        if not dest_real.is_relative_to(target.resolve()):
            raise Refused(f"{dest} resolves outside the drive")
        copies, stale = plan(dest)
        # Validate every destination before writing anything.
        checked = [(s, safe_dest_path(dest_real, d.relative_to(dest))) for s, d in copies]
        prune = [safe_dest_path(dest_real, p.relative_to(dest)) for p in stale] if args.prune else []
    except Refused as e:
        print(f"refusing: {e}", file=sys.stderr)
        return 1

    total = sum(s.stat().st_size for s, _ in checked)
    free = shutil.disk_usage(target).free
    print(f"source : {SRC}")
    print(f"target : {dest_real}")
    print(f"copy   : {len(checked)} file(s), {total / 1024 / 1024:.1f} MiB  (free on drive: {free / 1024**3:.1f} GiB)")
    for _, dst in checked:
        print(f"  + {dst}")
    if stale:
        print(f"stale  : {len(stale)} file(s) no longer in the package" + ("" if args.prune else " (kept; use --prune to remove)"))
        for p in stale:
            print(f"  - {p}")
    if total > free:
        print("refusing: not enough free space", file=sys.stderr)
        return 1
    if not args.yes:
        print("\ndry run — nothing was written. Re-run with --yes to copy.")
        return 0

    for src, dst in checked:
        dst.parent.mkdir(parents=True, exist_ok=True)
        # Re-check right before writing (the drive could have changed).
        safe_dest_path(dest_real, dst.relative_to(dest_real))
        shutil.copyfile(src, dst, follow_symlinks=False)
    for p in prune:
        safe_dest_path(dest_real, p.relative_to(dest_real))
        if preserved(p.relative_to(dest_real)):
            raise SystemExit("internal error: refusing to delete user data")
        p.unlink()
    bad = [dst for src, dst in checked if digest(dst) != digest(src)]
    if bad:
        print(f"verification FAILED for {len(bad)} file(s)", file=sys.stderr)
        return 1
    print(f"\ncopied and verified {len(checked)} file(s). Safely eject the drive before unplugging.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
