//! Dashboard rendering. Minimal and futuristic: generous space, letter-spaced
//! dim labels, bright values, one accent, hairline instruments.

use ecu_core::brand::brand;
use ecu_core::commands::COMMANDS;
use ecu_hardware::{format_bytes, format_uptime};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::{App, Density, Focus, Tab, density};
use crate::intro::truncate_middle;
use crate::widgets::{core_cells, gauge, kv, label, sparkline};

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    let d = density(app.layout, area.width, area.height);
    let t = &app.theme;
    // True-black canvas.
    f.render_widget(Block::new().style(Style::new().bg(t.bg)), area);

    let inner = Rect {
        x: area.x + 2,
        width: area.width.saturating_sub(4),
        ..area
    };
    let [header, rule1, tabs, _gap, body, rule2, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(if d == Density::Minimal { 0 } else { 1 }),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    draw_header(f, app, header);
    draw_rule(f, app, rule1);
    draw_tabs(f, app, tabs);
    match app.tab {
        Tab::Overview => draw_overview(f, app, body, d),
        Tab::System => draw_system(f, app, body, d),
        Tab::Hash => draw_hash(f, app, body),
        Tab::Tools => draw_tools(f, app, body),
        Tab::Notes => draw_notes(f, app, body, d),
        Tab::Help => draw_help(f, app, body, d),
    }
    draw_rule(f, app, rule2);
    draw_footer(f, app, footer);
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let g = &app.glyphs;
    let id = &brand().identity;
    let left = Line::from(vec![
        Span::styled(format!("{} ", g.emblem), t.emblem_fade(1.0)),
        Span::styled(format!("{}  ", id.studio_short), t.s_dim()),
        Span::styled(id.subname.clone(), t.s_bold()),
        Span::styled(format!(" {} ", g.arrow), t.s_dim()),
        Span::styled("POCKET OS", t.s_text()),
        Span::styled(format!("   v{}", ecu_core::VERSION), t.s_dim()),
    ]);
    f.render_widget(Paragraph::new(left), area);

    let mode = app.home.mode.label();
    let right = Line::from(vec![
        Span::styled(format!("{} ", g.live), t.accent_fade(app.pulse())),
        Span::styled(mode, t.s_text()),
    ])
    .right_aligned();
    f.render_widget(Paragraph::new(right), area);
}

fn draw_rule(f: &mut Frame, app: &App, area: Rect) {
    let s: String = std::iter::repeat_n(app.glyphs.rule, area.width as usize).collect();
    f.render_widget(Paragraph::new(Span::styled(s, app.theme.s_line())), area);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let mut spans = vec![];
    for (i, tab) in Tab::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("    "));
        }
        if *tab == app.tab {
            spans.push(Span::styled(
                tab.title().to_uppercase(),
                t.s_accent().add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(tab.title(), t.s_dim()));
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let hints: &[(&str, &str)] = match (app.tab, app.hash.focus) {
        (Tab::Hash, Focus::Path | Focus::Verify) => &[
            ("enter", "confirm"),
            ("tab", "next field"),
            ("esc", "done"),
            ("ctrl+u", "clear"),
        ],
        (Tab::Tools, Focus::Tool) => &[("esc", "done"), ("ctrl+u", "clear"), ("ctrl+c", "quit")],
        (Tab::Notes, _) => &[
            ("↑↓", "select"),
            ("r", "reload"),
            ("1-6", "tabs"),
            ("q", "quit"),
        ],
        (Tab::Tools, _) => &[("enter", "type text"), ("1-6", "tabs"), ("q", "quit")],
        (Tab::Hash, Focus::None) => &[
            ("enter", "file"),
            ("v", "verify"),
            ("a", "algorithm"),
            ("r", "rehash"),
            ("x", "cancel"),
            ("q", "quit"),
        ],
        _ => &[
            ("1-6", "tabs"),
            ("t", "theme"),
            ("c", "density"),
            ("?", "help"),
            ("q", "quit"),
        ],
    };
    let mut spans = vec![];
    for (k, v) in hints {
        spans.push(Span::styled(*k, t.s_text()));
        spans.push(Span::styled(format!(" {v}   "), t.s_dim()));
    }
    let right = match (&app.notice, app.snapshot.source.starts_with("fixture")) {
        (Some(n), _) => Span::styled(n.clone(), t.s_warn()),
        (None, true) => Span::styled(format!("data: {}", app.snapshot.source), t.s_warn()),
        (None, false) => Span::styled(format!("theme {}", app.theme.name), t.s_dim()),
    };
    let rw = (right.width() as u16 + 2).min(area.width / 2);
    let [l, r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(rw)]).areas(area);
    f.render_widget(Paragraph::new(Line::from(spans)), l);
    f.render_widget(Paragraph::new(Line::from(right).right_aligned()), r);
}

