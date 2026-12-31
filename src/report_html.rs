//! Self-contained HTML report card (`broom report --html`).
//!
//! One printable file in the website/TUI look: doctor score, findings, read-only clean
//! analysis, planned care and history. No external assets, no scripts, no network. Every
//! dynamic text is escaped and paths are redacted with the same helper as the text report.

use crate::report::SupportReport;
use crate::tui::theme::{self, Theme};
use crate::util;
use ratatui::style::Color;

fn find_theme(key: &str) -> Result<&'static Theme, String> {
    match theme::theme_index(key) {
        Some(i) => Ok(&theme::THEMES[i]),
        None => Err(format!("unknown theme '{key}' (known: {})", theme::theme_keys().join(", "))),
    }
}

fn color_hex(c: Color) -> String {
    match c {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        Color::Black => "#101014".into(),
        Color::Red => "#e05561".into(),
        Color::Green => "#8cc265".into(),
        Color::Yellow => "#d5b26b".into(),
        Color::Blue => "#4aa5f0".into(),
        Color::Magenta => "#c162de".into(),
        Color::Cyan => "#42b3c2".into(),
        Color::Gray => "#b4b8c0".into(),
        Color::DarkGray => "#6b7080".into(),
        Color::LightRed => "#ff6e6e".into(),
        Color::LightGreen => "#98c379".into(),
        Color::LightYellow => "#e5c07b".into(),
        Color::LightBlue => "#61afef".into(),
        Color::LightMagenta => "#de98de".into(),
        Color::LightCyan => "#56b6c2".into(),
        Color::White => "#f4f5f7".into(),
        _ => "#c8ccd4".into(),
    }
}

/// Escape every HTML-significant character.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

struct DryGuard(bool);

impl DryGuard {
    fn enable() -> Self {
        let prev = crate::util::fs::dry();
        if !prev {
            crate::util::fs::set_thread_dry(true);
        }
        DryGuard(prev)
    }
}

impl Drop for DryGuard {
    fn drop(&mut self) {
        if !self.0 {
            crate::util::fs::set_thread_dry(false);
        }
    }
}

/// Read-only quick-tier clean analysis: (name, bytes) for items that would free space.
fn clean_analysis() -> Vec<(String, u64)> {
    let home = util::home();
    let _guard = DryGuard::enable();
    let mut rows: Vec<(String, u64)> = Vec::new();
    for it in crate::clean::catalog().into_iter().filter(|i| i.tier <= 1).take(60) {
        let o = crate::clean::execute(&it);
        if o.bytes > 0 {
            let name = format!("{} · {}", it.category, it.name);
            rows.push((crate::report::redact(&name, &home, ""), o.bytes));
        }
    }
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.truncate(12);
    rows
}

fn history_rows() -> Vec<(String, u32, String)> {
    let snaps = crate::history::list();
    let start = snaps.len().saturating_sub(6);
    snaps[start..]
        .iter()
        .map(|s| {
            let sum = format!("{} critical · {} warning · {} advice", s.critical, s.warning, s.advice);
            (s.time.clone(), s.score, sum)
        })
        .collect()
}

fn planned_lines(clean_total: u64, clean_count: usize) -> Vec<String> {
    let mut v = vec![format!(
        "Quick clean analysis: could free {} from {} item(s) - read-only, nothing was deleted.",
        util::fmt_size(clean_total),
        clean_count
    )];
    let st = crate::schedule::status();
    v.push(if st.installed {
        format!("Scheduled care: installed ({})", st.detail)
    } else {
        "Scheduled care: not installed (opt-in: broom schedule install --weekly-analyze)".into()
    });
    let names: Vec<&str> = crate::profile::system_profiles().iter().map(|p| p.name).collect();
    if !names.is_empty() {
        v.push(format!("Built-in profiles: {}", names.join(", ")));
    }
    v
}

fn activity_rows() -> Vec<(String, String)> {
    let home = util::home();
    crate::timeline::build()
        .into_iter()
        .take(5)
        .map(|e| (e.at, crate::report::redact(&format!("[{}] {}", e.kind, e.title), &home, "")))
        .collect()
}

