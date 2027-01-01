//! Terminal UI: tabs, background jobs, modals, mouse, help.

mod backups;
mod clean;
mod doctor;
pub mod export;
mod freeup;
mod fx;
mod home;
mod intro;
mod list;
mod settings_tab;
pub mod theme;
mod tools;
mod tweaks;
mod uninstall;

use crate::util::{self, fs as bfs};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use ratatui::Frame;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::*;

// ---------------------------------------------------------------- background jobs

pub enum Msg<T> {
    Progress(usize, usize, String),
    Data(T),
    Finished,
}

#[derive(Clone)]
pub struct Reporter<T> {
    tx: Sender<Msg<T>>,
    cancel: Arc<AtomicBool>,
}

impl<T> Reporter<T> {
    pub fn progress(&self, done: usize, total: usize, label: impl Into<String>) {
        let _ = self.tx.send(Msg::Progress(done, total, label.into()));
    }
    pub fn send(&self, t: T) {
        let _ = self.tx.send(Msg::Data(t));
    }
    /// True once the tab cancelled this job: long scans should stop early.
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

pub struct Job<T> {
    rx: Receiver<Msg<T>>,
    pub done: usize,
    pub total: usize,
    pub label: String,
    pub started: Instant,
    finished: bool,
    cancel: Arc<AtomicBool>,
}

impl<T: Send + 'static> Job<T> {
    pub fn spawn(label: &str, f: impl FnOnce(Reporter<T>) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let rep = Reporter { tx: tx.clone(), cancel: cancel.clone() };
        std::thread::spawn(move || {
            f(rep);
            let _ = tx.send(Msg::Finished);
        });
        Job { rx, done: 0, total: 0, label: label.into(), started: Instant::now(), finished: false, cancel }
    }

    /// Ask the worker to stop and drop all pending messages.
    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.finished = true;
        while self.rx.try_recv().is_ok() {}
    }

    /// Cancellation token of this job (for child scans that want to stop early).
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    /// Drain pending messages; returns the data items received.
    pub fn poll(&mut self) -> Vec<T> {
        let mut out = Vec::new();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Progress(d, t, l) => {
                    self.done = d;
                    self.total = t;
                    self.label = l;
                }
                Msg::Data(x) => out.push(x),
                Msg::Finished => self.finished = true,
            }
        }
        out
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn status(&self, tick: usize) -> String {
        let pct = if self.total > 0 { format!(" {}/{}", self.done, self.total) } else { String::new() };
        format!("{} {}{}  ({}s)", spinner(tick), self.label, pct, self.started.elapsed().as_secs())
    }
}

// ---------------------------------------------------------------- tab contract

pub struct Ctx {
    pub tick: usize,
    pub admin: bool,
    pub toast: Option<(String, Instant, Color)>,
    pub hardware: Option<crate::doctor::Hardware>,
    pub switch_to: Option<usize>,
    /// TUI preferences (effects, mouse), loaded at start and editable in Backups -> Settings.
    pub settings: crate::settings::Settings,
    /// Tick at which the confetti burst started, if one is running.
    pub confetti: Option<usize>,
}

impl Ctx {
    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now(), OK));
    }
    pub fn error(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now(), BAD));
    }
}

pub struct Confirm {
    pub title: String,
    pub body: Vec<Line<'static>>,
    pub yes: String,
    pub danger: bool,
    pub tag: u32,
}

pub enum Cmd {
    None,
    Confirm(Confirm),

    Info(String, Vec<Line<'static>>),
    /// Leave the TUI, run a command in the real terminal (e.g. sudo), come back, then call `confirmed(tag)`
    Foreground(Vec<String>, u32),
    Quit,
}

pub trait Tab {
    fn title(&self) -> &'static str;
    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx);
    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd;
    fn tick(&mut self, _ctx: &mut Ctx) {}
    fn hints(&self) -> Vec<(&'static str, &'static str)>;
    fn confirmed(&mut self, _tag: u32, _ctx: &mut Ctx) -> Cmd {
        Cmd::None
    }
    /// Called when the tab becomes visible.
    fn activate(&mut self, _ctx: &mut Ctx) {}
    fn busy(&self, _tick: usize) -> Option<String> {
        None
    }
    /// True while the tab is reading text (search box): global keys are disabled.
    fn typing(&self) -> bool {
        false
    }
    fn click(&mut self, _col: u16, _row: u16) {}
    fn scroll(&mut self, _delta: i32) {}
    /// Sub-view switch (Left/Right) handled by the tab.
    fn sub(&mut self, _dir: i32, _ctx: &mut Ctx) {}
    /// Double Esc: abort the running action. Returns true when something was aborted.
    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        false
    }
    /// One-line purpose of the tab, shown in the status line when nothing else is active.
    fn description(&self) -> &'static str {
        ""
    }
    /// Explain mode (`i` / `?`): metadata about the selected item, if this tab has one.
    fn explain(&self) -> Option<crate::explain::Explain> {
        None
    }
    /// Command palette dispatch for this tab (e.g. `open 3` on Tools, `view 1` on Settings,
    /// `find <tweak-id>` on Tweaks, `view timeline` on Backups).
    fn command(&mut self, _cmd: &str, _ctx: &mut Ctx) -> Cmd {
        Cmd::None
    }
}