// ---------------------------------------------------------------- sections

fn section<'a>(app: &App, title: &str, mut lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = vec![Line::from(label(&app.theme, title))];
    out.append(&mut lines);
    out.push(Line::raw(""));
    out
}

fn host_lines<'a>(app: &App) -> Vec<Line<'a>> {
    let t = &app.theme;
    let s = &app.snapshot;
    let d = app.glyphs.dot;
    let os =
        s.os.long_version
            .clone()
            .or_else(|| s.os.name.clone())
            .unwrap_or_else(|| app.platform.os.to_string());
    let mut second = format!(
        "{} {d} kernel {}",
        s.cpu.arch_or(&app.platform.arch.to_string()),
        s.os.kernel.clone().unwrap_or_else(|| "?".into())
    );
    if let Some(u) = s.uptime_secs {
        second.push_str(&format!(" {d} up {}", format_uptime(u)));
    }
    vec![
        Line::styled(os, t.s_text()),
        Line::styled(second, t.s_dim()),
    ]
}

fn cpu_lines<'a>(app: &App, width: usize) -> Vec<Line<'a>> {
    let t = &app.theme;
    let c = &app.snapshot.cpu;
    let d = app.glyphs.dot;
    let brand_name = if c.brand.is_empty() {
        "unknown processor".to_owned()
    } else {
        c.brand.clone()
    };
    let mut info = match c.physical_cores {
        Some(p) => format!("{p} cores {d} {} threads", c.logical_cores),
        None => format!("{} threads", c.logical_cores),
    };
    if let Some(mhz) = c.frequency_mhz {
        info.push_str(&format!(" {d} {:.2} GHz", mhz as f64 / 1000.0));
    }
    let hist: Vec<f32> = app.cpu_history.iter().copied().collect();
    let spark_w = width.saturating_sub(8).clamp(8, 48);
    let usage = c
        .usage_percent
        .map(|u| format!("{u:>5.1}%"))
        .unwrap_or_else(|| "  ···".into());
    vec![
        Line::styled(truncate_middle(&brand_name, width), t.s_text()),
        Line::styled(info, t.s_dim()),
        Line::from(vec![
            Span::styled(sparkline(&app.glyphs, &hist, spark_w), t.s_accent()),
            Span::styled(format!(" {usage}"), t.s_text()),
        ]),
    ]
}

fn memory_lines<'a>(app: &App, width: usize) -> Vec<Line<'a>> {
    let t = &app.theme;
    let m = &app.snapshot.memory;
    let gw = width.saturating_sub(24).clamp(8, 40);
    let mut out = vec![{
        let mut spans = gauge(t, &app.glyphs, m.used_ratio(), gw);
        spans.push(Span::styled(
            format!("  {} / {}", format_bytes(m.used), format_bytes(m.total)),
            t.s_text(),
        ));
        Line::from(spans)
    }];
    if m.swap_total > 0 {
        let mut spans = gauge(t, &app.glyphs, m.swap_ratio(), gw);
        spans.push(Span::styled(
            format!("  swap {}", format_bytes(m.swap_used)),
            t.s_dim(),
        ));
        out.push(Line::from(spans));
    }
    out
}

