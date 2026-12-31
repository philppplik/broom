//! Settings tab (9): preferences, themes, About views, clean rules and profiles in one place.
//!
//! Views (← →): Settings, Overview, Developer, Credits, License, Rules, Profiles.
//! Settings holds the switches and the theme picker (Space cycles the look).
//! Rules edits protected paths and min-age rules (`rules.json`).
//! Profiles previews/applies built-in profiles and exports/imports the portable profile.

use super::list::ListView;
use super::theme::{self, *};
use super::{Cmd, Confirm, Ctx, Job, Tab};
use crate::about;
use crate::profile::{self, ImportReport, SystemProfile};
use crate::rules::{self, RuleSet};
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;
use std::path::PathBuf;

const VIEWS: [&str; 7] = ["Settings", "Overview", "Developer", "Credits", "License", "Rules", "Profiles"];
const VIEW_SETTINGS: usize = 0;
const VIEW_OVERVIEW: usize = 1;
const VIEW_DEVELOPER: usize = 2;
const VIEW_CREDITS: usize = 3;
const VIEW_LICENSE: usize = 4;
const VIEW_RULES: usize = 5;
const VIEW_PROFILES: usize = 6;
/// Row index of the theme picker in the Settings view (after the switches in `settings::KEYS`).
const THEME_ROW: usize = crate::settings::KEYS.len();

const TAG_PROFILE_APPLY: u32 = 10;
const TAG_IMPORT_APPLY: u32 = 11;

enum Ev {
    Profile(Result<Vec<String>, String>),
    Import(Result<ImportReport, String>),
}

#[derive(Clone)]
enum Pending {
    Profile(String),
    Import(PathBuf),
}

enum InputKind {
    Protected,
    AgePath,
    AgeDays(String),
    ImportPath,
}

struct Input {
    prompt: String,
    text: String,
    kind: InputKind,
}

pub struct SettingsTab {
    view: usize,
    scroll: u16,
    list: ListView,
    rules: RuleSet,
    rules_list: ListView,
    profiles: Vec<SystemProfile>,
    profile_list: ListView,
    profile_lines: Vec<String>,
    profile_lines_title: String,
    pending: Option<Pending>,
    input: Option<Input>,
    job: Option<Job<Ev>>,
}

impl SettingsTab {
    pub fn new() -> Self {
        SettingsTab {
            view: VIEW_SETTINGS,
            scroll: 0,
            list: ListView::default(),
            rules: rules::load(),
            rules_list: ListView::default(),
            profiles: profile::system_profiles(),
            profile_list: ListView::default(),
            profile_lines: Vec::new(),
            profile_lines_title: String::new(),
            pending: None,
            input: None,
            job: None,
        }
    }

    fn reload(&mut self, ctx: &mut Ctx) {
        ctx.settings = crate::settings::load();
        theme::set_theme(&ctx.settings.theme);
        if self.view == VIEW_RULES {
            self.rules = rules::load();
        }
        if self.view == VIEW_PROFILES {
            self.profiles = profile::system_profiles();
        }
    }

    /// Apply and store the theme from `ctx.settings` (dry run blocks the write).
    fn save_theme(&self, ctx: &mut Ctx, toast: bool) {
        if bfs::dry() {
            ctx.toast(format!("Dry run: would set theme = {}", ctx.settings.theme));
            return;
        }
        if let Err(e) = crate::settings::save(&ctx.settings) {
            ctx.error(format!("Could not save settings: {e}"));
        } else if toast {
            let t = theme::active();
            ctx.toast(format!("Theme: {} ({}/{})", t.label, theme::active_index() + 1, theme::THEMES.len()));
        }
    }