enum Modal {
    Confirm(usize, Confirm),
    Info(String, Vec<Line<'static>>, u16),
    Explain(String, Vec<Line<'static>>, u16),
    Palette { query: String, sel: usize },
    Help,
}

struct App {
    tabs: Vec<Box<dyn Tab>>,
    active: usize,
    ctx: Ctx,
    modal: Option<Modal>,
    tab_rects: Vec<Rect>,
    body: Rect,
    quit: bool,
    os_line: String,
    last_esc: Option<Instant>,
    palette_all: Vec<crate::palette::Entry>,
}

pub const TAB_HOME: usize = 0;
pub const TAB_CLEAN: usize = 1;
pub const TAB_UNINSTALL: usize = 2;
pub const TAB_TWEAKS: usize = 3;
pub const TAB_DOCTOR: usize = 4;
pub const TAB_FREEUP: usize = 5;
pub const TAB_BACKUPS: usize = 6;
pub const TAB_TOOLS: usize = 7;
pub const TAB_SETTINGS: usize = 8;

impl App {
    fn new(start_tab: usize) -> Self {
        App {
            tabs: vec![
                Box::new(home::Home::new()),
                Box::new(clean::CleanTab::new()),
                Box::new(uninstall::UninstallTab::new()),
                Box::new(tweaks::TweaksTab::new()),
                Box::new(doctor::DoctorTab::new()),
                Box::new(freeup::FreeUpTab::new()),
                Box::new(backups::BackupsTab::new()),
                Box::new(tools::ToolsTab::new()),
                Box::new(settings_tab::SettingsTab::new()),
            ],
            active: start_tab,
            ctx: {
                let settings = crate::settings::load();
                theme::set_theme(&settings.theme);
                Ctx { tick: 0, admin: util::is_admin(), toast: None, hardware: None, switch_to: None, settings, confetti: None }
            },
            modal: None,
            tab_rects: vec![],
            body: Rect::default(),
            quit: false,
            last_esc: None,
            palette_all: Vec::new(),
            os_line: format!("{} · {}", util::sys::os_pretty(), util::native_arch()),
        }
    }

    fn step(&mut self) {
        self.ctx.tick = self.ctx.tick.wrapping_add(1);
        for t in self.tabs.iter_mut() {
            t.tick(&mut self.ctx);
        }
        if let Some(start) = self.ctx.confetti {
            if self.ctx.tick.saturating_sub(start) >= fx::CONFETTI_TICKS {
                self.ctx.confetti = None;
            }
        }
        if let Some(i) = self.ctx.switch_to.take() {
            self.switch(i);
        }
    }
}

/// Render the real UI off-screen (for tests, docs and screenshots).
/// `keys` is a comma list like "Right,Down,Space,a"; jobs are awaited (up to `wait`) before and after the keys.
pub fn snapshot(start_tab: usize, width: u16, height: u16, keys: &str, wait: Duration) -> ratatui::buffer::Buffer {
    use ratatui::backend::TestBackend;
    let mut term = ratatui::Terminal::new(TestBackend::new(width, height)).expect("test backend");
    let mut app = App::new(start_tab);
    app.tabs[app.active].activate(&mut app.ctx);
    let settle = |app: &mut App, term: &mut ratatui::Terminal<TestBackend>| {
        let t0 = Instant::now();
        loop {
            app.step();
            let _ = term.draw(|f| app.draw(f));
            let busy = app.tabs.iter().any(|t| t.busy(0).is_some());
            if (!busy && t0.elapsed() > Duration::from_millis(300)) || t0.elapsed() > wait {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    settle(&mut app, &mut term);
    for k in keys.split(',').map(|k| k.trim()).filter(|k| !k.is_empty()) {
        let code = match k {
            "Right" => KeyCode::Right,
            "Left" => KeyCode::Left,
            "Up" => KeyCode::Up,
            "Down" => KeyCode::Down,
            "Enter" => KeyCode::Enter,
            "Esc" => KeyCode::Esc,
            "Tab" => KeyCode::Tab,
            "Space" => KeyCode::Char(' '),
            "PageDown" => KeyCode::PageDown,
            c if c.chars().count() == 1 => KeyCode::Char(c.chars().next().unwrap()),
            _ => continue,
        };
        let _ = app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
        settle(&mut app, &mut term);
    }
    let _ = term.draw(|f| app.draw(f));
    term.backend().buffer().clone()
}

/// Render one boot intro frame off-screen (`broom snapshot --intro-frame`).
pub fn snapshot_intro(width: u16, height: u16, frame: usize) -> ratatui::buffer::Buffer {
    intro::snapshot(width, height, frame)
}

pub fn run(start_tab: usize, with_intro: bool) -> anyhow::Result<()> {
    let settings = crate::settings::load();
    theme::set_theme(&settings.theme);
    if settings.dry_run {
        bfs::DRY_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let mouse = settings.mouse;
    let mut terminal = ratatui::init();
    if mouse {
        let _ = crossterm::execute!(std::io::stdout(), EnableMouseCapture);
    }
    if with_intro && settings.intro {
        let _ = intro::play(&mut terminal);
    }
    crate::session::begin();
    let mut app = App::new(start_tab);
    app.tabs[app.active].activate(&mut app.ctx);
    let res = (|| -> anyhow::Result<()> {
        while !app.quit {
            terminal.draw(|f| app.draw(f))?;
            if event::poll(Duration::from_millis(100))? {
                match event::read()? {
                    Event::Key(k) if k.kind == KeyEventKind::Press => {
                        if let Some(fg) = app.on_key(k) {
                            // run a command in the real terminal
                            if mouse {
                                let _ = crossterm::execute!(std::io::stdout(), DisableMouseCapture);
                            }
                            ratatui::restore();
                            foreground(&fg.0);
                            terminal = ratatui::init();
                            if mouse {
                                let _ = crossterm::execute!(std::io::stdout(), EnableMouseCapture);
                            }
                            let a = app.active;
                            let _ = app.tabs[a].confirmed(fg.1, &mut app.ctx);
                        }
                    }
                    Event::Mouse(m) => app.on_mouse(m.kind, m.column, m.row),
                    _ => {}
                }
            }
            app.step();
        }
        Ok(())
    })();
    let _ = crossterm::execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    res
}

fn foreground(cmd: &[String]) {
    println!("\n  Broom is running: {}\n", cmd.join(" "));
    if let Some((prog, args)) = cmd.split_first() {
        match std::process::Command::new(prog).args(args).status() {
            Ok(s) => println!("\n  Finished ({s})."),
            Err(e) => println!("\n  Could not start: {e}"),
        }
    }
    println!("  Press Enter to return to Broom...");
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
}

impl App {
    fn switch(&mut self, i: usize) {
        if i < self.tabs.len() && i != self.active {
            self.active = i;
            self.tabs[i].activate(&mut self.ctx);
            self.ctx.settings.tui_tab = i;
            if let Err(e) = crate::settings::save(&self.ctx.settings) {
                self.ctx.error(format!("Could not save settings: {e}"));
            }
        }
    }

    fn on_key(&mut self, k: KeyEvent) -> Option<(Vec<String>, u32)> {
        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return None;
        }
        // modal first
        if let Some(m) = self.modal.take() {
            match m {
                Modal::Confirm(tab, c) => match k.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        let tag = c.tag;
                        match self.tabs[tab].confirmed(tag, &mut self.ctx) {
                            Cmd::Foreground(fg, t) => return Some((fg, t)),
                            _ => {}
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc | KeyCode::Char('q') => {}
                    _ => self.modal = Some(Modal::Confirm(tab, c)),
                },
                Modal::Info(t, l, scroll) => match k.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('i') => {}
                    KeyCode::Down | KeyCode::Char('j') => self.modal = Some(Modal::Info(t, l, scroll.saturating_add(1))),
                    KeyCode::Up | KeyCode::Char('k') => self.modal = Some(Modal::Info(t, l, scroll.saturating_sub(1))),
                    KeyCode::PageDown => self.modal = Some(Modal::Info(t, l, scroll.saturating_add(10))),
                    KeyCode::PageUp => self.modal = Some(Modal::Info(t, l, scroll.saturating_sub(10))),
                    _ => self.modal = Some(Modal::Info(t, l, scroll)),
                },
                Modal::Help => {}
                Modal::Explain(t, l, scroll) => match k.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('i') | KeyCode::Char('?') => {}
                    KeyCode::Down | KeyCode::Char('j') => self.modal = Some(Modal::Explain(t, l, scroll.saturating_add(1))),
                    KeyCode::Up | KeyCode::Char('k') => self.modal = Some(Modal::Explain(t, l, scroll.saturating_sub(1))),
                    KeyCode::PageDown => self.modal = Some(Modal::Explain(t, l, scroll.saturating_add(10))),
                    KeyCode::PageUp => self.modal = Some(Modal::Explain(t, l, scroll.saturating_sub(10))),
                    _ => self.modal = Some(Modal::Explain(t, l, scroll)),
                },
                Modal::Palette { query, sel } => {
                    let filtered: Vec<crate::palette::Entry> =
                        crate::palette::search(&self.palette_all, &query, 60).into_iter().cloned().collect();
                    match k.code {
                        KeyCode::Esc => {}
                        KeyCode::Enter => {
                            if let Some(e) = filtered.get(sel) {
                                let action = e.action.clone();
                                if let Some(fg) = self.run_palette_action(&action) {
                                    self.last_esc = None;
                                    return Some(fg);
                                }
                            }
                        }
                        KeyCode::Up => {
                            self.modal = Some(Modal::Palette { query, sel: sel.saturating_sub(1) });
                        }
                        KeyCode::Down => {
                            let max = filtered.len().saturating_sub(1);
                            self.modal = Some(Modal::Palette { query, sel: (sel + 1).min(max) });
                        }
                        KeyCode::PageUp => {
                            self.modal = Some(Modal::Palette { query, sel: sel.saturating_sub(10) });
                        }
                        KeyCode::PageDown => {
                            let max = filtered.len().saturating_sub(1);
                            self.modal = Some(Modal::Palette { query, sel: (sel + 10).min(max) });
                        }
                        KeyCode::Backspace => {
                            let mut q = query;
                            q.pop();
                            self.modal = Some(Modal::Palette { query: q, sel: 0 });
                        }
                        KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) && !k.modifiers.contains(KeyModifiers::ALT) => {
                            let mut q = query;
                            q.push(c);
                            self.modal = Some(Modal::Palette { query: q, sel: 0 });
                        }
                        _ => self.modal = Some(Modal::Palette { query, sel }),
                    }
                }
            }
            self.last_esc = None;
            return None;
        }
        // Command palette opens with Ctrl+P anywhere (except while typing in a search box).
        if k.code == KeyCode::Char('p') && k.modifiers.contains(KeyModifiers::CONTROL) && !self.tabs[self.active].typing() {
            self.open_palette();
            return None;
        }
        // Double Esc aborts the running action of the active tab (or leaves the pane first).
        if k.code == KeyCode::Esc && k.modifiers.is_empty() {
            if self.last_esc.is_some_and(|t| t.elapsed() < Duration::from_millis(1200)) {
                self.last_esc = None;
                let a = self.active;
                if self.tabs[a].cancel(&mut self.ctx) {
                    self.ctx.toast("Action cancelled");
                }
                return None;
            }
        }
        self.last_esc = if k.code == KeyCode::Esc { Some(Instant::now()) } else { None };
        let typing = self.tabs[self.active].typing();
        if !typing {
            match k.code {
                KeyCode::Char('q') | KeyCode::Char('Q') => {
                    self.quit = true;
                    return None;
                }
                KeyCode::Char(':') => {
                    self.open_palette();
                    return None;
                }
                KeyCode::Char('?') => {
                    if !self.explain_selected() {
                        self.modal = Some(Modal::Help);
                    }
                    return None;
                }
                KeyCode::F(1) => {
                    self.modal = Some(Modal::Help);
                    return None;
                }
                KeyCode::Char('i') => {
                    let a = self.active;
                    if self.tabs[a].explain().is_some() {
                        self.explain_selected();
                        return None;
                    }
                }
                KeyCode::F(2) => {
                    let d = !bfs::dry();
                    bfs::DRY_RUN.store(d, std::sync::atomic::Ordering::Relaxed);
                    self.ctx.settings.dry_run = d;
                    if let Err(e) = crate::settings::save(&self.ctx.settings) {
                        self.ctx.error(format!("Could not save settings: {e}"));
                    } else {
                        self.ctx.toast(if d { "Dry run ON - nothing will be changed" } else { "Dry run OFF - changes are real" });
                    }
                    return None;
                }
                KeyCode::Tab => {
                    self.switch((self.active + 1) % self.tabs.len());
                    return None;
                }
                KeyCode::BackTab => {
                    self.switch((self.active + self.tabs.len() - 1) % self.tabs.len());
                    return None;
                }
                KeyCode::Char(c @ '1'..='9') => {
                    self.switch(c as usize - '1' as usize);
                    return None;
                }
                KeyCode::Left => {
                    let a = self.active;
                    self.tabs[a].sub(-1, &mut self.ctx);
                    return None;
                }
                KeyCode::Right => {
                    let a = self.active;
                    self.tabs[a].sub(1, &mut self.ctx);
                    return None;
                }
                _ => {}
            }
        }
        let a = self.active;
        match self.tabs[a].key(k, &mut self.ctx) {
            Cmd::None => {}
            Cmd::Quit => self.quit = true,
            Cmd::Confirm(c) => self.modal = Some(Modal::Confirm(a, c)),
            Cmd::Info(t, l) => self.modal = Some(Modal::Info(t, l, 0)),
            Cmd::Foreground(cmd, tag) => return Some((cmd, tag)),
        }
        None
    }

    fn on_mouse(&mut self, kind: MouseEventKind, col: u16, row: u16) {
        match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.modal.is_some() {
                    return;
                }
                if let Some(i) = self.tab_rects.iter().position(|r| r.contains((col, row).into())) {
                    self.switch(i);
                } else if self.body.contains((col, row).into()) {
                    let a = self.active;
                    self.tabs[a].click(col, row);
                }
            }
            MouseEventKind::ScrollDown => {
                let a = self.active;
                self.tabs[a].scroll(3);
            }
            MouseEventKind::ScrollUp => {
                let a = self.active;
                self.tabs[a].scroll(-3);
            }
            _ => {}
        }
    }

