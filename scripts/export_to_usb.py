#!/usr/bin/env python3
"""Copy the packaged ECU folder (dist/ECU) onto a removable drive.

    python scripts/export_to_usb.py --target E:\\          # dry run: shows the plan
    python scripts/export_to_usb.py --target E:\\ --yes    # actually copy

Safety rules:
  * Dry run unless --yes is given.
  * Refuses the system drive and (on Windows) any drive that is not reported
    as removable. On Linux/macOS the target must be under /media, /run/media
    or /Volumes.
  * Writes only inside <target>/ECU. Never deletes anything outside it.
    Files inside <target>/ECU/data (your settings and logs) are never touched.
  * Never formats, partitions or modifies the drive in any other way.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "dist" / "ECU"
PRESERVE = {"data"}  # user data on the drive is never overwritten or removed


def is_removable_windows(drive: str) -> bool:
    import ctypes

    DRIVE_REMOVABLE = 2
    return ctypes.windll.kernel32.GetDriveTypeW(ctypes.c_wchar_p(drive)) == DRIVE_REMOVABLE


def check_target(target: Path) -> str | None:
    """Return a refusal reason, or None if the target is acceptable."""
    if not target.exists():
        return f"{target} does not exist"
    if os.name == "nt":
        drive = target.drive + "\\"
        system = os.environ.get("SystemDrive", "C:") + "\\"
        if drive.upper() == system.upper():
            return f"{drive} is the system drive"
        if not is_removable_windows(drive):
            return f"{drive} is not reported as a removable drive"
    else:
        resolved = str(target.resolve())
        if not resolved.startswith(("/media/", "/run/media/", "/Volumes/")):
            return f"{resolved} is not under /media, /run/media or /Volumes"
    return None


def digest(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def plan(dest: Path) -> tuple[list[tuple[Path, Path]], list[Path]]:
    copies, stale = [], []
    for src in sorted(p for p in SRC.rglob("*") if p.is_file()):
        rel = src.relative_to(SRC)
        if rel.parts[0] in PRESERVE and (dest / rel).exists():
            continue
        dst = dest / rel
        if not dst.exists() or dst.stat().st_size != src.stat().st_size or digest(dst) != digest(src):
            copies.append((src, dst))
    if dest.exists():
        wanted = {p.relative_to(SRC) for p in SRC.rglob("*") if p.is_file()}
        for p in dest.rglob("*"):
            rel = p.relative_to(dest)
            if p.is_file() and rel.parts[0] not in PRESERVE and rel not in wanted:
                stale.append(p)
    return copies, stale


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target", required=True, help="root of the USB drive, e.g. E:\\ or /media/me/USB")
    ap.add_argument("--yes", action="store_true", help="perform the copy (default is a dry run)")
    ap.add_argument("--prune", action="store_true", help="also remove files in <target>/ECU that are no longer in the package (never data/)")
    args = ap.parse_args()

    if not SRC.is_dir():
        sys.exit("dist/ECU not found — run `python scripts/package.py` first")
    target = Path(args.target)
    reason = check_target(target)
    if reason:
        sys.exit(f"refusing: {reason}")
    dest = target / "ECU"

    copies, stale = plan(dest)
    total = sum(s.stat().st_size for s, _ in copies)
    free = shutil.disk_usage(target).free
    print(f"source : {SRC}")
    print(f"target : {dest}")
    print(f"copy   : {len(copies)} file(s), {total / 1024 / 1024:.1f} MiB  (free on drive: {free / 1024**3:.1f} GiB)")
    for _, dst in copies:
        print(f"  + {dst.relative_to(target)}")
    if stale:
        print(f"stale  : {len(stale)} file(s) no longer in the package" + ("" if args.prune else " (kept; use --prune to remove)"))
        for p in stale:
            print(f"  - {p.relative_to(target)}")
    if total > free:
        sys.exit("refusing: not enough free space")
    if not args.yes:
        print("\ndry run — nothing was written. Re-run with --yes to copy.")
        return 0

    for src, dst in copies:
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    if args.prune:
        for p in stale:
            assert dest in p.parents and "data" not in p.relative_to(dest).parts[:1]
            p.unlink()
    # verify
    bad = [dst for src, dst in copies if digest(dst) != digest(src)]
    if bad:
        sys.exit(f"verification FAILED for {len(bad)} file(s)")
    print(f"\ncopied and verified {len(copies)} file(s). Safely eject the drive before unplugging.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