    fn settings_rows(&self, ctx: &Ctx) -> Vec<Line<'static>> {
        let mut rows: Vec<Line<'static>> = crate::settings::KEYS
            .iter()
            .map(|(k, desc)| {
                let on = crate::settings::get(&ctx.settings, k).unwrap_or(false);
                Line::from(vec![
                    checkbox(on),
                    Span::styled(format!("{:<12}", k), Style::new().fg(BRIGHT)),
                    Span::styled(*desc, Style::new().fg(TEXT)),
                ])
            })
            .collect();
        let t = theme::active();
        rows.push(Line::from(vec![
            Span::styled(" ◉  ", Style::new().fg(ACCENT).bold()),
            Span::styled(format!("{:<12}", "theme"), Style::new().fg(BRIGHT)),
            Span::styled(format!("‹ {} ›", t.label), Style::new().fg(ACCENT).bold()),
            Span::styled(
                format!("  ({}/{})  {}  ·  Space cycles the look", theme::active_index() + 1, theme::THEMES.len(), t.key),
                Style::new().fg(DIM),
            ),
        ]));
        let report_label = theme::THEMES
            .iter()
            .find(|x| x.key == ctx.settings.report_theme)
            .map(|x| x.label)
            .unwrap_or(ctx.settings.report_theme.as_str());
        rows.push(Line::from(vec![
            Span::styled(" ◉  ", Style::new().fg(ACCENT2).bold()),
            Span::styled(format!("{:<12}", "report theme"), Style::new().fg(BRIGHT)),
            Span::styled(format!("‹ {report_label} ›"), Style::new().fg(TEXT)),
            Span::styled("  HTML report card · broom settings report-theme <key>", Style::new().fg(DIM)),
        ]));
        rows
    }

    // ------------------------------------------------------------ Rules view

    fn rule_rows(&self) -> Vec<Line<'static>> {
        let mut rows: Vec<Line<'static>> = Vec::new();
        for p in &self.rules.protected {
            rows.push(Line::from(vec![
                Span::styled(" protected  ", Style::new().fg(OK).add_modifier(ratatui::style::Modifier::BOLD)),
                Span::styled(p.clone(), Style::new().fg(TEXT)),
            ]));
        }
        for a in &self.rules.min_age {
            rows.push(Line::from(vec![
                Span::styled(" min-age    ", Style::new().fg(ACCENT2).add_modifier(ratatui::style::Modifier::BOLD)),
                Span::styled(format!("{}  (cleaned only when files are older than {} day(s))", a.path, a.days), Style::new().fg(TEXT)),
            ]));
        }
        if rows.is_empty() {
            rows.push(
                Line::from(
                    "No rules set yet. Press a to protect a path from cleaning, or g to clean a path only when files are older than N days.",
                )
                .fg(DIM),
            );
        }
        rows
    }

    fn save_rules(&mut self, ctx: &mut Ctx, ok_msg: impl Into<String>) {
        match rules::save(&self.rules) {
            Ok(()) => {
                if bfs::dry() {
                    ctx.toast(format!("Dry run: {}", rules::summary(&self.rules)));
                } else {
                    ctx.toast(ok_msg);
                }
            }
            Err(e) => ctx.error(format!("Could not save rules: {e}")),
        }
    }

    fn remove_selected_rule(&mut self, ctx: &mut Ctx) {
        let sel = self.rules_list.sel;
        let pcount = self.rules.protected.len();
        let total = pcount + self.rules.min_age.len();
        if total == 0 || sel >= total {
            ctx.toast("No rule selected");
            return;
        }
        if sel < pcount {
            let path = self.rules.protected[sel].clone();
            if rules::remove_protected(&mut self.rules, &path).is_some() {
                self.save_rules(ctx, format!("Removed protected path: {path}"));
            } else {
                ctx.error("Rule not found");
            }
        } else {
            let path = self.rules.min_age[sel - pcount].path.clone();
            if rules::remove_age(&mut self.rules, &path).is_some() {
                self.save_rules(ctx, format!("Removed min-age rule: {path}"));
            } else {
                ctx.error("Rule not found");
            }
        }
    }

    // ------------------------------------------------------------ Profiles view

    fn import_lines(rep: &ImportReport) -> Vec<String> {
        let mut lines =
            vec![if rep.dry_run { "Preview only - nothing was changed yet.".to_string() } else { "Profile imported.".to_string() }];
        if rep.settings_changed.is_empty() {
            lines.push("Settings: no changes".into());
        } else {
            lines.push("Settings changed:".into());
            for c in &rep.settings_changed {
                lines.push(format!("  · {c}"));
            }
        }
        lines.push(format!("Rules added: {}", rep.rules_added));
        if rep.tweaks_known.is_empty() {
            lines.push("Tweaks known on this PC: none".into());
        } else {
            lines.push(format!("Tweaks known/applicable here ({}): {}", rep.tweaks_known.len(), rep.tweaks_known.join(", ")));
        }
        if !rep.tweaks_unknown.is_empty() {
            lines.push(format!("Tweaks unknown here ({}): {}", rep.tweaks_unknown.len(), rep.tweaks_unknown.join(", ")));
        }
        lines
    }

    fn preview_selected_profile(&mut self) {
        let Some(p) = self.profiles.get(self.profile_list.sel) else { return };
        let title = format!("Preview · {} ({})", p.name, p.key);
        self.profile_lines = profile::preview_system(p);
        self.profile_lines_title = title;
        self.pending = Some(Pending::Profile(p.key.to_string()));
    }

    fn export_profile(&mut self, ctx: &mut Ctx) {
        let p = profile::export();
        let path = util::sub_dir("Profiles").join(format!("broom-profile-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        match profile::save(&p, &path) {
            Ok(()) => {
                let first = if bfs::dry() {
                    format!("Dry run: would export portable profile to {}", path.display())
                } else {
                    format!("Exported portable profile to {}", path.display())
                };
                self.profile_lines = vec![
                    first,
                    format!(
                        "Settings: theme={} · report theme={} · palette={}",
                        p.settings.theme, p.settings.report_theme, p.settings.palette
                    ),
                    format!("Rules: {}", rules::summary(&p.rules)),
                    format!("Tweaks currently applied: {}", if p.tweaks.is_empty() { "none".to_string() } else { p.tweaks.join(", ") }),
                    "No machine data, no secrets - copy the file to another PC and import it there.".into(),
                ];
                self.profile_lines_title = "Export".into();
                self.pending = None;
                ctx.toast("Portable profile exported");
            }
            Err(e) => ctx.error(e),
        }
    }

    fn commit_input(&mut self, inp: Input, ctx: &mut Ctx) {
        let text = inp.text.trim().to_string();
        match inp.kind {
            InputKind::Protected => match rules::add_protected(&mut self.rules, &text) {
                Ok(p) => {
                    self.input = None;
                    self.save_rules(ctx, format!("Protected: {p}"));
                }
                Err(e) => {
                    self.input = None;
                    ctx.error(e);
                }
            },
            InputKind::AgePath => {
                if text.is_empty() {
                    self.input = None;
                    ctx.error("Path must not be empty");
                    return;
                }
                self.input = Some(Input {
                    prompt: format!("Days (1-3650): clean '{text}' only when files are older than N days"),
                    text: String::new(),
                    kind: InputKind::AgeDays(text),
                });
            }
            InputKind::AgeDays(path) => {
                self.input = None;
                match text.parse::<u32>() {
                    Ok(days) if (1..=3650).contains(&days) => match rules::add_age(&mut self.rules, &path, days) {
                        Ok(p) => self.save_rules(ctx, format!("Min-age rule: {p} (older than {days} day(s))")),
                        Err(e) => ctx.error(e),
                    },
                    _ => ctx.error("Days must be a whole number between 1 and 3650"),
                }
            }
            InputKind::ImportPath => {
                self.input = None;
                if text.is_empty() {
                    ctx.error("Path must not be empty");
                    return;
                }
                let path = if let Some(rest) = text.strip_prefix('~') {
                    util::home().join(rest.trim_start_matches(['/', '\\']))
                } else {
                    PathBuf::from(&text)
                };
                if !path.is_file() {
                    ctx.error(format!("File not found: {}", path.display()));
                    return;
                }
                match profile::import_file(&path, false, bfs::dry()) {
                    Ok(rep) => {
                        self.profile_lines = Self::import_lines(&rep);
                        self.profile_lines_title = format!("Import preview · {}", path.display());
                        self.pending = Some(Pending::Import(path));
                        ctx.toast("Import preview loaded - press y to apply");
                    }
                    Err(e) => ctx.error(e),
                }
            }
        }
    }

    fn draw_input(&self, f: &mut Frame, area: Rect) {
        let Some(inp) = &self.input else { return };
        let w = 78.min(area.width.saturating_sub(4)).max(34);
        let r = centered(area, w, 6);
        f.render_widget(Clear, r);
        let lines = vec![
            Line::from(inp.prompt.clone()).fg(TEXT),
            Line::default(),
            Line::from(vec![Span::styled(inp.text.clone(), Style::new().fg(BRIGHT)), Span::styled("▌", Style::new().fg(ACCENT))]),
            Line::from(" Enter save · Esc cancel").fg(DIM),
        ];
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(focused_block("Input")), r);
    }
}