fn home_lines<'a>(app: &App, width: usize) -> Vec<Line<'a>> {
    let t = &app.theme;
    let d = app.glyphs.dot;
    match &app.home.root {
        Some(root) => vec![
            Line::styled(
                truncate_middle(&root.display().to_string(), width),
                t.s_text(),
            ),
            Line::styled(
                format!(
                    "{} {d} {}",
                    app.home.mode.label().to_lowercase(),
                    if app.config.path.is_some() {
                        "settings on drive"
                    } else {
                        "settings in memory"
                    }
                ),
                t.s_dim(),
            ),
        ],
        None => vec![
            Line::styled("no portable home", t.s_text()),
            Line::styled("ephemeral — nothing is written", t.s_dim()),
        ],
    }
}

fn terminal_lines<'a>(app: &App, area: Rect) -> Vec<Line<'a>> {
    let d = app.glyphs.dot;
    vec![Line::styled(
        format!(
            "{} {d} {} {d} {}x{}",
            app.caps.color,
            app.caps.glyphs,
            area.width + 4,
            area.height + 6
        ),
        app.theme.s_dim(),
    )]
}

// ---------------------------------------------------------------- tabs

fn draw_overview(f: &mut Frame, app: &App, area: Rect, d: Density) {
    match d {
        Density::Expanded => {
            let [l, _, r] = Layout::horizontal([
                Constraint::Percentage(48),
                Constraint::Length(4),
                Constraint::Fill(1),
            ])
            .areas(area);
            let lw = l.width as usize;
            let rw = r.width as usize;
            let mut left = section(app, "host", host_lines(app));
            left.extend(section(app, "memory", memory_lines(app, lw)));
            left.extend(section(app, "terminal", terminal_lines(app, area)));
            let mut right = section(app, "processor", cpu_lines(app, rw));
            right.extend(section(app, "home", home_lines(app, rw)));
            let top = left.len().max(right.len()) as u16;
            let [l, r] = [
                Rect {
                    height: top.min(l.height),
                    ..l
                },
                Rect {
                    height: top.min(r.height),
                    ..r
                },
            ];
            f.render_widget(Paragraph::new(left), l);
            f.render_widget(Paragraph::new(right), r);
            let rest = Rect {
                y: area.y + top,
                height: area.height.saturating_sub(top),
                ..area
            };
            draw_activity(f, app, rest);
        }
        Density::Compact => {
            let w = area.width as usize;
            let mut lines = section(app, "host", host_lines(app));
            lines.extend(section(app, "processor", cpu_lines(app, w)));
            lines.extend(section(app, "memory", memory_lines(app, w)));
            lines.extend(section(app, "home", home_lines(app, w)));
            f.render_widget(Paragraph::new(lines), area);
        }
        Density::Minimal => {
            let t = &app.theme;
            let s = &app.snapshot;
            let lines = vec![
                kv(t, "os", app.platform.to_string(), 6),
                kv(t, "cpu", format!("{} threads", s.cpu.logical_cores), 6),
                kv(
                    t,
                    "ram",
                    format!(
                        "{} / {}",
                        format_bytes(s.memory.used),
                        format_bytes(s.memory.total)
                    ),
                    6,
                ),
                kv(t, "home", app.home.mode.label().to_lowercase(), 6),
            ];
            f.render_widget(Paragraph::new(lines), area);
        }
    }
}

