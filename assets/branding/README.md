# Branding: MECU INTERACTIVE · ECU Pocket OS

**Brand hierarchy**

- **MECU INTERACTIVE** with the **Eagle** emblem is the lead brand (the studio ident).
- **ECU** is the owner name and subname, shown as `ECU · POCKET OS`.

| File | Purpose |
|---|---|
| `mecu-logo.webp` | Official logo as supplied (cream on black). **Source of truth.** |
| `mecu-logo-transparent.png` | Full logo with wordmark, cream on transparent. |
| `mecu-emblem.png` | Eagle-over-M emblem only, cream on transparent. Used by the web dashboard. |
| `eagle.txt` | Half-block terminal rendition, 40 columns. Any Unicode font, including Consolas. |
| `eagle-braille.txt` | Braille terminal rendition, 40 columns. Finer detail, needs a font with braille glyphs. |
| `brand.toml` | Names, tagline and palette, including the logo cream `#FCF7EB`. The TUI embeds it at build time. |

The terminal renditions and `brand.toml` are compiled into the `ecu` binary, so
a portable build never reads these files at runtime. In the terminal, the
"MECU INTERACTIVE" wordmark is drawn as real text so it stays crisp at any size.

## Regenerating after a logo change

The two terminal renditions need Pillow installed.

```
python tools/python/logo_to_ansi.py assets/branding/mecu-logo.webp --emblem-only --width 40 > assets/branding/eagle.txt
python tools/python/logo_to_ansi.py assets/branding/mecu-logo.webp --emblem-only --width 40 --mode braille > assets/branding/eagle-braille.txt
cargo test -p ecu-core brand
```

Then rebuild with `cargo build --release`. The intro, the dashboard header and `ecu version` pick up the change, and no code changes are needed.

Keep each rendition within **44 columns × 12 rows**, so the intro still fits an
80×24 terminal. The `brand` tests enforce this.
