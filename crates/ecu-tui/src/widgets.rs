//! Small text "instruments": hairline gauges, braille sparklines, core cells,
//! letter-spaced labels.

use ratatui::text::{Line, Span};

use crate::theme::{Glyphs, Theme};

/// `S Y S T E M`
pub fn spaced(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .map(String::from)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Dim, letter-spaced section label.
pub fn label<'a>(theme: &Theme, s: &str) -> Span<'a> {
    Span::styled(spaced(s), theme.s_dim())
}

/// Hairline gauge `━━━━━╺─────` as styled spans.
pub fn gauge<'a>(theme: &Theme, g: &Glyphs, ratio: f64, width: usize) -> Vec<Span<'a>> {
    let ratio = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = (ratio * width as f64).round() as usize;
    let mut on: String = std::iter::repeat_n(g.gauge_on, filled.saturating_sub(1)).collect();
    if filled > 0 {
        on.push(if filled >= width {
            g.gauge_on
        } else {
            g.gauge_tip
        });
    }
    let off: String = std::iter::repeat_n(g.gauge_off, width.saturating_sub(filled)).collect();
    vec![
        Span::styled(on, theme.s_accent()),
        Span::styled(off, theme.s_line()),
    ]
}

/// Sparkline of percentages (0–100) fitted to `width` cells, newest on the
/// right. Braille packs two samples per cell with four vertical levels;
/// otherwise one sample per cell with block levels.
pub fn sparkline(g: &Glyphs, samples: &[f32], width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if g.braille() {
        let need = width * 2;
        let start = samples.len().saturating_sub(need);
        let mut vals: Vec<f32> = samples[start..].to_vec();
        while vals.len() < need {
            vals.insert(0, f32::NAN);
        }
        vals.chunks(2)
            .map(|pair| braille_cell(level4(pair[0]), level4(pair[1])))
            .collect()
    } else {
        let start = samples.len().saturating_sub(width);
        let mut out: String = samples[start..]
            .iter()
            .map(|v| g.levels[level8(*v)])
            .collect();
        while out.chars().count() < width {
            out.insert(0, ' ');
        }
        out
    }
}

/// Multi-row chart of percentages (0–100), newest on the right. Returns
/// `rows` strings, top first. Braille gives 4 levels per row and 2 samples
/// per cell; blocks give 8 levels per row and 1 sample per cell.
pub fn chart(g: &Glyphs, samples: &[f32], width: usize, rows: usize) -> Vec<String> {
    if width == 0 || rows == 0 {
        return vec![];
    }
    let per_cell = if g.braille() { 2 } else { 1 };
    let steps = if g.braille() { 4 } else { 8 };
    let need = width * per_cell;
    let start = samples.len().saturating_sub(need);
    let mut vals: Vec<f32> = samples[start..].to_vec();
    while vals.len() < need {
        vals.insert(0, f32::NAN);
    }
    let total = (rows * steps) as f32;
    let level = |v: f32| {
        if v.is_nan() {
            0
        } else {
            ((v.clamp(0.0, 100.0) / 100.0) * total).ceil() as usize
        }
    };
    (0..rows)
        .map(|r| {
            let base = (rows - 1 - r) * steps; // levels below this row
            vals.chunks(per_cell)
                .map(|chunk| {
                    let fill = |v: f32| level(v).saturating_sub(base).min(steps);
                    if g.braille() {
                        braille_cell(fill(chunk[0]) as u8, fill(chunk[1]) as u8)
                    } else {
                        g.levels[fill(chunk[0])]
                    }
                })
                .collect()
        })
        .collect()
}

/// Per-core usage cells, one character per logical core.
pub fn core_cells(g: &Glyphs, per_core: &[f32]) -> String {
    per_core
        .iter()
        .map(|v| g.levels[level8(*v).max(1)])
        .collect()
}

fn level4(v: f32) -> u8 {
    if v.is_nan() {
        0
    } else {
        ((v.clamp(0.0, 100.0) / 100.0) * 4.0).ceil() as u8
    }
}

fn level8(v: f32) -> usize {
    if v.is_nan() {
        0
    } else {
        ((v.clamp(0.0, 100.0) / 100.0) * 8.0).ceil() as usize
    }
}

/// Braille cell with `left`/`right` columns filled bottom-up to 0–4 dots.
fn braille_cell(left: u8, right: u8) -> char {
    const LEFT: [u32; 4] = [0x40, 0x04, 0x02, 0x01]; // dots 7,3,2,1 (bottom → top)
    const RIGHT: [u32; 4] = [0x80, 0x20, 0x10, 0x08]; // dots 8,6,5,4
    let mut code = 0x2800u32;
    for bit in LEFT.iter().take(left.min(4) as usize) {
        code |= bit;
    }
    for bit in RIGHT.iter().take(right.min(4) as usize) {
        code |= bit;
    }
    // An empty pattern is drawn as a plain space: fonts without braille
    // glyphs would otherwise show U+2800 as a box.
    if code == 0x2800 {
        return ' ';
    }
    char::from_u32(code).unwrap_or(' ')
}

/// `key  value` line with a dim key padded to `width`.
pub fn kv<'a>(theme: &Theme, key: &str, value: impl Into<String>, width: usize) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("{key:<width$}"), theme.s_dim()),
        Span::styled(value.into(), theme.s_text()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecu_platform::GlyphLevel;

    #[test]
    fn braille_levels() {
        assert_eq!(braille_cell(0, 0), ' ');
        assert_eq!(braille_cell(4, 4), '⣿');
        assert_eq!(braille_cell(1, 1), '⣀');
        assert_eq!(braille_cell(2, 2), '⣤');
        assert_eq!(braille_cell(3, 3), '⣶');
    }

    #[test]
    fn sparkline_widths() {
        let full = Glyphs::new(GlyphLevel::Full);
        let basic = Glyphs::new(GlyphLevel::Basic);
        let ascii = Glyphs::new(GlyphLevel::Ascii);
        let data = [0.0, 25.0, 50.0, 75.0, 100.0];
        assert_eq!(sparkline(&full, &data, 6).chars().count(), 6);
        assert_eq!(sparkline(&basic, &data, 6), "  ▂▄▆█");
        assert_eq!(sparkline(&ascii, &data, 5), " .:=#");
        assert_eq!(sparkline(&full, &[], 3), "   ");
    }

    #[test]
    fn chart_rows_stack() {
        let g = Glyphs::new(GlyphLevel::Basic);
        let rows = chart(&g, &[100.0, 50.0, 0.0], 3, 2);
        assert_eq!(rows, vec!["█  ".to_string(), "██ ".to_string()]);
        let b = Glyphs::new(GlyphLevel::Full);
        assert_eq!(
            chart(&b, &[100.0, 100.0], 1, 2),
            vec!["⣿".to_string(), "⣿".to_string()]
        );
    }

    #[test]
    fn spaced_labels() {
        assert_eq!(spaced("cpu"), "C P U");
    }

    #[test]
    fn core_cells_never_blank() {
        let g = Glyphs::new(GlyphLevel::Basic);
        assert_eq!(core_cells(&g, &[0.0, 100.0]), "▁█");
    }
}