/// Full-width CPU history chart filling the space under the overview.
fn draw_activity(f: &mut Frame, app: &App, area: Rect) {
    if area.height < 5 {
        return;
    }
    let t = &app.theme;
    let rows = (area.height - 3).min(10) as usize;
    let width = area.width as usize;
    let hist: Vec<f32> = app.cpu_history.iter().copied().collect();
    let secs = hist.len().min(if app.glyphs.braille() {
        width * 2
    } else {
        width
    });
    let mut lines = vec![Line::from(vec![
        label(t, "activity"),
        Span::styled(format!("   cpu {} last {secs}s", app.glyphs.dot), t.s_dim()),
    ])];
    for row in crate::widgets::chart(&app.glyphs, &hist, width, rows) {
        lines.push(Line::styled(row, t.s_accent()));
    }
    let axis: String = std::iter::repeat_n(app.glyphs.rule, width).collect();
    lines.push(Line::styled(axis, t.s_line()));
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_system(f: &mut Frame, app: &App, area: Rect, d: Density) {
    let t = &app.theme;
    let s = &app.snapshot;
    let w = area.width as usize;
    let mut lines = vec![];

    let mut cpu = cpu_lines(app, w);
    if !s.cpu.per_core_percent.is_empty() && d != Density::Minimal {
        cpu.push(Line::from(vec![
            Span::styled("cores ", t.s_dim()),
            Span::styled(
                core_cells(&app.glyphs, &s.cpu.per_core_percent),
                t.s_accent(),
            ),
        ]));
    }
    lines.extend(section(app, "processor", cpu));
    if !s.gpus.is_empty() {
        let gpus = s
            .gpus
            .iter()
            .map(|g| {
                let mem = g
                    .memory_total
                    .map(|m| format!("  {}", format_bytes(m)))
                    .unwrap_or_default();
                Line::from(vec![
                    Span::styled(g.name.clone(), t.s_text()),
                    Span::styled(mem, t.s_dim()),
                ])
            })
            .collect();
        lines.extend(section(app, "graphics", gpus));
    }
    lines.extend(section(app, "memory", memory_lines(app, w)));
    if let Some(b) = &s.battery {
        let mut spans = gauge(t, &app.glyphs, f64::from(b.percent) / 100.0, 28);
        let state = format!("{:?}", b.state).to_lowercase();
        let eta = b
            .time_remaining_secs
            .map(|secs| format!(" {} {} left", app.glyphs.dot, format_uptime(secs)))
            .unwrap_or_default();
        spans.push(Span::styled(format!("  {:.0}%", b.percent), t.s_text()));
        spans.push(Span::styled(format!("  {state}{eta}"), t.s_dim()));
        lines.extend(section(app, "battery", vec![Line::from(spans)]));
    }

    let mut disks = vec![];
    let gw = 16usize;
    for disk in &s.disks {
        let mut spans = vec![Span::styled(
            format!("{:<10}", truncate_middle(&disk.mount_point, 9)),
            t.s_text(),
        )];
        spans.extend(gauge(t, &app.glyphs, disk.used_ratio(), gw));
        spans.push(Span::styled(
            format!(
                "  {} free of {}",
                format_bytes(disk.available),
                format_bytes(disk.total)
            ),
            t.s_text(),
        ));
        if d == Density::Expanded {
            spans.push(Span::styled(
                format!(
                    "   {}{}",
                    disk.file_system,
                    if disk.removable { " · removable" } else { "" }
                ),
                t.s_dim(),
            ));
        }
        disks.push(Line::from(spans));
    }
    if disks.is_empty() {
        disks.push(Line::styled("no volumes reported", t.s_dim()));
    }
    lines.extend(section(app, "storage", disks));

    let temps = if s.temperatures.is_empty() {
        vec![Line::styled(
            "not exposed by this OS to standard users",
            t.s_dim(),
        )]
    } else {
        s.temperatures
            .iter()
            .take(6)
            .map(|r| {
                kv(
                    t,
                    &truncate_middle(&r.label, 22),
                    format!("{:.1} °C", r.celsius),
                    24,
                )
            })
            .collect()
    };
    lines.extend(section(app, "sensors", temps));

    if d == Density::Expanded && !s.usb.is_empty() {
        let shown = s.usb.len().min(8);
        let mut usb: Vec<Line> = s.usb[..shown]
            .iter()
            .map(|u| {
                Line::from(vec![
                    Span::styled(format!("{}  ", u.id()), t.s_dim()),
                    Span::styled(
                        truncate_middle(&u.display_name(), w.saturating_sub(12)),
                        t.s_text(),
                    ),
                ])
            })
            .collect();
        if s.usb.len() > shown {
            usb.push(Line::styled(
                format!("+{} more · ecu hardware usb", s.usb.len() - shown),
                t.s_dim(),
            ));
        }
        lines.extend(section(app, "usb devices", usb));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn field<'a>(app: &App, value: &str, focused: bool, placeholder: &str, width: usize) -> Line<'a> {
    let t = &app.theme;
    let caret = if focused { "▏" } else { "" };
    let prompt = Span::styled(
        format!("{} ", app.glyphs.arrow),
        if focused { t.s_accent() } else { t.s_dim() },
    );
    if value.is_empty() && !focused {
        return Line::from(vec![
            prompt,
            Span::styled(placeholder.to_owned(), t.s_dim()),
        ]);
    }
    let shown = truncate_middle(value, width.saturating_sub(4));
    Line::from(vec![
        prompt,
        Span::styled(shown, t.s_text()),
        Span::styled(caret, t.s_accent()),
    ])
}

fn draw_hash(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let h = &app.hash;
    let w = area.width as usize;
    let mut lines = vec![];

    lines.extend(section(
        app,
        "file",
        vec![field(
            app,
            &h.path,
            h.focus == Focus::Path,
            "press enter, then type or paste a path",
            w,
        )],
    ));

    let mut algos = vec![];
    for a in ecu_core::hash::Algorithm::ALL {
        if a == h.algo {
            algos.push(Span::styled(
                a.label(),
                t.s_accent().add_modifier(Modifier::BOLD),
            ));
        } else {
            algos.push(Span::styled(a.label(), t.s_dim()));
        }
        algos.push(Span::raw("   "));
    }
    lines.extend(section(app, "algorithm", vec![Line::from(algos)]));

    let mut digest_lines = vec![];
    if h.job.is_some() {
        let (done, total) = h.progress;
        let ratio = if total == 0 {
            0.0
        } else {
            done as f64 / total as f64
        };
        let mut spans = gauge(t, &app.glyphs, ratio, w.saturating_sub(30).clamp(10, 50));
        spans.push(Span::styled(
            format!(
                "  {:>5.1}%  {} / {}",
                ratio * 100.0,
                format_bytes(done),
                format_bytes(total)
            ),
            t.s_text(),
        ));
        digest_lines.push(Line::from(spans));
    } else {
        match &h.result {
            None => digest_lines.push(Line::styled("—", t.s_dim())),
            Some(Err(e)) => digest_lines.push(Line::styled(e.clone(), t.s_error())),
            Some(Ok(d)) => {
                for chunk in d.digest.as_bytes().chunks(w.clamp(16, 64)) {
                    digest_lines.push(Line::styled(
                        String::from_utf8_lossy(chunk).into_owned(),
                        t.s_accent(),
                    ));
                }
                digest_lines.push(Line::styled(
                    format!(
                        "{} {} {}",
                        d.algorithm.label(),
                        app.glyphs.dot,
                        format_bytes(d.bytes)
                    ),
                    t.s_dim(),
                ));
            }
        }
    }
    lines.extend(section(app, "digest", digest_lines));

    let mut verify = vec![field(
        app,
        &h.expected,
        h.focus == Focus::Verify,
        "press v to paste an expected digest",
        w,
    )];
    match h.verdict() {
        Some(true) => verify.push(Line::styled(
            format!("{} MATCH", app.glyphs.ok.to_uppercase()),
            t.s_accent().add_modifier(Modifier::BOLD),
        )),
        Some(false) => verify.push(Line::styled(
            "MISMATCH — the file differs from the expected digest",
            t.s_error().add_modifier(Modifier::BOLD),
        )),
        None if !h.expected.is_empty() && ecu_core::hash::normalize_hex(&h.expected).is_none() => {
            verify.push(Line::styled(
                "expected digest is not hexadecimal",
                t.s_warn(),
            ))
        }
        None => {}
    }
    lines.extend(section(app, "verify", verify));
    lines.push(Line::styled(
        "read-only: files are never modified",
        t.s_dim(),
    ));
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

/// Live conversions of whatever text the user types.
fn draw_tools(f: &mut Frame, app: &App, area: Rect) {
    use ecu_dev::codec::Codec;

    let t = &app.theme;
    let w = area.width as usize;
    let input = &app.tools_input;
    let mut lines = section(
        app,
        "input",
        vec![field(
            app,
            input,
            app.hash.focus == Focus::Tool,
            "press enter, then type or paste text",
            w,
        )],
    );

    if input.is_empty() {
        lines.push(Line::styled(
            "Encodings, a SHA-256 checksum and a JSON check appear here as you type.",
            t.s_dim(),
        ));
        lines.push(Line::styled(
            "More tools in the ECU shell: ecu dev json | xml | regex | encode | decode, ecu files",
            t.s_dim(),
        ));
        f.render_widget(Paragraph::new(lines), area);
        return;
    }

    let bytes = input.as_bytes();
    let value_w = w.saturating_sub(10);
    let row = |label: &str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<9} "), t.s_dim()),
            Span::styled(truncate_middle(&value, value_w), t.s_text()),
        ])
    };
    let mut out = vec![row(
        "length",
        format!(
            "{} characters {} {} bytes",
            input.chars().count(),
            app.glyphs.dot,
            bytes.len()
        ),
    )];
    for codec in Codec::ALL {
        out.push(row(codec.name(), codec.encode(bytes)));
    }
    out.push(row(
        "sha-256",
        ecu_core::hash::hash_bytes(ecu_core::hash::Algorithm::Sha256, bytes),
    ));
    lines.extend(section(app, "conversions", out));

    // Decoding hints: show what the input means if it is already encoded.
    let mut decoded = vec![];
    for codec in Codec::ALL {
        if let Ok(d) = codec.decode(input)
            && let Ok(text) = String::from_utf8(d)
            && text != *input
            && !text.trim().is_empty()
        {
            decoded.push(row(codec.name(), text));
        }
    }
    if !decoded.is_empty() {
        lines.extend(section(app, "decoded", decoded));
    }

    let trimmed = input.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let verdict = match ecu_dev::json::validate(input) {
            Ok(v) => Line::styled(
                format!(
                    "{} valid JSON {d} {} {d} depth {} {d} {} values",
                    app.glyphs.ok,
                    v.root,
                    v.depth,
                    v.values,
                    d = app.glyphs.dot
                ),
                t.s_accent(),
            ),
            Err(e) => Line::styled(e.to_string(), t.s_warn()),
        };
        lines.extend(section(app, "json", vec![verdict]));
    }
    f.render_widget(Paragraph::new(lines), area);
}