    fn draw(&mut self, f: &mut Frame) {
        let [header, _, tabs, _, body, status, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(f.area());
        self.draw_header(f, header);
        self.draw_tabs(f, tabs);
        self.body = body.inner(Margin { horizontal: 1, vertical: 0 });
        let a = self.active;
        self.tabs[a].render(f, self.body, &self.ctx);
        self.draw_status(f, status);
        let mut h = self.tabs[a].hints();
        h.extend_from_slice(&[("Tab", "tabs"), ("Ctrl+P", "palette"), ("F2", "dry run"), ("?", "help"), ("q", "quit")]);
        draw_footer(f, footer, &h);
        if let Some(start) = self.ctx.confetti {
            let age = self.ctx.tick.saturating_sub(start);
            if age < fx::CONFETTI_TICKS {
                f.render_widget(fx::Confetti { age }, self.body);
            }
        }
        match &self.modal {
            Some(Modal::Confirm(_, c)) => draw_confirm(f, c),
            Some(Modal::Info(t, l, s)) => draw_info(f, t, l, *s),
            Some(Modal::Explain(t, l, s)) => draw_info(f, t, l, *s),
            Some(Modal::Palette { query, sel }) => self.draw_palette(f, query, *sel),
            Some(Modal::Help) => draw_help(f, &self.tabs[a].hints()),
            None => {}
        }
        // Last step of every frame: swap base palette colors for the active theme.
        f.render_widget(theme::ThemePaint, f.area());
    }

    fn open_palette(&mut self) {
        if !self.ctx.settings.palette {
            self.ctx.toast("Command palette is off (broom settings palette on)");
            return;
        }
        self.palette_all = crate::palette::catalog();
        self.modal = Some(Modal::Palette { query: String::new(), sel: 0 });
    }

    /// Show the Explain modal for the active tab's selection. Returns false when there is none.
    fn explain_selected(&mut self) -> bool {
        let a = self.active;
        let Some(e) = self.tabs[a].explain() else {
            self.ctx.toast("Nothing selected to explain");
            return false;
        };
        let mut lines =
            vec![Line::from(Span::styled(e.title.clone(), Style::new().fg(ACCENT).add_modifier(Modifier::BOLD))), Line::default()];
        for l in e.lines() {
            lines.push(Line::from(l));
        }
        self.modal = Some(Modal::Explain("Explain".into(), lines, 0));
        true
    }

    fn run_palette_action(&mut self, action: &str) -> Option<(Vec<String>, u32)> {
        if let Some(n) = action.strip_prefix("tab:") {
            if let Ok(i) = n.parse::<usize>() {
                self.switch(i);
            }
        } else if let Some(n) = action.strip_prefix("tool:") {
            self.switch(TAB_TOOLS);
            if let Ok(i) = n.parse::<usize>() {
                let a = self.active;
                if let Cmd::Foreground(c, t) = self.tabs[a].command(&format!("open {i}"), &mut self.ctx) {
                    return Some((c, t));
                }
            }
        } else if let Some(n) = action.strip_prefix("settings:") {
            self.switch(TAB_SETTINGS);
            if let Ok(i) = n.parse::<usize>() {
                let a = self.active;
                if let Cmd::Foreground(c, t) = self.tabs[a].command(&format!("view {i}"), &mut self.ctx) {
                    return Some((c, t));
                }
            }
        } else if let Some(key) = action.strip_prefix("theme:") {
            let mut s = self.ctx.settings.clone();
            match crate::settings::set_theme(&mut s, key) {
                Ok(k) => match crate::settings::save(&s) {
                    Ok(()) => {
                        self.ctx.settings = s;
                        theme::set_theme(&k);
                        self.ctx.toast(format!("Theme: {k}"));
                    }
                    Err(e) => self.ctx.error(e),
                },
                Err(e) => self.ctx.error(e),
            }
        } else if let Some(key) = action.strip_prefix("setting:") {
            let cur = crate::settings::get(&self.ctx.settings, key).unwrap_or(false);
            let mut s = self.ctx.settings.clone();
            match crate::settings::set(&mut s, key, !cur) {
                Ok(()) => match crate::settings::save(&s) {
                    Ok(()) => {
                        self.ctx.settings = s;
                        self.ctx.toast(format!("{key}: {}", if cur { "off" } else { "on" }));
                    }
                    Err(e) => self.ctx.error(e),
                },
                Err(e) => self.ctx.error(e),
            }
        } else if let Some(id) = action.strip_prefix("tweak:") {
            self.switch(TAB_TWEAKS);
            let a = self.active;
            if let Cmd::Foreground(c, t) = self.tabs[a].command(&format!("find {id}"), &mut self.ctx) {
                return Some((c, t));
            }
        } else {
            match action {
                "action:dryrun" => {
                    let d = !bfs::dry();
                    bfs::DRY_RUN.store(d, Ordering::Relaxed);
                    self.ctx.toast(if d { "Dry run ON - nothing will be changed" } else { "Dry run OFF - changes are real" });
                }
                "action:help" => self.modal = Some(Modal::Help),
                "action:explain" => {
                    self.explain_selected();
                }
                "action:timeline" => {
                    self.switch(TAB_BACKUPS);
                    let a = self.active;
                    let _ = self.tabs[a].command("view timeline", &mut self.ctx);
                }
                "action:report-html" => match crate::report_html::build_html(&self.ctx.settings.report_theme) {
                    Ok(html) => {
                        let dir = util::data_dir().join("Reports");
                        let path = dir.join(format!("report-{}.html", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                        let res = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, html));
                        match res {
                            Ok(()) => {
                                let body = vec![
                                    Line::from("HTML report card written (self-contained, offline, no external assets)."),
                                    Line::default(),
                                    Line::from(format!("File: {}", path.display())),
                                    Line::from("Open it in any browser to view or print it."),
                                ];
                                self.modal = Some(Modal::Info("HTML report".into(), body, 0));
                            }
                            Err(e) => self.ctx.error(format!("Could not write report: {e}")),
                        }
                    }
                    Err(e) => self.ctx.error(e),
                },
                _ => {}
            }
        }
        None
    }

    fn draw_palette(&self, f: &mut Frame, query: &str, sel: usize) {
        let w = 78.min(f.area().width.saturating_sub(4)).max(40);
        let h = 22.min(f.area().height.saturating_sub(4)).max(10);
        let area = centered(f.area(), w, h);
        f.render_widget(Clear, area);
        let res = crate::palette::search(&self.palette_all, query, 60);
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(vec![
            Span::styled(" > ", Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::raw(query.to_string()),
            Span::styled("▌", Style::new().fg(ACCENT)),
        ]));
        lines.push(Line::default());
        let visible = area.height.saturating_sub(5) as usize;
        if res.is_empty() {
            lines.push(Line::from("  no match").fg(DIM));
        } else {
            let start = sel.saturating_sub(visible.saturating_sub(1));
            for (i, e) in res.iter().enumerate().skip(start).take(visible.max(1)) {
                lines.push(Line::from(vec![
                    Span::styled(format!(" {:<10}", clip(&e.group, 9)), Style::new().fg(DIM)),
                    Span::raw(if i == sel { "▸ " } else { "  " }),
                    Span::styled(
                        e.title.clone(),
                        if i == sel { Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::new().fg(TEXT) },
                    ),
                    Span::styled(format!("  {}", e.hint), Style::new().fg(DIM)),
                ]));
            }
        }
        f.render_widget(
            Paragraph::new(lines)
                .style(Style::new().fg(TEXT))
                .block(focused_block("Command palette").title_bottom(Line::from(" ↑↓ choose · Enter run · Esc close ").fg(DIM))),
            area,
        );
    }

    fn draw_header(&self, f: &mut Frame, area: Rect) {
        let sys = bfs::system_root();
        let disk = util::sys::disks().into_iter().find(|d| sys.starts_with(&d.mount) || d.mount == sys);
        let sep = Style::new().fg(BORDER);
        let dry = bfs::dry();
        let badge = if self.ctx.admin { " ADMIN " } else { " LIMITED " };
        let badge_w = text_width(badge) + if dry { 1 + " DRY RUN ".len() } else { 0 };
        let mut spans = vec![
            Span::raw(" "),
            Span::styled(" BROOM ", Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" v{}", util::VERSION), Style::new().fg(DIM)),
        ];
        // Room between the brand and the status badges; drop or shorten parts to fit narrow terminals.
        let mut room = (area.width as usize).saturating_sub(1 + 7 + 1 + util::VERSION.len() + badge_w + 2);
        if room >= 6 {
            let os_avail = room.saturating_sub(5);
            if os_avail >= 8 {
                let shown = clip(&self.os_line, os_avail);
                let w = text_width(&shown);
                spans.push(Span::styled("  ·  ", sep));
                spans.push(Span::styled(shown, Style::new().fg(TEXT)));
                room -= 5 + w;
            }
        }
        if let Some(d) = disk {
            let used = 1.0 - d.free as f64 / d.total.max(1) as f64;
            let mount = clip(&d.mount.display().to_string(), 12);
            let tail = format!("{} free", util::fmt_size(d.free));
            let need = 5 + text_width(&mount) + 1 + 10 + 1 + text_width(&tail);
            if room >= need {
                spans.push(Span::styled("  ·  ", sep));
                spans.push(Span::styled(mount, Style::new().fg(TEXT)));
                spans.push(Span::raw(" "));
                spans.push(Span::styled(bar(used, 10), Style::new().fg(bar_color(used))));
                spans.push(Span::styled(format!(" {tail}"), Style::new().fg(DIM)));
            }
        }
        spans.push(Span::raw("  "));
        if self.ctx.admin {
            spans.push(Span::styled(badge, Style::new().fg(INK).bg(OK).add_modifier(Modifier::BOLD)));
        } else {
            spans.push(Span::styled(badge, Style::new().fg(INK).bg(WARN)));
        }
        if dry {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(" DRY RUN ", Style::new().fg(INK).bg(ACCENT2).add_modifier(Modifier::BOLD)));
        }
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    fn draw_tabs(&mut self, f: &mut Frame, area: Rect) {
        self.tab_rects.clear();
        let bar = Style::new().bg(SURFACE);
        f.render_widget(Block::new().style(bar), area);
        // Full labels when they fit; otherwise compact numbers plus the active tab's name.
        let full_w: usize = self.tabs.iter().enumerate().map(|(i, t)| format!(" {} {} ", i + 1, t.title()).len()).sum::<usize>() + 1;
        let compact = (area.width as usize) < full_w;
        let mut x = area.x + 1;
        let mut spans = vec![Span::styled(" ", bar)];
        for (i, t) in self.tabs.iter().enumerate() {
            let num = format!(" {} ", i + 1);
            let name = format!("{} ", t.title());
            let show_name = !compact || i == self.active;
            let text = if show_name { format!("{num}{name}") } else { num.clone() };
            let w = text_width(&text) as u16;
            self.tab_rects.push(Rect::new(x, area.y, w, 1));
            x += w;
            if i == self.active {
                spans.push(Span::styled(text, Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD)));
            } else if self.tabs[i].busy(0).is_some() {
                if show_name {
                    spans.push(Span::styled(num, Style::new().fg(ACCENT).bg(SURFACE)));
                    spans.push(Span::styled(name, Style::new().fg(ACCENT).bg(SURFACE).add_modifier(Modifier::BOLD)));
                } else {
                    spans.push(Span::styled(text, Style::new().fg(ACCENT).bg(SURFACE).add_modifier(Modifier::BOLD)));
                }
            } else if show_name {
                spans.push(Span::styled(num, Style::new().fg(DIM).bg(SURFACE)));
                spans.push(Span::styled(name, Style::new().fg(TEXT).bg(SURFACE)));
            } else {
                spans.push(Span::styled(text, Style::new().fg(DIM).bg(SURFACE)));
            }
        }
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    fn draw_status(&mut self, f: &mut Frame, area: Rect) {
        let a = self.active;
        let line = if let Some(b) = self.tabs[a].busy(self.ctx.tick) {
            if self.ctx.settings.animations {
                let (broom, dust) = fx::broom_frame(self.ctx.tick);
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(broom, Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
                    Span::styled(dust, Style::new().fg(ACCENT2)),
                    Span::raw("  "),
                    Span::styled(b, Style::new().fg(ACCENT)),
                ])
            } else {
                Line::from(Span::styled(format!(" {b}"), Style::new().fg(ACCENT)))
            }
        } else if let Some((msg, at, color)) = &self.ctx.toast {
            if at.elapsed() < Duration::from_secs(6) {
                Line::from(Span::styled(format!(" {msg}"), Style::new().fg(*color)))
            } else {
                Line::default()
            }
        } else {
            let d = self.tabs[a].description();
            if d.is_empty() {
                Line::default()
            } else {
                let w = area.width.saturating_sub(2) as usize;
                Line::from(Span::styled(format!(" {}", clip(d, w)), Style::new().fg(DIM)))
            }
        };
        f.render_widget(Paragraph::new(line), area);
    }
}