/// Build the HTML report card for this machine. Read-only; takes a doctor scan and a dry
/// quick-clean analysis. `theme` is a key from `tui::theme::THEMES`.
pub fn build_html(theme_key: &str) -> Result<String, String> {
    find_theme(theme_key)?;
    let r = crate::report::build();
    let clean = clean_analysis();
    let history = history_rows();
    let total: u64 = clean.iter().map(|(_, b)| *b).sum();
    let planned = planned_lines(total, clean.len());
    let activity = activity_rows();
    render_html(&r, theme_key, &clean, &history, &planned, &activity)
}

/// Pure renderer: same inputs always give the same HTML. No system access.
pub fn render_html(
    r: &SupportReport,
    theme_key: &str,
    clean: &[(String, u64)],
    history: &[(String, u32, String)],
    planned: &[String],
    activity: &[(String, String)],
) -> Result<String, String> {
    let t = find_theme(theme_key)?;
    let accent = color_hex(t.accent);
    let accent2 = color_hex(t.accent2);
    let dim = color_hex(t.dim);
    let border = color_hex(t.border);
    let ok = color_hex(t.ok);
    let warn = color_hex(t.warn);
    let bad = color_hex(t.bad);
    let text = color_hex(t.text);
    let bright = color_hex(t.bright);
    let ink = color_hex(t.ink);
    let surface = color_hex(t.surface);

    let score = r.health.score.min(100);
    let score_color = if score >= 80 {
        &ok
    } else if score >= 50 {
        &warn
    } else {
        &bad
    };

    let mut h = String::new();
    h.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    h.push_str("<title>Broom Report Card</title>\n<style>\n");
    h.push_str(&format!(
        ":root{{--bg:{surface};--ink:{ink};--text:{text};--bright:{bright};--dim:{dim};--border:{border};--accent:{accent};--accent2:{accent2};--ok:{ok};--warn:{warn};--bad:{bad};}}\n"
    ));
    h.push_str(
        "*{box-sizing:border-box}\n\
         html{background:var(--bg);color:var(--text)}\n\
         body{margin:0;padding:40px 22px 56px;font:14px/1.55 ui-monospace,SFMono-Regular,Menlo,Consolas,'Liberation Mono',monospace;background:var(--bg);color:var(--text)}\n\
         .wrap{max-width:860px;margin:0 auto}\n\
         a{color:var(--accent)}\n\
         header{display:flex;justify-content:space-between;align-items:baseline;gap:16px;border-bottom:1px solid var(--border);padding-bottom:12px;margin-bottom:28px}\n\
         .brand{color:var(--accent);font-weight:700;letter-spacing:1px}\n\
         .muted{color:var(--dim);font-size:12px}\n\
         .score{display:flex;align-items:flex-end;gap:18px;padding:22px 0 26px}\n\
         .score b{font-size:72px;line-height:1;color:var(--score);letter-spacing:-2px}\n\
         .score span{color:var(--dim);padding-bottom:10px}\n\
         h2{color:var(--bright);font-size:13px;letter-spacing:1px;text-transform:uppercase;border-bottom:1px solid var(--border);padding-bottom:6px;margin:30px 0 12px;font-weight:600}\n\
         table{width:100%;border-collapse:collapse}\n\
         th{color:var(--dim);text-align:left;font-weight:500;font-size:12px;padding:4px 10px 4px 0;border-bottom:1px solid var(--border)}\n\
         td{padding:6px 10px 6px 0;border-bottom:1px solid var(--border);vertical-align:top;word-break:break-word}\n\
         td.num{text-align:right;white-space:nowrap;color:var(--bright)}\n\
         .sev{white-space:nowrap;font-weight:600}\n\
         .s-CRITICAL{color:var(--bad)}\n\
         .s-WARNING{color:var(--warn)}\n\
         .s-ADVICE{color:var(--accent2)}\n\
         .s-OK{color:var(--ok)}\n\
         ul{margin:0;padding-left:18px}\n\
         li{margin:4px 0}\n\
         .kv{display:grid;grid-template-columns:minmax(110px,160px) 1fr;gap:4px 16px;margin:0}\n\
         .kv dt{color:var(--dim)}\n\
         .kv dd{margin:0;color:var(--text)}\n\
         footer{margin-top:36px;padding-top:12px;border-top:1px solid var(--border);color:var(--dim);font-size:12px;display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap}\n\
         @media print{body{padding:0}.wrap{max-width:none}h2{break-after:avoid}td,li{break-inside:avoid}}\n",
    );
    h.push_str("</style>\n</head>\n<body>\n<div class=\"wrap\">\n");

    // Header
    h.push_str("<header>\n<div><span class=\"brand\">BROOM</span> <span class=\"muted\">Report Card</span></div>\n");
    h.push_str(&format!(
        "<div class=\"muted\">v{} · {} · {}</div>\n</header>\n",
        esc(&r.environment.version),
        esc(&r.environment.os),
        esc(&r.environment.generated_at)
    ));

    // Score
    h.push_str(&format!(
        "<section class=\"score\" style=\"--score:{}\">\n<b>{}</b>\n<span>/ 100 health score<br>{} critical · {} warning · {} advice · {} ok</span>\n</section>\n",
        score_color,
        score,
        r.health.critical,
        r.health.warning,
        r.health.advice,
        r.health.ok
    ));

    // Machine
    h.push_str("<h2>Machine</h2>\n<dl class=\"kv\">\n");
    let m = &r.machine;
    for (k, v) in [
        ("Device", if m.is_laptop { "laptop".to_string() } else { "desktop".to_string() }),
        ("OS", m.os.clone()),
        ("Architecture", m.arch.clone()),
        ("CPU", format!("{} ({} threads)", m.cpu, m.cores)),
        ("RAM", util::fmt_size(m.ram_total)),
        ("GPU", if m.gpus.is_empty() { "unknown".to_string() } else { m.gpus.join(", ") }),
        ("Access", if r.environment.admin { "administrator".into() } else { "limited".into() }),
    ] {
        h.push_str(&format!("<dt>{}</dt><dd>{}</dd>\n", esc(k), esc(&v)));
    }
    h.push_str("</dl>\n");

    // Findings
    h.push_str("<h2>Doctor findings</h2>\n");
    if r.findings.is_empty() {
        h.push_str("<p class=\"muted\">No findings.</p>\n");
    } else {
        h.push_str("<table>\n<thead><tr><th>Severity</th><th>Area</th><th>Finding</th></tr></thead>\n<tbody>\n");
        for f in &r.findings {
            let sev = f.severity.to_ascii_uppercase();
            h.push_str(&format!(
                "<tr><td class=\"sev s-{}\">{}</td><td>{}</td><td>{}</td></tr>\n",
                esc(&sev),
                esc(&sev),
                esc(&f.area),
                esc(&f.title)
            ));
        }
        h.push_str("</tbody>\n</table>\n");
    }

    // Clean findings
    h.push_str("<h2>Clean findings (analysis only)</h2>\n");
    if clean.is_empty() {
        h.push_str("<p class=\"muted\">Nothing to clean in the quick tier.</p>\n");
    } else {
        let total: u64 = clean.iter().map(|(_, b)| *b).sum();
        h.push_str("<table>\n<thead><tr><th>Item</th><th style=\"text-align:right\">Could free</th></tr></thead>\n<tbody>\n");
        for (name, bytes) in clean {
            h.push_str(&format!("<tr><td>{}</td><td class=\"num\">{}</td></tr>\n", esc(name), esc(&util::fmt_size(*bytes))));
        }
        h.push_str(&format!(
            "<tr><td><b>Total</b></td><td class=\"num\"><b>{}</b></td></tr>\n</tbody>\n</table>\n",
            esc(&util::fmt_size(total))
        ));
    }

    // Planned changes
    h.push_str("<h2>Planned changes</h2>\n");
    if planned.is_empty() {
        h.push_str("<p class=\"muted\">No plans.</p>\n");
    } else {
        h.push_str("<ul>\n");
        for p in planned {
            h.push_str(&format!("<li>{}</li>\n", esc(p)));
        }
        h.push_str("</ul>\n");
    }

    // History
    h.push_str("<h2>Health history</h2>\n");
    if history.is_empty() {
        h.push_str("<p class=\"muted\">No doctor snapshots yet (run <code>broom history --record</code>).</p>\n");
    } else {
        h.push_str("<table>\n<thead><tr><th>Date</th><th style=\"text-align:right\">Score</th><th>Findings</th></tr></thead>\n<tbody>\n");
        for (time, sc, summary) in history {
            h.push_str(&format!("<tr><td>{}</td><td class=\"num\">{}</td><td>{}</td></tr>\n", esc(time), sc, esc(summary)));
        }
        h.push_str("</tbody>\n</table>\n");
    }

    // Recent activity
    if !activity.is_empty() {
        h.push_str("<h2>Recent activity</h2>\n<ul>\n");
        for (at, title) in activity {
            h.push_str(&format!("<li><span class=\"muted\">{}</span> &nbsp; {}</li>\n", esc(at), esc(title)));
        }
        h.push_str("</ul>\n");
    }

    // Footer
    h.push_str(&format!(
        "<footer><span>Broom {} · MIT · no telemetry</span><span>Generated {} · theme {}</span></footer>\n",
        esc(&r.environment.version),
        esc(&r.environment.generated_at),
        esc(t.key)
    ));
    h.push_str("</div>\n</body>\n</html>\n");
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{DiskLine, Environment, FindingLine, Health, Machine};

    fn sample() -> SupportReport {
        SupportReport {
            environment: Environment {
                version: "9.9.9".into(),
                os: "TestOS".into(),
                arch: "x64".into(),
                admin: false,
                data_dir: "<home>/.local/share/broom".into(),
                generated_at: "2026-12-31 12:00:00".into(),
            },
            health: Health { score: 88, critical: 0, warning: 1, advice: 2, ok: 5 },
            machine: Machine {
                os: "TestOS".into(),
                arch: "x64".into(),
                cpu: "Test CPU".into(),
                cores: 8,
                ram_total: 16 << 30,
                is_laptop: true,
                gpus: vec!["Test GPU".into()],
                disks: vec![DiskLine { mount: "/".into(), total: 200 << 30, free: 50 << 30 }],
            },
            findings: vec![FindingLine { severity: "WARNING".into(), area: "Storage".into(), title: "Disk low".into() }],
            log_tail: vec!["[12:00:00] === Broom 9.9.9 ===".into()],
        }
    }

    #[test]
    fn renders_self_contained_card() {
        let html = render_html(
            &sample(),
            "nord",
            &[("Caches · Browser cache".into(), 123_456_789)],
            &[("2026-12-30 10:00:00".into(), 70, "1 critical · 3 warning · 2 advice".into())],
            &["Quick clean analysis: could free 117.7 MB from 1 item(s)".into()],
            &[("2026-12-31 11:00".into(), "[tweak] Ads off".into())],
        )
        .unwrap();
        for needle in [
            "<!DOCTYPE html>",
            "<style>",
            "88",
            "Disk low",
            "Caches · Browser cache",
            "2026-12-30 10:00:00",
            "Quick clean analysis",
            "Ads off",
            "theme nord",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn escapes_dynamic_text() {
        let mut r = sample();
        r.findings[0].title = "<script>alert(1)</script>".into();
        r.machine.cpu = "CPU & \"quoted\" 'one'".into();
        let html = render_html(&r, "slate", &[], &[], &[], &[]).unwrap();
        assert!(!html.contains("<script"), "raw script tag leaked");
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("CPU &amp; &quot;quoted&quot; &#39;one&#39;"));
        assert!(!html.contains("src="));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<img"));
    }

    #[test]
    fn all_themes_render_and_unknown_theme_fails() {
        let r = sample();
        assert!(render_html(&r, "does-not-exist", &[], &[], &[], &[]).is_err());
        for key in theme::theme_keys() {
            let html = render_html(&r, key, &[], &[], &[], &[]).unwrap_or_else(|e| panic!("theme {key} failed: {e}"));
            assert!(html.contains("BROOM"));
        }
    }

    #[test]
    fn pure_renderer_is_deterministic() {
        let r = sample();
        let a = render_html(&r, "dracula", &[], &[], &[], &[]).unwrap();
        let b = render_html(&r, "dracula", &[], &[], &[], &[]).unwrap();
        assert_eq!(a, b);
    }
}