/// Read-only notes viewer: list + preview. Editing happens in the ECU shell
/// (`ecu notes new | edit | append`), so the dashboard never writes.
fn draw_notes(f: &mut Frame, app: &App, area: Rect, d: Density) {
    let t = &app.theme;
    let v = &app.notes;
    if let Some(msg) = &v.message {
        f.render_widget(
            Paragraph::new(section(
                app,
                "notes",
                vec![Line::styled(msg.clone(), t.s_warn())],
            )),
            area,
        );
        return;
    }
    if v.items.is_empty() {
        let lines = section(
            app,
            "notes",
            vec![
                Line::styled(
                    if v.loaded {
                        "no notes yet"
                    } else {
                        "press r to load notes"
                    },
                    t.s_text(),
                ),
                Line::styled(
                    "create one in the ECU shell:  ecu notes new \"My first note\"",
                    t.s_dim(),
                ),
            ],
        );
        f.render_widget(Paragraph::new(lines), area);
        return;
    }
    let list_lines = |width: usize| -> Vec<Line<'static>> {
        v.items
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let selected = i == v.selected;
                let marker = if selected {
                    format!("{} ", app.glyphs.arrow)
                } else {
                    "  ".into()
                };
                let style = if selected {
                    t.s_accent().add_modifier(Modifier::BOLD)
                } else {
                    t.s_text()
                };
                Line::from(vec![
                    Span::styled(marker, t.s_accent()),
                    Span::styled(truncate_middle(&n.title, width.saturating_sub(3)), style),
                ])
            })
            .collect()
    };
    let id = v
        .items
        .get(v.selected)
        .map(|n| n.id.clone())
        .unwrap_or_default();
    let preview_title = format!("{id}  ·  edit: ecu notes edit {id}");
    if d == Density::Expanded {
        let [l, _, r] = Layout::horizontal([
            Constraint::Percentage(32),
            Constraint::Length(3),
            Constraint::Fill(1),
        ])
        .areas(area);
        let mut left = section(
            app,
            &format!("notes ({})", v.items.len()),
            list_lines(l.width as usize),
        );
        left.truncate(l.height as usize);
        f.render_widget(Paragraph::new(left), l);
        let [head, body] = Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(r);
        f.render_widget(Paragraph::new(Line::styled(preview_title, t.s_dim())), head);
        f.render_widget(
            Paragraph::new(v.body.clone())
                .style(t.s_text())
                .wrap(Wrap { trim: false }),
            body,
        );
    } else {
        let rows = (v.items.len() as u16 + 2).min(area.height / 2);
        let [top, bottom] =
            Layout::vertical([Constraint::Length(rows), Constraint::Fill(1)]).areas(area);
        f.render_widget(
            Paragraph::new(section(app, "notes", list_lines(top.width as usize))),
            top,
        );
        let mut lines = vec![Line::styled(preview_title, t.s_dim())];
        lines.extend(
            v.body
                .lines()
                .map(|l| Line::styled(l.to_owned(), t.s_text())),
        );
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), bottom);
    }
}