/// Footer that never overflows: hints are added while they fit; `? help` and `q quit`
/// are reserved at the end when there is room.
fn draw_footer(f: &mut Frame, area: Rect, pairs: &[(&str, &str)]) {
    let total = area.width as usize;
    let tail: Vec<(&str, &str)> = pairs.iter().rev().take(2).rev().copied().collect();
    let tail_w: usize = tail.iter().map(|(k, l)| text_width(k) + 1 + 1 + text_width(l) + 2).sum();
    let mut spans: Vec<Span<'static>> = vec![Span::raw(" ")];
    let mut used = 1usize;
    let head = &pairs[..pairs.len().saturating_sub(tail.len())];
    let budget = total.saturating_sub(tail_w);
    for (k, l) in head {
        let w = text_width(k) + 1 + 1 + text_width(l) + 2;
        if used + w > budget {
            break;
        }
        spans.push(key(k));
        spans.push(Span::styled(format!(" {l}"), Style::new().fg(TEXT)));
        spans.push(Span::raw("  "));
        used += w;
    }
    for (k, l) in tail {
        let w = text_width(k) + 1 + 1 + text_width(l);
        if used + w + 2 > total {
            break;
        }
        spans.push(key(k));
        spans.push(Span::styled(format!(" {l}"), Style::new().fg(TEXT)));
        spans.push(Span::raw(" "));
        used += w + 1;
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_confirm(f: &mut Frame, c: &Confirm) {
    let w = 78.min(f.area().width.saturating_sub(4)).max(30);
    let h = (c.body.len() as u16 + if c.danger { 8 } else { 6 }).min(f.area().height.saturating_sub(2));
    let area = centered(f.area(), w, h);
    f.render_widget(Clear, area);
    let mut lines = Vec::new();
    if c.danger {
        lines.push(Line::from(" ! This action is hard to undo".to_string()).fg(BAD).add_modifier(Modifier::BOLD));
        lines.push(Line::default());
    }
    lines.extend(c.body.clone());
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(format!(" Y  {} ", c.yes), Style::new().fg(INK).bg(if c.danger { BAD } else { OK }).add_modifier(Modifier::BOLD)),
        Span::raw("   "),
        Span::styled(" N  Cancel ", Style::new().fg(TEXT).bg(SURFACE)),
    ]));
    lines.push(Line::from(" Enter/Y confirm · Esc/N cancel".to_string()).fg(DIM));
    let block = if c.danger { block(&c.title).border_style(Style::new().fg(BAD)) } else { focused_block(&c.title) };
    f.render_widget(Paragraph::new(lines).style(Style::new().fg(TEXT)).wrap(Wrap { trim: false }).block(block), area);
}