fn heading(text: &str) -> Line<'static> {
    Line::from(text.to_string()).fg(ACCENT).bold()
}

fn kv(key: &str, value: &str, color: Color) -> Line<'static> {
    Line::from(vec![Span::styled(format!("  {key:<12}"), Style::new().fg(DIM)), Span::styled(value.to_string(), Style::new().fg(color))])
}

/// Header card of the About views: logo on the left, at-a-glance facts on the right.
fn draw_header(f: &mut Frame, area: Rect) {
    let title = format!("Broom {} · {} · {} {}", util::VERSION, about::LICENSE, util::sys::os_pretty(), util::native_arch());
    let block = focused_block(&title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [left, right] = Layout::horizontal([Constraint::Length(54), Constraint::Min(0)]).areas(inner);
    let mut l: Vec<Line<'static>> = logo_lines();
    l.push(Line::from("Clean · Free up · Applications · Tweak · Diagnose · Tools".to_string()).fg(ACCENT2).bold());
    f.render_widget(Paragraph::new(l), left);
    let w = right.width.saturating_sub(1) as usize;
    if w < 30 {
        return;
    }
    let val_w = w.saturating_sub(13);
    let row = |k: &str, v: &str, c: Color| kv(k, &clip(v, val_w), c);
    let crates = format!("{} third-party projects · {} Rust crates", about::CREDITS.len(), about::CRATES.len());
    let rows = vec![
        row("Version", &format!("{} · {}", util::VERSION, about::LICENSE), ACCENT2),
        row("Platform", &format!("{} · {}", util::sys::os_pretty(), util::native_arch()), TEXT),
        row("Repository", about::REPO, ACCENT2),
        row("Data folder", &util::data_dir().display().to_string(), TEXT),
        row("Credits", &crates, TEXT),
        row("Privacy", "No telemetry, no background network", OK),
    ];
    f.render_widget(Paragraph::new(rows), right);
}

fn overview_lines() -> Vec<Line<'static>> {
    let mut l = vec![
        heading("About Broom"),
        Line::from(about::DESCRIPTION.to_string()).fg(TEXT),
        Line::from("No telemetry, no account, every change backed up.".to_string()).fg(DIM),
        Line::default(),
        heading("What Broom does"),
    ];
    for (name, desc, _) in super::home::ACTIONS {
        l.push(Line::from(vec![
            Span::styled(format!("  {name:<11}"), Style::new().fg(BRIGHT).bold()),
            Span::styled(desc, Style::new().fg(TEXT)),
        ]));
    }
    l.push(Line::default());
    l.push(heading("This session"));
    l.push(kv("Session log", &util::log_path().display().to_string(), TEXT));
    l.push(kv("Data folder", &format!("{}   (o opens it)", util::data_dir().display()), TEXT));
    l
}