fn draw_help(f: &mut Frame, app: &App, area: Rect, d: Density) {
    let t = &app.theme;
    let keys = vec![
        kv(
            t,
            "1 … 6",
            "overview · system · hash · tools · notes · help",
            12,
        ),
        kv(t, "tab / ← →", "next / previous tab", 12),
        kv(t, "t", "cycle theme (phosphor · mono · neutral)", 12),
        kv(t, "c", "toggle compact / expanded", 12),
        kv(t, "q  esc", "quit  (ctrl+c always quits)", 12),
    ];
    let mut cmds = vec![];
    for c in COMMANDS {
        let style = if c.available { t.s_accent() } else { t.s_dim() };
        let mut spans = vec![
            Span::styled(format!("ecu {:<11}", c.name), style),
            Span::styled(c.summary, t.s_text()),
        ];
        if !c.available {
            spans.push(Span::styled(format!("  phase {}", c.phase), t.s_dim()));
        }
        cmds.push(Line::from(spans));
    }
    let about = vec![
        Line::styled(
            format!(
                "{} {} {}",
                brand().identity.product,
                app.glyphs.dot,
                brand().identity.studio
            ),
            t.s_text(),
        ),
        Line::styled(
            "offline-first · read-only diagnostics · no admin rights",
            t.s_dim(),
        ),
    ];
    if d == Density::Expanded {
        let [l, _, r] = Layout::horizontal([
            Constraint::Percentage(40),
            Constraint::Length(4),
            Constraint::Fill(1),
        ])
        .areas(area);
        let mut left = section(app, "keys", keys);
        left.extend(section(app, "about", about));
        f.render_widget(Paragraph::new(left), l);
        f.render_widget(Paragraph::new(section(app, "commands", cmds)), r);
    } else {
        let mut lines = section(app, "keys", keys);
        lines.extend(section(app, "commands", cmds));
        f.render_widget(Paragraph::new(lines), area);
    }
}

/// Helper trait: prefer the OS-reported architecture, else the binary's.
trait ArchOr {
    fn arch_or(&self, fallback: &str) -> String;
}

impl ArchOr for ecu_hardware::CpuInfo {
    fn arch_or(&self, fallback: &str) -> String {
        if self.arch.is_empty() {
            fallback.to_owned()
        } else {
            self.arch.clone()
        }
    }
}
