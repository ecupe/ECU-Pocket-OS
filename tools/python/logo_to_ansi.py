#!/usr/bin/env python3
"""Convert the MECU Interactive logo into terminal art for ECU Pocket OS.

Usage:
    python tools/python/logo_to_ansi.py IMAGE [--width 44] [--mode halfblock|braille]
                                        [--emblem-only] [--threshold 128] [--invert]

* Crops to the light (foreground) pixels automatically.
* --emblem-only drops the wordmark under the emblem (the text is rendered
  as real terminal text instead, which stays crisp at any size).
* halfblock: each cell = 1x2 pixels using ' ', '▀', '▄', '█' (works in any
  Unicode font, including Consolas).
* braille:   each cell = 2x4 pixels (finer detail; needs a font with braille).

Requires Pillow (pip install pillow). Writes UTF-8 to stdout.
"""
from __future__ import annotations

import argparse
import sys

from PIL import Image, ImageOps


def load_mask(path: str, threshold: int, invert: bool) -> Image.Image:
    img = Image.open(path).convert("RGBA")
    # Composite onto black so transparent areas count as background.
    bg = Image.new("RGBA", img.size, (0, 0, 0, 255))
    gray = Image.alpha_composite(bg, img).convert("L")
    if invert:
        gray = ImageOps.invert(gray)
    return gray.point(lambda v: 255 if v >= threshold else 0, mode="L")


def crop_emblem(mask: Image.Image, emblem_only: bool) -> Image.Image:
    box = mask.getbbox()
    if box is None:
        sys.exit("image has no foreground pixels at this threshold")
    mask = mask.crop(box)
    if not emblem_only:
        return mask
    # The wordmark sits below the emblem, separated by a band of empty rows.
    w, h = mask.size
    px = mask.load()
    rows = [any(px[x, y] for x in range(w)) for y in range(h)]
    # Find the last empty band in the lower half and cut above it.
    y = h - 1
    while y > h // 2 and rows[y]:
        y -= 1
    while y > h // 2 and not rows[y]:
        y -= 1
    if y > h // 2:
        mask = mask.crop((0, 0, w, y + 1))
        box = mask.getbbox()
        mask = mask.crop(box) if box else mask
    return mask


def halfblock(mask: Image.Image, width: int) -> list[str]:
    w, h = mask.size
    height = max(2, round(h * width / w))
    height += height % 2
    small = mask.resize((width, height), Image.Resampling.LANCZOS)
    px = small.load()
    on = lambda x, y: px[x, y] >= 128
    lines = []
    for y in range(0, height, 2):
        row = []
        for x in range(width):
            top, bot = on(x, y), on(x, y + 1)
            row.append("█" if top and bot else "▀" if top else "▄" if bot else " ")
        lines.append("".join(row).rstrip())
    return lines


def braille(mask: Image.Image, width: int) -> list[str]:
    w, h = mask.size
    pw = width * 2
    ph = max(4, round(h * pw / w))
    ph += (-ph) % 4
    small = mask.resize((pw, ph), Image.Resampling.LANCZOS)
    px = small.load()
    dots = [(0, 0, 0x01), (0, 1, 0x02), (0, 2, 0x04), (1, 0, 0x08),
            (1, 1, 0x10), (1, 2, 0x20), (0, 3, 0x40), (1, 3, 0x80)]
    lines = []
    for cy in range(0, ph, 4):
        row = []
        for cx in range(0, pw, 2):
            code = 0
            for dx, dy, bit in dots:
                if px[cx + dx, cy + dy] >= 128:
                    code |= bit
            row.append(chr(0x2800 + code) if code else " ")
        lines.append("".join(row).rstrip())
    return lines


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("image")
    ap.add_argument("--width", type=int, default=44)
    ap.add_argument("--mode", choices=["halfblock", "braille"], default="halfblock")
    ap.add_argument("--emblem-only", action="store_true")
    ap.add_argument("--threshold", type=int, default=128)
    ap.add_argument("--invert", action="store_true")
    args = ap.parse_args()

    mask = crop_emblem(load_mask(args.image, args.threshold, args.invert), args.emblem_only)
    lines = halfblock(mask, args.width) if args.mode == "halfblock" else braille(mask, args.width)
    while lines and not lines[-1].strip():
        lines.pop()
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")  # LF even on Windows
    sys.stdout.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