fn developer_lines() -> Vec<Line<'static>> {
    let mut l = vec![
        Line::from(vec![
            Span::styled(about::AUTHOR.to_string(), Style::new().fg(ACCENT2).bold()),
            Span::styled(format!("  ·  {}", about::HANDLE), Style::new().fg(TEXT)),
        ]),
        Line::from(about::GITHUB.to_string()).fg(DIM),
        Line::default(),
        heading("Education & work"),
    ];
    for s in about::EDUCATION {
        l.push(Line::from(format!("  · {s}")).fg(TEXT));
    }
    l.push(Line::default());
    l.push(heading("How I work"));
    for s in about::APPROACH {
        l.push(Line::from(format!("  · {s}")).fg(TEXT));
    }
    l
}

fn credits_lines() -> Vec<Line<'static>> {
    let mut l = vec![heading("Third-party notices")];
    for role in about::ROLES {
        l.push(Line::default());
        l.push(Line::from(about::role_title(role).to_string()).fg(ACCENT2).bold());
        for c in about::CREDITS.iter().filter(|c| c.role == role) {
            l.push(Line::from(vec![
                Span::styled(format!("  {}  ", c.name), Style::new().fg(ACCENT2).bold()),
                Span::styled(format!("by {} · {}", c.author, c.license), Style::new().fg(DIM)),
            ]));
            l.push(Line::from(format!("      {}", c.url)).fg(TEXT));
            l.push(Line::from(format!("      {}", c.what)).fg(DIM));
        }
    }
    l.push(Line::default());
    l.push(heading("Direct Rust crates"));
    for (name, license) in about::CRATES {
        l.push(Line::from(vec![
            Span::styled(format!("  {name:<14}"), Style::new().fg(ACCENT2).bold()),
            Span::styled(license.to_string(), Style::new().fg(DIM)),
        ]));
    }
    l
}