fn draw_info(f: &mut Frame, title: &str, lines: &[Line<'static>], scroll: u16) {
    let area = centered(f.area(), (f.area().width * 4 / 5).max(60), (f.area().height * 4 / 5).max(12));
    f.render_widget(Clear, area);
    f.render_widget(
        Paragraph::new(Text::from(lines.to_vec()))
            .style(Style::new().fg(TEXT))
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0))
            .block(focused_block(title).title_bottom(Line::from(" ↑↓ scroll · Esc close ").fg(DIM))),
        area,
    );
}

fn draw_help(f: &mut Frame, tab_hints: &[(&str, &str)]) {
    let area = centered(f.area(), 78, 34);
    f.render_widget(Clear, area);
    let mut l: Vec<Line> = theme::logo_lines();
    l.push(Line::default());
    l.push(Line::from("Global").fg(ACCENT).bold());
    for (k, d) in [
        ("1-9 / Tab", "switch tabs (or click them)"),
        ("Esc Esc", "cancel the running action"),
        ("← →", "switch views inside a tab / choose a tool"),
        ("↑ ↓ PgUp PgDn", "move (mouse wheel works too)"),
        ("F2", "toggle dry run - nothing is changed while on"),
        ("Ctrl+P / :", "command palette: one field for tabs, tools, tweaks, themes"),
        ("i / ?", "explain the selected item (purpose, risk, source, undo)"),
        ("?", "this help"),
        ("q / Ctrl+C", "quit"),
    ] {
        l.push(Line::from(vec![Span::styled(format!("  {k:<16}"), Style::new().fg(ACCENT2)), Span::raw(d.to_string())]));
    }
    l.push(Line::default());
    l.push(Line::from("Tabs").fg(ACCENT).bold());
    for (n, d) in [
        ("1 Home", "dashboard, system facts and quick actions"),
        ("2 Clean", "analyze junk and sweep after confirmation"),
        ("3 Applications", "programs, startup manager, install catalog"),
        ("4 Tweaks", "tweaks, presets, Debloat, DNS benchmark"),
        ("5 Doctor", "findings, repairs, hardware, security status"),
        ("6 Free up", "Quick Free Up and RAM trimming"),
        ("7 Backups", "tweak journal, registry, quarantine, settings"),
        ("8 Tools", "disk tree, duplicates, file locks, manifest, updates, boot, history, network, sessions, disk trend"),
        ("9 Settings", "settings and themes, About Broom, developer, credits and license"),
    ] {
        l.push(Line::from(vec![Span::styled(format!("  {n:<12}"), Style::new().fg(ACCENT2)), Span::raw(d.to_string())]));
    }
    l.push(Line::default());
    l.push(Line::from("This tab").fg(ACCENT).bold());
    for (k, d) in tab_hints {
        l.push(Line::from(vec![Span::styled(format!("  {k:<16}"), Style::new().fg(ACCENT2)), Span::raw(d.to_string())]));
    }
    f.render_widget(Paragraph::new(l).style(Style::new().fg(TEXT)).wrap(Wrap { trim: false }).block(focused_block("Help")), area);
}