fn license_lines() -> Vec<Line<'static>> {
    let mut l = vec![heading(&format!("License ({})", about::LICENSE))];
    for line in about::MIT_TEXT.lines() {
        l.push(Line::from(line.to_string()).fg(if line.starts_with("Copyright") { ACCENT2 } else { TEXT }));
    }
    l
}

impl Tab for SettingsTab {
    fn title(&self) -> &'static str {
        "Settings"
    }

    fn description(&self) -> &'static str {
        "Settings, themes, About Broom, clean rules and profiles. ← → switches view; ↑↓ moves; Space toggles or cycles the theme."
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        let mut done: Option<Ev> = None;
        if let Some(j) = self.job.as_mut() {
            done = j.poll().pop();
            if j.is_finished() {
                self.job = None;
            }
        }
        if let Some(ev) = done {
            match ev {
                Ev::Profile(res) => match res {
                    Ok(lines) => {
                        self.profile_lines = lines;
                        self.profile_lines_title = "Profile applied".into();
                        ctx.settings = crate::settings::load();
                        theme::set_theme(&ctx.settings.theme);
                        ctx.toast("Profile applied - tweaks can be undone in Backups");
                    }
                    Err(e) => {
                        self.profile_lines = vec![format!("Failed: {e}")];
                        self.profile_lines_title = "Profile failed".into();
                        ctx.error(e);
                    }
                },
                Ev::Import(res) => match res {
                    Ok(rep) => {
                        self.profile_lines = Self::import_lines(&rep);
                        self.profile_lines_title = "Profile imported".into();
                        ctx.settings = crate::settings::load();
                        theme::set_theme(&ctx.settings.theme);
                        ctx.toast("Portable profile imported");
                    }
                    Err(e) => {
                        self.profile_lines = vec![format!("Failed: {e}")];
                        self.profile_lines_title = "Import failed".into();
                        ctx.error(e);
                    }
                },
            }
        }
    }

    fn busy(&self, tick: usize) -> Option<String> {
        self.job.as_ref().map(|j| j.status(tick))
    }

    fn typing(&self) -> bool {
        self.input.is_some()
    }

    fn command(&mut self, cmd: &str, _ctx: &mut Ctx) -> Cmd {
        let c = cmd.trim().to_ascii_lowercase();
        let name = c.strip_prefix("view ").unwrap_or(&c).trim().to_string();
        let target = match name.as_str() {
            "settings" => Some(VIEW_SETTINGS),
            "overview" => Some(VIEW_OVERVIEW),
            "developer" => Some(VIEW_DEVELOPER),
            "credits" => Some(VIEW_CREDITS),
            "license" => Some(VIEW_LICENSE),
            "rules" => Some(VIEW_RULES),
            "profiles" => Some(VIEW_PROFILES),
            other => other.parse::<usize>().ok().filter(|n| *n < VIEWS.len()),
        };
        if let Some(n) = target {
            self.view = n;
            self.scroll = 0;
            self.input = None;
            if n == VIEW_RULES {
                self.rules = rules::load();
            }
            if n == VIEW_PROFILES {
                self.profiles = profile::system_profiles();
            }
        }
        Cmd::None
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&VIEWS, self.view)), tabs);
        if self.view == VIEW_SETTINGS {
            let rows = self.settings_rows(ctx);
            let path = util::ellipsize(&crate::settings::path().display().to_string(), 52);
            let t = format!("Settings · saved to {path} · Space toggles, theme cycles");
            self.list.render(f, body, focused_block(&t), rows);
            self.draw_input(f, area);
            return;
        }
        if self.view == VIEW_RULES {
            let rows = self.rule_rows();
            let t = format!(
                "Rules · {} · a protect path · g min-age rule · x remove · r reload · {}",
                rules::summary(&self.rules),
                rules::path().display()
            );
            self.rules_list.render(f, body, focused_block(&clip(&t, 140)), rows);
            self.draw_input(f, area);
            return;
        }
        if self.view == VIEW_PROFILES {
            let list_h = (self.profiles.len() as u16 + 2).clamp(3, 10).min(body.height.saturating_sub(3));
            let [top, bottom] = Layout::vertical([Constraint::Length(list_h), Constraint::Min(3)]).areas(body);
            let rows: Vec<Line<'static>> = self
                .profiles
                .iter()
                .map(|p| {
                    Line::from(vec![
                        Span::styled(format!(" {:<8}", p.key), Style::new().fg(ACCENT2).bold()),
                        Span::styled(format!("{:<9}", p.name), Style::new().fg(BRIGHT).bold()),
                        Span::styled(p.description.to_string(), Style::new().fg(DIM)),
                    ])
                })
                .collect();
            let t = "System profiles · Enter preview · y apply · e export · i import · r reload";
            self.profile_list.render(f, top, focused_block(t), rows);
            let lines: Vec<Line<'static>> = if self.profile_lines.is_empty() {
                vec![Line::from(
                    "Select a profile and press Enter to preview theme, clean preset and tweaks. Press e to export a portable profile, i to import one (preview first).",
                )
                .fg(DIM)]
            } else {
                self.profile_lines.iter().map(|l| Line::from(l.clone()).fg(TEXT)).collect()
            };
            let title = if self.profile_lines_title.is_empty() { "Preview".to_string() } else { self.profile_lines_title.clone() };
            f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(block(&clip(&title, 80))), bottom);
            self.draw_input(f, area);
            return;
        }
        let lines = match self.view {
            VIEW_OVERVIEW => overview_lines(),
            VIEW_DEVELOPER => developer_lines(),
            VIEW_CREDITS => credits_lines(),
            _ => license_lines(),
        };
        let content = if body.height >= 15 && body.width >= 96 {
            let [header, content] = Layout::vertical([Constraint::Length(8), Constraint::Min(4)]).areas(body);
            draw_header(f, header);
            content
        } else {
            body
        };
        let inner_w = content.width.saturating_sub(4).max(1) as usize;
        let total: usize = lines.iter().map(|line| line.width().div_ceil(inner_w).max(1)).sum();
        let max_scroll = total.saturating_sub(content.height as usize) as u16;
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
        let title = if max_scroll > 0 {
            format!("{} · {} · ↑↓ scroll {}/{max_scroll}", VIEWS[self.view], about::NAME, self.scroll)
        } else {
            format!("{} · {}", VIEWS[self.view], about::NAME)
        };
        let para = Paragraph::new(lines).style(Style::new().fg(TEXT)).wrap(Wrap { trim: false }).scroll((self.scroll, 0));
        f.render_widget(para.block(focused_block(&title)), content);
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        self.view = (self.view as i32 + d).rem_euclid(VIEWS.len() as i32) as usize;
        self.scroll = 0;
        self.input = None;
        if self.view == VIEW_RULES {
            self.rules = rules::load();
        }
        if self.view == VIEW_PROFILES {
            self.profiles = profile::system_profiles();
        }
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        if self.input.take().is_some() {
            return true;
        }
        if let Some(j) = self.job.as_mut() {
            j.cancel();
            self.job = None;
            return true;
        }
        if self.scroll != 0 {
            self.scroll = 0;
            true
        } else if self.view != VIEW_SETTINGS {
            self.view = VIEW_SETTINGS;
            true
        } else {
            false
        }
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        // Inline text input first (typing() disables global keys in the app).
        if let Some(inp) = self.input.take() {
            match k.code {
                KeyCode::Esc => return Cmd::None,
                KeyCode::Enter => {
                    self.commit_input(inp, ctx);
                    return Cmd::None;
                }
                KeyCode::Backspace => {
                    let mut inp = inp;
                    inp.text.pop();
                    self.input = Some(inp);
                }
                KeyCode::Char(c) => {
                    let mut inp = inp;
                    inp.text.push(c);
                    self.input = Some(inp);
                }
                _ => self.input = Some(inp),
            }
            return Cmd::None;
        }
        if self.view == VIEW_SETTINGS {
            if self.list.nav(&k) {
                return Cmd::None;
            }
            let sel = self.list.sel;
            match k.code {
                KeyCode::Char(' ') | KeyCode::Enter if sel == THEME_ROW => {
                    let key = theme::cycle_theme(1);
                    ctx.settings.theme = key.to_string();
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set theme = {key}"));
                    } else {
                        self.save_theme(ctx, true);
                    }
                }
                KeyCode::Char(' ') | KeyCode::Enter if sel < crate::settings::KEYS.len() => {
                    let (key, _) = crate::settings::KEYS[sel];
                    let on = !crate::settings::get(&ctx.settings, key).unwrap_or(false);
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set {key} = {}", if on { "on" } else { "off" }));
                    } else if let Err(e) =
                        crate::settings::set(&mut ctx.settings, key, on).and_then(|_| crate::settings::save(&ctx.settings))
                    {
                        ctx.error(format!("Could not save settings: {e}"));
                    } else {
                        ctx.toast(format!("{key} = {}", if on { "on" } else { "off" }));
                    }
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    let delta = if k.code == KeyCode::Char('t') { 1 } else { -1 };
                    let key = theme::cycle_theme(delta);
                    ctx.settings.theme = key.to_string();
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set theme = {key}"));
                    } else {
                        self.save_theme(ctx, true);
                    }
                }
                KeyCode::Char('r') => self.reload(ctx),
                _ => {}
            }
            return Cmd::None;
        }
        if self.view == VIEW_RULES {
            if self.rules_list.nav(&k) {
                return Cmd::None;
            }
            match k.code {
                KeyCode::Char('a') => {
                    self.input =
                        Some(Input { prompt: "Protected path (never cleaned):".into(), text: String::new(), kind: InputKind::Protected });
                }
                KeyCode::Char('g') => {
                    self.input = Some(Input {
                        prompt: "Path to clean only when files are older than N days:".into(),
                        text: String::new(),
                        kind: InputKind::AgePath,
                    });
                }
                KeyCode::Char('x') | KeyCode::Char('d') | KeyCode::Delete => self.remove_selected_rule(ctx),
                KeyCode::Char('r') => {
                    self.rules = rules::load();
                    ctx.toast(rules::summary(&self.rules));
                }
                _ => {}
            }
            return Cmd::None;
        }
        if self.view == VIEW_PROFILES {
            if self.profile_list.nav(&k) {
                return Cmd::None;
            }
            match k.code {
                KeyCode::Enter => self.preview_selected_profile(),
                KeyCode::Char('y') => match self.pending.clone() {
                    Some(Pending::Profile(key)) => {
                        let name = self.profiles.iter().find(|p| p.key == key).map(|p| p.name).unwrap_or(key.as_str());
                        return Cmd::Confirm(Confirm {
                            title: "Apply system profile".into(),
                            body: vec![
                                Line::from(format!("Apply the '{}' profile now?", name)),
                                Line::from("Theme is saved, tweaks are journaled and reversible (undo in Backups),").fg(DIM),
                                Line::from("and the clean preset runs after this confirmation.").fg(DIM),
                            ],
                            yes: "Apply".into(),
                            danger: false,
                            tag: TAG_PROFILE_APPLY,
                        });
                    }
                    Some(Pending::Import(path)) => {
                        return Cmd::Confirm(Confirm {
                            title: "Import portable profile".into(),
                            body: vec![
                                Line::from(format!("Apply the portable profile from {}?", path.display())),
                                Line::from("Settings and theme are saved, rules are merged and known tweaks are applied.").fg(DIM),
                                Line::from("Tweaks are journaled and reversible in Backups.").fg(DIM),
                            ],
                            yes: "Import".into(),
                            danger: false,
                            tag: TAG_IMPORT_APPLY,
                        });
                    }
                    None => ctx.toast("Preview a profile (Enter) or import a file (i) first"),
                },
                KeyCode::Char('e') => self.export_profile(ctx),
                KeyCode::Char('i') => {
                    self.input =
                        Some(Input { prompt: "Portable profile file to import:".into(), text: String::new(), kind: InputKind::ImportPath });
                }
                KeyCode::Char('r') => {
                    self.profiles = profile::system_profiles();
                    ctx.toast(format!("{} profile(s)", self.profiles.len()));
                }
                _ => {}
            }
            return Cmd::None;
        }
        match k.code {
            KeyCode::Char('o') => util::open_in_file_manager(&util::data_dir()),
            KeyCode::Up | KeyCode::Char('k') => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.scroll = self.scroll.saturating_add(1),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(10),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = u16::MAX,
            _ => {}
        }
        Cmd::None
    }

    fn confirmed(&mut self, tag: u32, ctx: &mut Ctx) -> Cmd {
        match tag {
            TAG_PROFILE_APPLY => {
                let Some(Pending::Profile(key)) = self.pending.clone() else { return Cmd::None };
                if self.job.is_some() {
                    ctx.toast("A profile task is already running");
                    return Cmd::None;
                }
                self.profile_lines_title = format!("Applying profile · {key}");
                self.profile_lines = vec!["Applying profile in the background...".into()];
                self.job = Some(Job::spawn("Applying system profile", move |r| {
                    let res = profile::apply_system(&key, true, bfs::dry());
                    r.send(Ev::Profile(res));
                }));
                ctx.toast("Applying profile...");
            }
            TAG_IMPORT_APPLY => {
                let Some(Pending::Import(path)) = self.pending.clone() else { return Cmd::None };
                if self.job.is_some() {
                    ctx.toast("A profile task is already running");
                    return Cmd::None;
                }
                self.profile_lines_title = "Importing portable profile".into();
                self.profile_lines = vec![format!("Importing {}...", path.display())];
                self.job = Some(Job::spawn("Importing portable profile", move |r| {
                    let res = profile::import_file(&path, true, bfs::dry());
                    r.send(Ev::Import(res));
                }));
                ctx.toast("Importing profile...");
            }
            _ => {}
        }
        Cmd::None
    }

    fn scroll(&mut self, d: i32) {
        if self.input.is_some() {
            return;
        }
        if self.view == VIEW_SETTINGS {
            self.list.scroll(d.signum());
            return;
        }
        if self.view == VIEW_RULES {
            self.rules_list.scroll(d);
            return;
        }
        if self.view == VIEW_PROFILES {
            self.profile_list.scroll(d);
            return;
        }
        if d < 0 {
            self.scroll = self.scroll.saturating_sub((-d) as u16);
        } else {
            self.scroll = self.scroll.saturating_add(d as u16);
        }
    }

    fn click(&mut self, _c: u16, row: u16) {
        match self.view {
            VIEW_SETTINGS => {
                self.list.click(row);
            }
            VIEW_RULES => {
                self.rules_list.click(row);
            }
            VIEW_PROFILES => {
                self.profile_list.click(row);
            }
            _ => {}
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self.view {
            VIEW_SETTINGS => vec![("Space", "toggle / cycle theme"), ("t", "next theme"), ("r", "reload")],
            VIEW_RULES => vec![("a", "protect path"), ("g", "min-age"), ("x", "remove"), ("r", "reload")],
            VIEW_PROFILES => vec![("Enter", "preview"), ("y", "apply"), ("e", "export"), ("i", "import")],
            VIEW_OVERVIEW | VIEW_DEVELOPER | VIEW_CREDITS | VIEW_LICENSE => vec![("↑↓", "scroll"), ("o", "open data folder")],
            _ => vec![],
        }
    }
}
