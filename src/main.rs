//! Broom - clean, uninstall, tweak and diagnose your PC from one terminal UI.
//! https://github.com/philppplik/broom  ·  MIT

// Parts of the API are only used on some operating systems.
#![allow(dead_code)]

mod about;
mod backups;
mod boot;
mod clean;
mod doctor;
mod dupes;
mod explain;
mod game;
mod hash;
mod history;
mod install;
mod locks;
mod manifest;
mod monitor;
mod netdiag;
mod palette;
mod plan;
mod profile;
mod quick;
mod report;
mod report_html;
mod rules;
mod schedule;
mod session;
mod settings;
mod smart;
mod timeline;
mod tree;
mod treemap;
mod tui;
mod tweaks;
mod uninstall;
mod update;
mod updates;
mod util;

use clap::{Parser, Subcommand, ValueEnum};
use std::sync::atomic::Ordering;
use util::fs as bfs;

#[derive(Parser)]
#[command(name = "broom", version, about = "Clean, uninstall, tweak and diagnose your PC - Windows, macOS, Linux", long_about = None)]
struct Cli {
    /// Change nothing: every action only reports what it would do
    #[arg(long, global = true)]
    dry_run: bool,
    /// Windows: don't ask for administrator rights (many items are skipped)
    #[arg(long, global = true)]
    no_elevate: bool,
    /// Skip the 3-second boot intro (also off when `settings intro off`)
    #[arg(long, global = true)]
    no_intro: bool,
    /// Tab to open in the TUI
    #[arg(long, value_enum, default_value_t = StartTab::Home)]
    tab: StartTab,
    #[command(subcommand)]
    cmd: Option<Command>,
}

#[derive(Clone, Copy, ValueEnum)]
enum StartTab {
    Home,
    Clean,
    Uninstall,
    Tweaks,
    Doctor,
    Freeup,
    Backups,
    Tools,
    /// Settings tab (9): settings, themes and the About views; `about` is an alias
    #[value(alias = "about")]
    Settings,
}

#[derive(Clone, Copy, ValueEnum)]
enum Tier {
    Quick,
    Deep,
    Nuclear,
}

#[derive(Subcommand)]
enum Command {
    /// Clean junk. Without --yes only analyzes.
    Clean {
        #[arg(long, value_enum, default_value_t = Tier::Quick)]
        tier: Tier,
        /// Actually delete (otherwise: analysis only)
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// One-key cleanup: Quick-tier junk plus reclaimable RAM. Without --yes only analyzes.
    #[command(alias = "quick")]
    Freeup {
        /// Actually clean and free memory (otherwise: analysis only)
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show RAM use and top memory consumers; --free releases reclaimable memory
    #[command(alias = "mem", alias = "ram")]
    Memory {
        /// Release reclaimable memory now (respects --dry-run)
        #[arg(long)]
        free: bool,
        #[arg(long)]
        json: bool,
    },
    /// List installed software (largest first)
    Uninstall {
        #[arg(long)]
        json: bool,
        /// Measure folder sizes (slower, exact)
        #[arg(long)]
        measure: bool,
    },
    /// List, apply or undo tweaks
    Tweaks {
        #[command(subcommand)]
        action: Option<TweakCmd>,
    },
    /// Health check with hardware-aware recommendations
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Render the UI off-screen (for docs/screenshots/tests)
    #[command(hide = true)]
    Snapshot {
        #[arg(long, value_enum, default_value_t = StartTab::Home)]
        tab: StartTab,
        #[arg(long, default_value_t = 150)]
        width: u16,
        #[arg(long, default_value_t = 42)]
        height: u16,
        /// comma separated keys, e.g. "Right,Down,Space"
        #[arg(long, default_value = "")]
        keys: String,
        /// write an SVG instead of printing text
        #[arg(long)]
        svg: Option<std::path::PathBuf>,
        #[arg(long, default_value_t = 60)]
        wait: u64,
        /// render one frame (0-39) of the boot intro instead of a tab
        #[arg(long)]
        intro_frame: Option<usize>,
        /// render a game from `broom game` instead of a tab
        #[arg(long)]
        game: Option<String>,
        /// ticks to simulate before the game snapshot
        #[arg(long, default_value_t = 0)]
        ticks: usize,
    },
    /// Benchmark public DNS resolvers from this machine
    Dns {
        #[arg(long)]
        json: bool,
    },
    /// Show the developer and project details
    About {
        #[arg(long)]
        json: bool,
    },
    /// Play ten small ASCII games in the terminal. Without a name the game hub opens.
    Game {
        /// Game key, e.g. `snake` (see `broom game --list`)
        game: Option<String>,
        /// List the ten games instead of starting one
        #[arg(long)]
        list: bool,
        #[arg(long)]
        json: bool,
    },
    /// Check for a newer release, or install it (checksum and build provenance verified)
    Update {
        /// Download, verify and replace the running binary
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Create an issue-ready support report (home folder and host name are redacted)
    Report {
        /// Write the report to this file instead of stdout
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// Self-contained HTML report card in the TUI/website look
        #[arg(long)]
        html: bool,
        /// Theme for the HTML report card (default: settings report-theme)
        #[arg(long)]
        theme: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// List, restore or purge quarantined uninstall leftovers
    Backups {
        #[command(subcommand)]
        action: BackupCmd,
    },
    /// Show or change TUI settings: `broom settings [KEY on|off]`
    Settings {
        /// Setting name: animations, confetti or mouse
        key: Option<String>,
        /// on / off (or true / false, 1 / 0)
        value: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Browse and install popular apps with winget, brew, flatpak or apt.
    /// Without an app: list the catalog. With an app: show the exact command (preview).
    Install {
        /// Catalog key or name, e.g. `firefox` or `7zip`
        app: Option<String>,
        /// Run the shown install command (needs internet; preview only without this)
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Disk tree: biggest folders and files below a path (read-only)
    Tree {
        /// Folder to inspect (default: home folder)
        path: Option<std::path::PathBuf>,
        /// How many entries to show
        #[arg(long, default_value_t = 40)]
        top: usize,
        #[arg(long)]
        json: bool,
    },
    /// Duplicate finder: identical files by size and SHA-256 (read-only)
    Dupes {
        /// Folders to scan (default: home folder)
        paths: Vec<std::path::PathBuf>,
        /// Only consider files of at least this size in MiB
        #[arg(long, default_value_t = 1)]
        min_mb: u64,
        #[arg(long)]
        json: bool,
    },
    /// File lock finder: which process keeps a path open? (read-only)
    Locks {
        paths: Vec<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Export installed apps as a manifest, or restore one after a preview
    Manifest {
        #[command(subcommand)]
        action: ManifestCmd,
    },
    /// Update radar: outdated apps from winget / brew / flatpak / apt
    Outdated {
        /// App id or name to preview / update
        app: Option<String>,
        /// Run the shown update command (needs internet)
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Boot time analysis and autostart load (read-only)
    Boot {
        #[arg(long)]
        json: bool,
    },
    /// Doctor history: save a health snapshot (--record) and show trends
    History {
        /// Run a doctor scan and store a snapshot
        #[arg(long)]
        record: bool,
        #[arg(long)]
        json: bool,
    },
    /// Network diagnosis: gateway, DNS, internet and open connections per process
    Net {
        /// Save the result as a baseline for before/after comparisons
        #[arg(long)]
        save_baseline: bool,
        #[arg(long)]
        json: bool,
    },
    /// Session rollback: list, show or roll back all changes of a Broom session
    Sessions {
        #[command(subcommand)]
        action: SessionCmd,
    },
    /// Disk health trend: SMART wear, temperature and errors (read-only)
    Smart {
        /// Append the current values to the SMART history
        #[arg(long)]
        record: bool,
        #[arg(long)]
        json: bool,
    },
    /// Broom Plan: JSON care plans that bundle clean tier, tweaks and a doctor check
    Plan {
        #[command(subcommand)]
        action: PlanCmd,
    },
    /// Activity timeline: sessions, plans, tweaks, backups, quarantine and doctor snapshots (read-only)
    Timeline {
        #[arg(long)]
        json: bool,
    },
    /// Live read-only dashboard: CPU, RAM, disks, top processes, network and SMART
    Monitor {
        /// Refresh interval in milliseconds
        #[arg(long, default_value_t = 1000)]
        interval_ms: u64,
        /// Print one frame and exit
        #[arg(long)]
        once: bool,
        #[arg(long)]
        json: bool,
    },
    /// Protected paths and custom clean rules (rules.json)
    Rules {
        #[command(subcommand)]
        action: RulesCmd,
    },
    /// Opt-in scheduled care: analyze and write a report only (no deletion)
    Schedule {
        #[command(subcommand)]
        action: ScheduleCmd,
    },
    /// Portable Broom profile (settings, theme, rules) and built-in system profiles
    Profile {
        #[command(subcommand)]
        action: ProfileCmd,
    },
    /// Disk treemap: folders and files as areas (read-only)
    Treemap {
        /// Folder to map (default: home folder)
        path: Option<std::path::PathBuf>,
        #[arg(long, default_value_t = 80)]
        width: u16,
        #[arg(long, default_value_t = 24)]
        height: u16,
        #[arg(long)]
        json: bool,
    },
    /// Print version and environment details
    Version {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ManifestCmd {
    /// Write a manifest of the installed catalog apps
    Export {
        /// Write to this file instead of the data folder
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Show the latest manifest
    List {
        #[arg(long)]
        json: bool,
    },
    /// Preview or restore a manifest on this PC
    Restore {
        /// Manifest file (default: the latest export)
        file: Option<std::path::PathBuf>,
        /// Run the shown install commands (needs internet)
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SessionCmd {
    /// List Broom sessions
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one session (all changes recorded in it)
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Roll back a whole session (preview without --yes)
    Rollback {
        id: String,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum BackupCmd {
    /// List quarantine sets
    List {
        #[arg(long)]
        json: bool,
    },
    /// Put a set back in its original place
    Restore {
        /// Folder name or unique prefix (see `broom backups list`)
        name: String,
    },
    /// Delete a set for good
    Purge {
        name: String,
        /// Actually delete (otherwise: report only)
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum TweakCmd {
    List {
        #[arg(long)]
        json: bool,
    },
    Apply {
        ids: Vec<String>,
    },
    Undo {
        ids: Vec<String>,
    },
    /// Export tweaks as a portable JSON profile (ids, or the tweak journal when no ids are given)
    Export {
        ids: Vec<String>,
        /// Write to a file instead of stdout
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
    /// Show which tweaks a profile contains; with --apply, apply the ones this machine knows
    Import {
        file: std::path::PathBuf,
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Subcommand)]
enum PlanCmd {
    /// List built-in plans and plan files in the data folder
    List {
        #[arg(long)]
        json: bool,
    },
    /// Preview what a plan would change (read-only)
    Show {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Run a plan: preview only without --yes
    Run {
        name: String,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum RulesCmd {
    /// Show protected paths and min-age rules
    List {
        #[arg(long)]
        json: bool,
    },
    /// Protect a path: clean will never touch it or anything below it
    Protect { path: String },
    /// Remove a protected path
    Unprotect { path: String },
    /// Clean files below the path only when they are older than N days
    Age { path: String, days: u32 },
    /// Remove a min-age rule
    NoAge { path: String },
}

#[derive(Subcommand)]
enum ScheduleCmd {
    /// Show whether scheduled care is installed
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Register a read-only analyze task (weekly Sunday 10:00 or daily 10:00)
    Install {
        #[arg(long)]
        weekly_analyze: bool,
        #[arg(long)]
        daily_analyze: bool,
        #[arg(long)]
        json: bool,
    },
    /// Remove the scheduled task
    Remove {
        #[arg(long)]
        json: bool,
    },
    /// Task body: read-only analysis and a report file (no deletion)
    Run,
}

#[derive(Subcommand)]
enum ProfileCmd {
    /// List built-in system profiles (gaming, work, laptop)
    List {
        #[arg(long)]
        json: bool,
    },
    /// Preview a built-in system profile
    Show {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Apply a system profile: preview first, --yes applies
    Apply {
        name: String,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Export settings, theme, rules and applied tweak ids as one portable JSON file
    Export {
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Preview or apply a portable profile file
    Import {
        file: std::path::PathBuf,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
}

fn main() {
    let cli = Cli::parse();
    if cli.dry_run {
        bfs::DRY_RUN.store(true, Ordering::Relaxed);
    }
    let read_only = matches!(
        &cli.cmd,
        Some(Command::Uninstall { .. })
            | Some(Command::Doctor { .. })
            | Some(Command::Dns { .. })
            | Some(Command::Snapshot { .. })
            | Some(Command::About { .. })
            | Some(Command::Report { .. })
            | Some(Command::Settings { .. })
            | Some(Command::Game { .. })
            | Some(Command::Install { yes: false, .. })
            | Some(Command::Tree { .. })
            | Some(Command::Dupes { .. })
            | Some(Command::Locks { .. })
            | Some(Command::Boot { .. })
            | Some(Command::History { .. })
            | Some(Command::Net { .. })
            | Some(Command::Smart { .. })
            | Some(Command::Outdated { yes: false, .. })
            | Some(Command::Manifest { action: ManifestCmd::Export { .. } })
            | Some(Command::Manifest { action: ManifestCmd::List { .. } })
            | Some(Command::Manifest { action: ManifestCmd::Restore { yes: false, .. } })
            | Some(Command::Sessions { action: SessionCmd::List { .. } })
            | Some(Command::Sessions { action: SessionCmd::Show { .. } })
            | Some(Command::Sessions { action: SessionCmd::Rollback { yes: false, .. } })
            | Some(Command::Update { yes: false, .. })
            | Some(Command::Backups { action: BackupCmd::List { .. } })
            | Some(Command::Tweaks { action: None })
            | Some(Command::Tweaks { action: Some(TweakCmd::List { .. }) })
            | Some(Command::Tweaks { action: Some(TweakCmd::Export { .. }) })
            | Some(Command::Tweaks { action: Some(TweakCmd::Import { apply: false, .. }) })
            | Some(Command::Freeup { yes: false, .. })
            | Some(Command::Memory { free: false, .. })
            | Some(Command::Plan { action: PlanCmd::List { .. } })
            | Some(Command::Plan { action: PlanCmd::Show { .. } })
            | Some(Command::Plan { action: PlanCmd::Run { yes: false, .. } })
            | Some(Command::Timeline { .. })
            | Some(Command::Monitor { .. })
            | Some(Command::Rules { .. })
            | Some(Command::Schedule { .. })
            | Some(Command::Profile { action: ProfileCmd::List { .. } })
            | Some(Command::Profile { action: ProfileCmd::Show { .. } })
            | Some(Command::Profile { action: ProfileCmd::Apply { yes: false, .. } })
            | Some(Command::Profile { action: ProfileCmd::Export { .. } })
            | Some(Command::Profile { action: ProfileCmd::Import { apply: false, .. } })
            | Some(Command::Treemap { .. })
            | Some(Command::Version { .. })
    ) || matches!(&cli.cmd, Some(Command::Clean { yes: false, .. }));
    #[cfg(windows)]
    // `broom install` never elevates silently: winget runs as the current user and shows its own UAC prompt if needed.
    if !cli.no_elevate && !read_only && !matches!(cli.cmd, Some(Command::Install { .. })) && !util::is_admin() {
        if util::relaunch_elevated() {
            return;
        }
        eprintln!("Broom works best as administrator; continuing with limited rights.");
    }
    let _ = read_only;
    util::log(format!(
        "=== Broom {} on {} ({}) {}",
        util::VERSION,
        util::sys::os_pretty(),
        util::native_arch(),
        if bfs::dry() { "[dry run]" } else { "" }
    ));

    let code = match cli.cmd {
        None => match tui::run(tab_index(cli.tab), !cli.no_intro) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("broom: {e}");
                1
            }
        },
        Some(Command::Clean { tier, yes, json }) => cmd_clean(tier, yes, json),
        Some(Command::Freeup { yes, json }) => cmd_freeup(yes, json),
        Some(Command::Memory { free, json }) => cmd_memory(free, json),
        Some(Command::Uninstall { json, measure }) => {
            let mut v = uninstall::list();
            if measure {
                uninstall::measure(&mut v);
                v.sort_by_key(|a| std::cmp::Reverse(a.size));
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for p in &v {
                    println!("{:>10}  {:<7} {:<50} {}", util::fmt_size(p.size), p.kind.label(), util::ellipsize(&p.name, 50), p.version);
                }
                println!("\n{} programs", v.len());
            }
            0
        }
        Some(Command::Tweaks { action }) => cmd_tweaks(action),
        Some(Command::Snapshot { tab, width, height, keys, svg, wait, intro_frame, game, ticks }) => {
            let buf = if let Some(frame) = intro_frame {
                tui::snapshot_intro(width, height, frame)
            } else if let Some(key) = game {
                match game_snapshot(&key, width, height, ticks) {
                    Some(b) => b,
                    None => {
                        eprintln!("unknown game '{key}' - see `broom game --list`");
                        std::process::exit(2);
                    }
                }
            } else {
                tui::snapshot(tab_index(tab), width, height, &keys, std::time::Duration::from_secs(wait))
            };
            match svg {
                Some(p) => {
                    let _ = std::fs::write(&p, tui::export::to_svg(&buf, "broom"));
                    eprintln!("wrote {}", p.display());
                }
                None => print!("{}", tui::export::to_text(&buf)),
            }
            0
        }
        Some(Command::Doctor { json }) => {
            let r = doctor::scan();
            if json {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            } else {
                let h = &r.hardware;
                println!("{} {} · {} · {} · {} RAM\n", h.manufacturer, h.model, h.os, h.cpu, util::fmt_size(h.ram_total));
                for f in &r.findings {
                    println!("[{:<8}] {:<12} {}\n{:>24}{}", f.severity.label(), f.area, f.title, "", f.detail);
                }
                let rows = r.security.rows();
                if !rows.is_empty() {
                    println!("\nSecurity status ({})", r.security.source);
                    for row in &rows {
                        let tag = match row.ok {
                            Some(true) => "ok",
                            Some(false) => "!!",
                            None => "--",
                        };
                        println!("[{tag:<2}] {:<18} {}", row.label, row.value);
                    }
                }
                println!("\nHealth score: {} / 100", r.score);
            }
            0
        }
        Some(Command::Dns { json }) => {
            let mut p = tweaks::dns::providers();
            tweaks::dns::benchmark(&mut p);
            if json {
                println!("{}", serde_json::to_string_pretty(&p).unwrap_or_default());
            } else {
                println!("Current: {:?}\n", tweaks::dns::current());
                for x in &p {
                    println!("{:<36} {:<16} {}", x.name, x.primary, x.latency.map(|l| format!("{l:.1} ms")).unwrap_or("-".into()));
                }
            }
            0
        }
        Some(Command::About { json }) => cmd_about(json),
        Some(Command::Update { yes, json }) => cmd_update(yes, json),
        Some(Command::Report { out, html, theme, json }) => cmd_report(out, html, theme, json),
        Some(Command::Backups { action }) => cmd_backups(action),
        Some(Command::Settings { key, value, json }) => cmd_settings(key, value, json),
        Some(Command::Game { game, list, json }) => cmd_game(game, list, json),
        Some(Command::Install { app, yes, json }) => cmd_install(app, yes, json),
        Some(Command::Tree { path, top, json }) => cmd_tree(path, top, json),
        Some(Command::Dupes { paths, min_mb, json }) => cmd_dupes(paths, min_mb, json),
        Some(Command::Locks { paths, json }) => cmd_locks(paths, json),
        Some(Command::Manifest { action }) => cmd_manifest(action),
        Some(Command::Outdated { app, yes, json }) => cmd_outdated(app, yes, json),
        Some(Command::Boot { json }) => cmd_boot(json),
        Some(Command::History { record, json }) => cmd_history(record, json),
        Some(Command::Net { save_baseline, json }) => cmd_net(save_baseline, json),
        Some(Command::Sessions { action }) => cmd_sessions(action),
        Some(Command::Smart { record, json }) => cmd_smart(record, json),
        Some(Command::Plan { action }) => cmd_plan(action),
        Some(Command::Timeline { json }) => cmd_timeline(json),
        Some(Command::Monitor { interval_ms, once, json }) => cmd_monitor(interval_ms, once, json),
        Some(Command::Rules { action }) => cmd_rules(action),
        Some(Command::Schedule { action }) => cmd_schedule(action),
        Some(Command::Profile { action }) => cmd_profile(action),
        Some(Command::Treemap { path, width, height, json }) => cmd_treemap(path, width, height, json),
        Some(Command::Version { json }) => cmd_version(json),
    };
    util::log("=== exit");
    std::process::exit(code);
}

fn tab_index(t: StartTab) -> usize {
    match t {
        StartTab::Home => tui::TAB_HOME,
        StartTab::Clean => tui::TAB_CLEAN,
        StartTab::Uninstall => tui::TAB_UNINSTALL,
        StartTab::Tweaks => tui::TAB_TWEAKS,
        StartTab::Doctor => tui::TAB_DOCTOR,
        StartTab::Freeup => tui::TAB_FREEUP,
        StartTab::Backups => tui::TAB_BACKUPS,
        StartTab::Tools => tui::TAB_TOOLS,
        StartTab::Settings => tui::TAB_SETTINGS,
    }
}

/// Snapshot a game screen headless (used by `broom snapshot --game`).
fn game_snapshot(key: &str, width: u16, height: u16, ticks: usize) -> Option<ratatui::buffer::Buffer> {
    game::snapshot(key, width, height, ticks)
}

fn cmd_game(game: Option<String>, list: bool, json: bool) -> i32 {
    match game {
        Some(name) if !list => match game::run(Some(&name)) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("broom game: {e}");
                1
            }
        },
        Some(name) => {
            if game::Game::new(&name).is_none() {
                eprintln!("unknown game '{name}' - see `broom game --list`");
                return 2;
            }
            let _ = (list, json);
            0
        }
        None if list || json => {
            if json {
                println!("{}", serde_json::to_string_pretty(&game::catalog_json()).unwrap_or_default());
            } else {
                print!("{}", game::list_text());
            }
            0
        }
        None => match game::run(None) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("broom game: {e}");
                1
            }
        },
    }
}

fn cmd_clean(tier: Tier, yes: bool, json: bool) -> i32 {
    let max = match tier {
        Tier::Quick => 1,
        Tier::Deep => 2,
        Tier::Nuclear => 3,
    };
    if !yes {
        bfs::DRY_RUN.store(true, Ordering::Relaxed);
    }
    #[cfg(windows)]
    if yes && !bfs::dry() {
        util::reg::new_backup_set();
        if util::is_admin() {
            eprintln!("Creating restore point...");
            util::create_restore_point("Broom clean (CLI)");
        }
    }
    let items: Vec<clean::Item> = clean::catalog().into_iter().filter(|i| i.tier <= max).collect();
    let mut total = 0;
    let mut out = Vec::new();
    for it in &items {
        if !json {
            eprint!("{:<58}", util::ellipsize(it.name, 57));
        }
        let o = clean::execute(it);
        total += o.bytes;
        if !json {
            eprintln!("{:>10}  {}", util::fmt_size(o.bytes), o.note.clone().unwrap_or_default());
        }
        out.push(serde_json::json!({"id": it.id, "name": it.name, "category": it.category, "tier": clean::TIERS[it.tier as usize - 1], "risk": it.risk, "description": it.desc, "bytes": o.bytes, "files": o.files, "note": o.note}));
    }
    if json {
        println!("{}", serde_json::json!({"dry_run": bfs::dry(), "total_bytes": total, "items": out}));
    } else {
        eprintln!("\n{} {}", if bfs::dry() { "Could free" } else { "Freed" }, util::fmt_size(total));
        if !yes {
            eprintln!("(analysis only - add --yes to clean)");
        }
    }
    0
}

fn cmd_freeup(yes: bool, json: bool) -> i32 {
    let rep = if yes { quick::run(|_, _, _| {}) } else { quick::analyze() };
    if json {
        println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
        return 0;
    }
    for it in &rep.items {
        println!("{:<56}{:>10}  {}", util::ellipsize(&it.name, 55), util::fmt_size(it.bytes), it.note.clone().unwrap_or_default());
    }
    println!(
        "\n{} disk: {}{}",
        if rep.dry_run { "Could free" } else { "Freed" },
        util::fmt_size(rep.disk_bytes),
        if rep.dry_run { String::new() } else { format!(" in {} files", rep.disk_files) }
    );
    let m = &rep.memory;
    if m.dry_run {
        println!("RAM: {} (now {} available)", m.note, util::fmt_size(m.before_available));
    } else if m.freed > 0 {
        println!(
            "RAM: freed {} (available {} -> {}){}",
            util::fmt_size(m.freed),
            util::fmt_size(m.before_available),
            util::fmt_size(m.after_available),
            if m.note.is_empty() { String::new() } else { format!(" - {}", m.note) }
        );
    } else {
        println!(
            "RAM: available unchanged ({} background process(es) trimmed, {} of cached pages) - {}",
            m.processes,
            util::fmt_size(m.trimmed_bytes),
            m.note
        );
    }
    if !yes {
        println!("(analysis only - add --yes to clean and free memory)");
    }
    0
}

fn cmd_memory(free: bool, json: bool) -> i32 {
    if free {
        let r = util::mem::free();
        if json {
            println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            return 0;
        }
        if r.dry_run {
            println!("Dry run: {}", r.note);
            println!("Available RAM: {}", util::fmt_size(r.before_available));
        } else {
            println!("Available RAM: {} -> {}", util::fmt_size(r.before_available), util::fmt_size(r.after_available));
            println!("Freed: {}", util::fmt_size(r.freed));
            if r.processes > 0 {
                println!("Trimmed {} background process(es): {} of cached pages released", r.processes, util::fmt_size(r.trimmed_bytes));
            }
            if !r.note.is_empty() {
                println!("Note: {}", r.note);
            }
        }
        return 0;
    }
    let info = util::mem::info(15);
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
        return 0;
    }
    println!(
        "RAM: {} used of {} ({} available, {:.0}%)",
        util::fmt_size(info.used),
        util::fmt_size(info.total),
        util::fmt_size(info.available),
        info.used as f64 / info.total.max(1) as f64 * 100.0
    );
    println!("\nTop {} memory users:", info.processes.len());
    for p in &info.processes {
        println!(
            "{:>10}  {:<32} pid {:<7}{}",
            util::fmt_size(p.bytes),
            util::ellipsize(&p.name, 31),
            p.pid,
            if p.protected { "protected" } else { "" }
        );
    }
    0
}

fn cmd_tweaks(action: Option<TweakCmd>) -> i32 {
    let all = tweaks::catalog();
    match action.unwrap_or(TweakCmd::List { json: false }) {
        TweakCmd::List { json } => {
            if json {
                let v: Vec<serde_json::Value> = all
                    .iter()
                    .map(|t| {
                        serde_json::json!({"id": t.id, "name": t.name, "category": t.category, "risk": t.risk, "source": t.source,
                                                "state": format!("{:?}", tweaks::state(t)), "undo": t.undo_kind(), "description": t.desc})
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for t in &all {
                    let s = match tweaks::state(t) {
                        tweaks::State::Applied => "●",
                        tweaks::State::NotApplied => "○",
                        tweaks::State::Unknown => "?",
                    };
                    println!("{s} {:<34} {:<22} {}", t.id, t.category, t.name);
                }
            }
            0
        }
        TweakCmd::Apply { ids } | TweakCmd::Undo { ids } if ids.is_empty() => {
            eprintln!("give one or more tweak ids (see `broom tweaks list`)");
            2
        }
        TweakCmd::Export { ids, out } => {
            let profile = if ids.is_empty() { tweaks::profile::from_journal() } else { tweaks::profile::build(&ids) };
            if profile.tweaks.is_empty() {
                eprintln!("no tweaks to export (apply tweaks first, or name ids: `broom tweaks export ads-id-off`)");
                return 2;
            }
            match out {
                Some(p) => match tweaks::profile::save(&profile, &p) {
                    Ok(()) => {
                        println!("exported {} tweak(s) to {}", profile.tweaks.len(), p.display());
                        0
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        1
                    }
                },
                None => {
                    println!("{}", serde_json::to_string_pretty(&profile).unwrap_or_default());
                    0
                }
            }
        }
        TweakCmd::Import { file, apply } => {
            let profile = match tweaks::profile::load(&file) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let r = tweaks::profile::resolve(&profile);
            for id in &r.unknown {
                eprintln!("unknown on this machine: {id}");
            }
            if !apply {
                for t in &all {
                    if r.known.iter().any(|id| id.eq_ignore_ascii_case(&t.id)) {
                        println!("{}  {}  {}", t.id, t.category, t.name);
                    }
                }
                println!("\n{} tweak(s) in profile, {} applicable here, {} unknown", profile.tweaks.len(), r.known.len(), r.unknown.len());
                println!("(preview only - add --apply to apply them)");
                return if r.unknown.is_empty() { 0 } else { 2 };
            }
            let mut rc = if r.unknown.is_empty() { 0 } else { 2 };
            for id in &r.known {
                if let Some(t) = all.iter().find(|t| t.id.eq_ignore_ascii_case(id)) {
                    match tweaks::apply(t) {
                        Ok(()) => println!("applied {}", t.name),
                        Err(e) => {
                            eprintln!("failed  {}: {e}", t.name);
                            rc = 1;
                        }
                    }
                }
            }
            rc
        }
        cmd => {
            let undo = matches!(cmd, TweakCmd::Undo { .. });
            let ids = match cmd {
                TweakCmd::Apply { ids } | TweakCmd::Undo { ids } => ids,
                _ => vec![],
            };
            let mut rc = 0;
            for id in ids {
                match all.iter().find(|t| t.id.eq_ignore_ascii_case(&id)) {
                    None => {
                        eprintln!("unknown tweak: {id}");
                        rc = 2;
                    }
                    Some(t) => {
                        let r = if undo { tweaks::undo(t) } else { tweaks::apply(t) };
                        match r {
                            Ok(()) => println!("{} {}", if undo { "undone " } else { "applied" }, t.name),
                            Err(e) => {
                                eprintln!("failed  {}: {e}", t.name);
                                rc = 1;
                            }
                        }
                    }
                }
            }
            rc
        }
    }
}

fn cmd_about(json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(&about::info()).unwrap_or_default());
    } else {
        print!("{}", about::text());
    }
    0
}

fn cmd_report(out: Option<std::path::PathBuf>, html: bool, theme: Option<String>, json: bool) -> i32 {
    if html {
        let theme_key = theme.unwrap_or_else(|| settings::load().report_theme);
        let html = match report_html::build_html(&theme_key) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("{e}");
                return 2;
            }
        };
        return match out {
            Some(p) => match std::fs::write(&p, &html) {
                Ok(()) => {
                    eprintln!("wrote HTML report card to {}", p.display());
                    0
                }
                Err(e) => {
                    eprintln!("could not write {}: {e}", p.display());
                    1
                }
            },
            None => {
                print!("{html}");
                0
            }
        };
    }
    let r = report::build();
    let text = if json { serde_json::to_string_pretty(&r).unwrap_or_default() + "\n" } else { report::render_markdown(&r) };
    match out {
        Some(p) => match std::fs::write(&p, &text) {
            Ok(()) => {
                eprintln!("wrote support report to {}", p.display());
                0
            }
            Err(e) => {
                eprintln!("could not write {}: {e}", p.display());
                1
            }
        },
        None => {
            print!("{text}");
            0
        }
    }
}

fn cmd_backups(action: BackupCmd) -> i32 {
    match action {
        BackupCmd::List { json } => {
            let sets = backups::list_quarantine();
            if json {
                let v: Vec<serde_json::Value> = sets
                    .iter()
                    .map(|s| {
                        serde_json::json!({"name": s.name, "label": backups::pretty(&s.name), "items": s.count, "bytes": s.bytes, "path": s.path})
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else if sets.is_empty() {
                println!("no quarantine sets");
            } else {
                for s in &sets {
                    println!("{:<30} {:>5} item(s) {:>10}  {}", s.name, s.count, util::fmt_size(s.bytes), backups::pretty(&s.name));
                }
            }
            0
        }
        BackupCmd::Restore { name } => {
            let sets = backups::list_quarantine();
            match backups::resolve(&sets, &name) {
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
                Ok(s) => {
                    let n = bfs::restore_quarantine(&s.path);
                    if bfs::dry() {
                        println!("Dry run: would restore {n} item(s) from {}", s.name);
                    } else {
                        println!("Restored {n} item(s) from {}", s.name);
                    }
                    0
                }
            }
        }
        BackupCmd::Purge { name, yes } => {
            let sets = backups::list_quarantine();
            match backups::resolve(&sets, &name) {
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
                Ok(s) => {
                    if !yes {
                        println!(
                            "Would permanently delete '{}' ({} item(s), {}) - add --yes",
                            backups::pretty(&s.name),
                            s.count,
                            util::fmt_size(s.bytes)
                        );
                        return 0;
                    }
                    if bfs::dry() {
                        println!("Dry run: would delete '{}'", backups::pretty(&s.name));
                        return 0;
                    }
                    match backups::purge(s) {
                        Ok(()) => {
                            println!("Deleted '{}'", backups::pretty(&s.name));
                            0
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            1
                        }
                    }
                }
            }
        }
    }
}

fn cmd_update(yes: bool, json: bool) -> i32 {
    let (chk, rel) = match update::check() {
        Ok(c) => c,
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "error": e}));
            } else {
                eprintln!("Could not check for updates: {e}");
            }
            return 1;
        }
    };
    if !yes {
        if json {
            let mut v = serde_json::to_value(&chk).unwrap_or_default();
            v["ok"] = serde_json::json!(true);
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        } else if chk.newer {
            println!("Broom {} is available (you have {}).", chk.latest, chk.current);
            if let Some(a) = &chk.asset {
                println!("Asset for this machine: {a}");
            } else if !chk.release_url.is_empty() {
                println!("No prebuilt binary for this platform: {}", chk.release_url);
            }
            println!("Run `broom update --yes` to download, verify and install it.");
        } else {
            println!("Broom {} is up to date.", chk.current);
        }
        return 0;
    }
    if !chk.newer {
        if json {
            let mut v = serde_json::to_value(&chk).unwrap_or_default();
            v["ok"] = serde_json::json!(true);
            v["updated"] = serde_json::json!(false);
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        } else {
            println!("Broom {} is up to date.", chk.current);
        }
        return 0;
    }
    if bfs::dry() {
        if json {
            println!("{}", serde_json::json!({"ok": true, "dry_run": true, "would_update_to": chk.latest, "asset": chk.asset}));
        } else {
            println!(
                "Dry run: would update from {} to {} ({}).",
                chk.current,
                chk.latest,
                chk.asset.as_deref().unwrap_or("no asset for this platform")
            );
        }
        return 0;
    }
    match update::perform(&rel) {
        Ok(r) => {
            if json {
                let mut v = serde_json::to_value(&r).unwrap_or_default();
                v["ok"] = serde_json::json!(true);
                v["updated"] = serde_json::json!(true);
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                println!("Updated Broom {} -> {} ({}).", r.from, r.to, r.asset);
                println!("SHA-256 verified: {}", r.sha256);
                match &r.attestation {
                    update::Attestation::Verified => println!("Build provenance attestation: verified"),
                    update::Attestation::Skipped(why) => println!("Build provenance attestation: skipped ({why})"),
                    update::Attestation::Failed(why) => println!("Build provenance attestation: failed ({why})"),
                }
                if r.apply_after_exit {
                    println!(
                        "Windows locks the running broom.exe: the verified binary is staged and replaces it as soon as this process exits."
                    );
                }
                println!("Restart Broom to use the new version (installed at {}).", r.installed_to);
            }
            0
        }
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "error": e}));
            } else {
                eprintln!("Update failed: {e}");
            }
            1
        }
    }
}

fn offer_json(o: &install::Offer) -> serde_json::Value {
    serde_json::json!({
        "key": o.app.key,
        "name": o.app.name,
        "category": o.app.category,
        "description": o.app.description,
        "homepage": o.app.homepage,
        "foss": o.app.foss,
        "manager": o.plan.as_ref().map(|p| p.manager),
        "command": o.plan.as_ref().map(|p| p.display()),
        "needs_admin": o.plan.as_ref().map(|p| p.needs_admin),
        "available": o.plan.is_some(),
        "reason": o.reason,
    })
}

fn cmd_install(app: Option<String>, yes: bool, json: bool) -> i32 {
    let offers = install::offered();
    let Some(q) = app else {
        if json {
            let v: Vec<serde_json::Value> = offers.iter().map(offer_json).collect();
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        } else {
            for o in &offers {
                let (how, cmd) = match &o.plan {
                    Some(p) => (p.manager.to_string(), p.display()),
                    None => ("-".to_string(), o.reason.clone()),
                };
                println!("{:<14} {:<26} {:<9} {}", o.app.key, util::ellipsize(&o.app.name, 25), how, util::ellipsize(&cmd, 70));
            }
            println!("\n{} apps for this platform. Preview one with `broom install KEY`; add --yes to install it.", offers.len());
        }
        return 0;
    };
    let Some(o) = install::find(&offers, &q) else {
        if json {
            println!("{}", serde_json::json!({"ok": false, "error": format!("unknown app '{q}'")}));
        } else {
            eprintln!("unknown app '{q}' - run `broom install` to see the catalog for this platform");
        }
        return 2;
    };
    if !yes {
        if json {
            println!("{}", serde_json::to_string_pretty(&offer_json(o)).unwrap_or_default());
        } else {
            println!("{}  ({}, {})", o.app.name, o.app.category, if o.app.foss { "open source" } else { "proprietary" });
            if !o.app.description.is_empty() {
                println!("{}", o.app.description);
            }
            if !o.app.homepage.is_empty() {
                println!("Homepage: {}", o.app.homepage);
            }
            match &o.plan {
                Some(p) => {
                    println!("Manager: {}", p.manager);
                    println!("Command: {}", p.display());
                    println!("{}", p.note);
                    println!("\nPreview only - no network yet. Add --yes to run this command.");
                }
                None => println!("Not available here: {}", o.reason),
            }
        }
        return 0;
    }
    let Some(plan) = &o.plan else {
        if json {
            println!("{}", serde_json::json!({"ok": false, "error": o.reason}));
        } else {
            eprintln!("{}: {}", o.app.name, o.reason);
        }
        return 2;
    };
    match install::run(plan) {
        Ok(msg) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "dry_run": bfs::dry(), "app": o.app.key, "manager": plan.manager, "command": plan.display(), "result": msg})
                );
            } else {
                println!("{msg}");
            }
            0
        }
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "app": o.app.key, "error": e}));
            } else {
                eprintln!("Install failed: {e}");
            }
            1
        }
    }
}

fn outdated_json(o: &updates::Outdated) -> serde_json::Value {
    serde_json::json!({
        "name": o.name,
        "id": o.id,
        "manager": o.manager,
        "installed": o.installed,
        "available": o.available,
    })
}

fn restore_item_json(it: &manifest::RestoreItem) -> serde_json::Value {
    serde_json::json!({
        "key": it.app.key,
        "name": it.app.name,
        "installed_as": it.app.installed_as,
        "status": it.status,
        "manager": it.plan.as_ref().map(|p| p.manager),
        "command": it.plan.as_ref().map(|p| p.display()),
        "needs_admin": it.plan.as_ref().map(|p| p.needs_admin),
        "reason": it.reason,
    })
}

fn cmd_tree(path: Option<std::path::PathBuf>, top: usize, json: bool) -> i32 {
    let root = path.unwrap_or_else(util::home);
    if !root.exists() {
        eprintln!("not found: {}", root.display());
        return 2;
    }
    let entries = tree::children(&root, top.max(1));
    let files = tree::largest_files(&root, 10);
    if json {
        let v = serde_json::json!({"path": root, "entries": entries, "largest_files": files});
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    println!("Disk tree: {}\n", root.display());
    for e in &entries {
        println!("{:>10}  {:<5} {}", util::fmt_size(e.bytes), if e.is_dir { "dir" } else { "file" }, e.name);
    }
    if entries.is_empty() {
        println!("(no readable entries)");
    }
    if !files.is_empty() {
        println!("\nBiggest files below this path:");
        for f in &files {
            println!("{:>10}  {}", util::fmt_size(f.bytes), f.path.display());
        }
    }
    println!("\nRead-only. In the TUI (Tools -> Disk tree) q moves a selected item to quarantine.");
    0
}

fn cmd_dupes(paths: Vec<std::path::PathBuf>, min_mb: u64, json: bool) -> i32 {
    let roots = if paths.is_empty() { dupes::default_roots() } else { paths };
    for r in &roots {
        if !r.exists() {
            eprintln!("not found: {}", r.display());
            return 2;
        }
    }
    let groups = dupes::find_duplicates(&roots, min_mb.saturating_mul(1 << 20));
    let wasted: u64 = groups.iter().map(|g| g.wasted()).sum();
    if json {
        let g: Vec<serde_json::Value> =
            groups.iter().map(|x| serde_json::json!({"size": x.size, "hash": x.hash, "wasted": x.wasted(), "files": x.files})).collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"groups": g, "wasted": wasted})).unwrap_or_default());
        return 0;
    }
    if groups.is_empty() {
        println!("no duplicate files found");
        return 0;
    }
    for g in &groups {
        println!(
            "{} each ({} copy/copies, {} reclaimable) · sha256 {}…",
            util::fmt_size(g.size),
            g.files.len(),
            util::fmt_size(g.wasted()),
            &g.hash[..12.min(g.hash.len())]
        );
        for (i, f) in g.files.iter().enumerate() {
            println!("  {} {}", if i == 0 { "keep " } else { "extra" }, f.display());
        }
    }
    println!(
        "\n{} group(s), {} reclaimable. Read-only: in the TUI (Tools -> Duplicates) extras go to quarantine.",
        groups.len(),
        util::fmt_size(wasted)
    );
    0
}

fn cmd_locks(paths: Vec<std::path::PathBuf>, json: bool) -> i32 {
    if paths.is_empty() {
        eprintln!("give one or more paths: broom locks <path>...");
        return 2;
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    let results: Vec<(std::path::PathBuf, Vec<locks::LockHolder>)> = paths
        .into_iter()
        .map(|p| {
            let abs = if p.is_absolute() { p } else { cwd.join(p) };
            let h = locks::who_locks(&abs);
            (abs, h)
        })
        .collect();
    if json {
        let v: Vec<serde_json::Value> =
            results.iter().map(|(p, h)| serde_json::json!({"path": p, "holders": h, "hint": locks::explain(p, h)})).collect();
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    for (p, h) in &results {
        println!("{}", p.display());
        if h.is_empty() {
            println!("  not locked");
        }
        for x in h {
            println!("  {:<9} {:<28} pid {}", x.kind, x.name, x.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".into()));
        }
        if let Some(hint) = locks::explain(p, h) {
            println!("  {hint}");
        }
    }
    0
}

fn cmd_manifest(action: ManifestCmd) -> i32 {
    match action {
        ManifestCmd::Export { out, json } => {
            let m = manifest::export();
            let target = out.unwrap_or_else(manifest::default_path);
            if let Err(e) = manifest::save(&m, &target) {
                eprintln!("{e}");
                return 1;
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&serde_json::json!({"path": target, "manifest": m})).unwrap_or_default());
            } else {
                println!("Exported {} catalog app(s) to {}", m.apps.len(), target.display());
                println!("Preview a restore on another PC with `broom manifest restore <file>`; add --yes to install.");
            }
            0
        }
        ManifestCmd::List { json } => {
            let p = manifest::default_path();
            let m = match manifest::load(&p) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("no manifest yet ({e}) - run `broom manifest export` first");
                    return 2;
                }
            };
            if json {
                println!("{}", serde_json::to_string_pretty(&m).unwrap_or_default());
            } else {
                println!("Manifest from {} on {} · {} app(s)", m.exported_at, m.platform, m.apps.len());
                for a in &m.apps {
                    println!("{:<16} {:<28} {}", a.key, util::ellipsize(&a.name, 27), a.installed_as);
                }
            }
            0
        }
        ManifestCmd::Restore { file, yes, json } => {
            let path = file.unwrap_or_else(manifest::default_path);
            let m = match manifest::load(&path) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let items = manifest::restore_preview(&m);
            if !yes {
                if json {
                    let v: Vec<serde_json::Value> = items.iter().map(restore_item_json).collect();
                    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                } else {
                    for it in &items {
                        match (&it.plan, it.status) {
                            (Some(p), _) => println!(
                                "{:<12} {:<28} {}  {}",
                                it.status,
                                util::ellipsize(&it.app.name, 27),
                                p.manager,
                                util::ellipsize(&p.display(), 80)
                            ),
                            (None, _) => println!("{:<12} {:<28} {}", it.status, util::ellipsize(&it.app.name, 27), it.reason),
                        }
                    }
                    println!(
                        "\n{} app(s): {} installable, {} already installed, {} unavailable",
                        items.len(),
                        items.iter().filter(|i| i.actionable()).count(),
                        items.iter().filter(|i| i.status == "already installed").count(),
                        items.iter().filter(|i| i.status == "unavailable").count()
                    );
                    println!("(preview only - add --yes to run the shown install commands)");
                }
                return 0;
            }
            let todo: Vec<&manifest::RestoreItem> = items.iter().filter(|i| i.actionable()).collect();
            let mut ok = 0usize;
            let mut failed: Vec<String> = Vec::new();
            for it in &todo {
                let plan = it.plan.as_ref().unwrap();
                if !json {
                    println!("Installing {} via {}...", it.app.name, plan.manager);
                }
                match install::run(plan) {
                    Ok(_) => ok += 1,
                    Err(e) => failed.push(format!("{}: {e}", it.app.name)),
                }
            }
            if json {
                let v = serde_json::json!({"ok": failed.is_empty(), "dry_run": bfs::dry(), "installed": ok, "failed": failed, "total": todo.len()});
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else if failed.is_empty() {
                println!("Done: {ok} app(s) installed or already handled");
            } else {
                eprintln!("Installed {ok}; failed: {}", failed.join(" / "));
            }
            if failed.is_empty() {
                0
            } else {
                1
            }
        }
    }
}

fn cmd_outdated(app: Option<String>, yes: bool, json: bool) -> i32 {
    let radar = updates::scan();
    let Some(q) = app else {
        if json {
            println!("{}", serde_json::to_string_pretty(&radar).unwrap_or_default());
        } else {
            for o in &radar.items {
                println!(
                    "{:<8} {:<28} {:<26} {} -> {}",
                    o.manager,
                    util::ellipsize(&o.name, 27),
                    util::ellipsize(&o.id, 25),
                    if o.installed.is_empty() { "?" } else { &o.installed },
                    o.available
                );
            }
            for n in &radar.notes {
                println!("note: {n}");
            }
            println!("\n{} outdated app(s) · source: {}", radar.items.len(), radar.source);
            println!("Preview one with `broom outdated ID`; add --yes to update it.");
        }
        return 0;
    };
    let Some(o) = updates::find(&radar, &q) else {
        if json {
            println!("{}", serde_json::json!({"ok": false, "error": format!("'{q}' is not listed as outdated")}));
        } else {
            eprintln!("'{q}' is not listed as outdated - run `broom outdated` to see the list");
        }
        return 2;
    };
    let offers = install::offered();
    let avail = |name: &str| offers.iter().any(|x| x.plan.as_ref().is_some_and(|p| p.manager == name));
    let plan = match updates::plan_for(o, install::platform(), &avail) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if !yes {
        if json {
            let mut v = outdated_json(o);
            v["command"] = serde_json::json!(plan.display());
            v["needs_admin"] = serde_json::json!(plan.needs_admin);
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        } else {
            println!("{} ({}) · {} -> {}", o.name, o.id, if o.installed.is_empty() { "?" } else { &o.installed }, o.available);
            println!("Manager: {}", plan.manager);
            println!("Command: {}", plan.display());
            println!("{}", plan.note);
            println!("\nPreview only - no network yet. Add --yes to run this command.");
        }
        return 0;
    }
    match install::run(&plan) {
        Ok(msg) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "dry_run": bfs::dry(), "app": o.id, "command": plan.display(), "result": msg})
                );
            } else {
                println!("{msg}");
            }
            0
        }
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "app": o.id, "error": e}));
            } else {
                eprintln!("Update failed: {e}");
            }
            1
        }
    }
}

fn cmd_boot(json: bool) -> i32 {
    let r = boot::analyze();
    if json {
        println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
        return 0;
    }
    println!("Boot time ({}) · startup: {} of {} enabled\n", r.source, r.startup_enabled, r.startup_total);
    for s in &r.samples {
        println!("{:<17} {:>6.1}s  {} {}", s.when, s.seconds, "█".repeat(((s.seconds / 60.0) * 20.0).clamp(1.0, 20.0) as usize), s.detail);
    }
    if let (Some(last), Some(avg)) = (r.last_secs, r.average_secs) {
        println!("Last {last:.1}s · average {avg:.1}s");
    }
    if !r.slowest.is_empty() {
        println!("\nSlowest boot units:");
        for s in &r.slowest {
            println!("{:>8.2}s  {}", s.seconds, s.unit);
        }
    }
    println!("\nOptimization ideas ({}):", r.suggestions.len());
    if r.suggestions.is_empty() {
        println!("  none - no startup or boot problems found");
    }
    for (i, s) in r.suggestions.iter().enumerate() {
        println!("  {}. [{}] {} ({})", i + 1, s.severity, s.title, s.area);
        println!("     {}", s.detail);
        println!("     -> {}", s.action);
    }
    let enabled: Vec<_> = r.startup.iter().filter(|s| s.enabled).collect();
    if !enabled.is_empty() {
        println!("\nEnabled autostart ({} of {}):", r.startup_enabled, r.startup_total);
        for a in enabled {
            let cat = if a.broken { "missing file".to_string() } else { a.category.clone() };
            println!("  {:<28} {:<14} {}  [{}]", a.name, cat, boot::short_command(&a.command, 60), a.source);
        }
        println!("Manage autostart in the TUI: Uninstall -> Startup (right arrow).");
    }
    for n in &r.notes {
        println!("note: {n}");
    }
    0
}

fn cmd_history(record: bool, json: bool) -> i32 {
    if record {
        return match history::record() {
            Ok(s) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
                } else {
                    println!(
                        "Snapshot saved: health {} / 100 · {} critical, {} warning(s), {} advice",
                        s.score, s.critical, s.warning, s.advice
                    );
                    println!("Data folder: {}", util::sub_dir("History").join(format!("doctor-{}.json", s.time_unix)).display());
                }
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let snaps = history::list();
    let now = chrono::Local::now().timestamp();
    let trend = history::trend_for(&snaps, 7, now);
    if json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({"snapshots": snaps, "trend": trend})).unwrap_or_default());
        return 0;
    }
    if snaps.is_empty() {
        println!("no snapshots yet - run `broom history --record` to save the first one");
        return 0;
    }
    for s in &snaps {
        let free: u64 = s.disks.iter().filter(|d| d.total > 1 << 30).map(|d| d.free).sum();
        println!(
            "{}  score {:>3}  · {} critical, {} warning(s), {} advice  · {} free",
            s.time,
            s.score,
            s.critical,
            s.warning,
            s.advice,
            util::fmt_size(free)
        );
    }
    if let Some(t) = &trend {
        println!("\nTrend: {}", t.summary());
        for w in &t.new_warnings {
            println!("+ {w}");
        }
        for w in &t.resolved_warnings {
            println!("- {w}");
        }
    } else {
        println!("\nSave another snapshot later to see the trend.");
    }
    0
}

fn cmd_net(save_baseline: bool, json: bool) -> i32 {
    let r = netdiag::diagnose();
    let mut saved = false;
    if save_baseline {
        match netdiag::save_baseline(&r) {
            Ok(_) => saved = true,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    if json {
        let mut v = serde_json::to_value(&r).unwrap_or_default();
        v["baseline_saved"] = serde_json::json!(saved);
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    println!("Network diagnosis · {}\n", r.time);
    for c in &r.checks {
        let tag = match c.ok {
            Some(true) => "ok",
            Some(false) => "!!",
            None => "--",
        };
        println!("[{tag:<2}] {:<18} {}", c.name, c.detail);
    }
    for n in &r.notes {
        println!("note: {n}");
    }
    let mut counts: std::collections::BTreeMap<String, (usize, usize)> = std::collections::BTreeMap::new();
    for c in &r.connections {
        let key = if c.process.is_empty() {
            if let Some(p) = c.pid {
                format!("pid {p}")
            } else {
                "unknown".into()
            }
        } else {
            c.process.clone()
        };
        let e = counts.entry(key).or_default();
        e.0 += 1;
        if c.state.eq_ignore_ascii_case("listen") {
            e.1 += 1;
        }
    }
    let mut list: Vec<(String, (usize, usize))> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    println!("\n{} open socket(s) in {} process(es):", r.connections.len(), list.len());
    for (name, (all, listening)) in list.iter().take(15) {
        println!("  {:<28} {:>3} total  {:>3} listening", util::ellipsize(name, 27), all, listening);
    }
    if !r.baseline_diff.is_empty() {
        println!("\nSince the saved baseline:");
        for d in &r.baseline_diff {
            println!("  {d}");
        }
    }
    if saved {
        println!("\nBaseline saved - run `broom net` again after a repair to compare.");
    }
    0
}

fn cmd_sessions(action: SessionCmd) -> i32 {
    match action {
        SessionCmd::List { json } => {
            let v = session::list();
            if json {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else if v.is_empty() {
                println!("no sessions recorded yet");
            } else {
                for s in &v {
                    let state = if s.rolled_back_at.is_some() { "rolled back" } else { "open" };
                    println!(
                        "{}  {:<11} {} tweak(s), {} registry set(s), {} quarantine set(s)",
                        s.id,
                        state,
                        s.tweaks.len(),
                        s.registry_sets.len(),
                        s.quarantine_sets.len()
                    );
                }
            }
            0
        }
        SessionCmd::Show { id, json } => {
            let list = session::list();
            match session::resolve(&list, &id) {
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
                Ok(s) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(s).unwrap_or_default());
                    } else {
                        println!("Session {} · started {}", s.id, s.started);
                        if let Some(t) = &s.rolled_back_at {
                            println!("Rolled back at {t}");
                        }
                        for t in &s.tweaks {
                            println!("  tweak            {}  ({})", t.name, t.id);
                        }
                        for r in &s.registry_sets {
                            println!("  registry backup  {r}");
                        }
                        for q in &s.quarantine_sets {
                            println!("  quarantine       {q}");
                        }
                        if s.is_empty() {
                            println!("  (no rollbackable change)");
                        }
                    }
                    0
                }
            }
        }
        SessionCmd::Rollback { id, yes, json } => {
            let list = session::list();
            let s = match session::resolve(&list, &id) {
                Ok(s) => s.clone(),
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            if !yes {
                let rep = match session::rollback(&s.id, true) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                };
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
                } else {
                    println!("Would roll back session {} ({} step(s)):", s.id, rep.steps.len());
                    for st in &rep.steps {
                        println!("  [{}] {} - {}", st.kind, st.label, st.detail);
                    }
                    println!("\nPreview only - add --yes to roll back.");
                }
                return 0;
            }
            match session::rollback(&s.id, bfs::dry()) {
                Ok(rep) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
                    } else {
                        for st in &rep.steps {
                            println!("  [{}] {}: {}", st.kind, if st.ok { "ok" } else { "FAILED" }, st.label);
                        }
                        if rep.ok {
                            println!("Session {} rolled back.", rep.id);
                        } else {
                            eprintln!("Rollback partial - check the failed steps above.");
                        }
                    }
                    if rep.ok {
                        0
                    } else {
                        1
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
    }
}

fn cmd_smart(record: bool, json: bool) -> i32 {
    if record {
        let snap = match smart::record_now() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        };
        let hist = smart::load_history();
        let trends = smart::build_trends(&hist, &snap.disks);
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"snapshot": snap, "trends": trends, "samples": hist.len()}))
                    .unwrap_or_default()
            );
        } else {
            println!("SMART sample stored ({} drive(s), {} sample(s) in history)", snap.disks.len(), hist.len());
            print_smart(&snap.disks, &trends);
        }
        return 0;
    }
    let disks = smart::collect();
    let hist = smart::load_history();
    let trends = smart::build_trends(&hist, &disks);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({"disks": disks, "trends": trends, "samples": hist.len()})).unwrap_or_default()
        );
    } else {
        print_smart(&disks, &trends);
        println!("\n{} stored sample(s). Add --record to append the current values.", hist.len());
    }
    0
}

fn print_smart(disks: &[smart::DiskMetrics], trends: &[smart::DiskTrend]) {
    for (i, t) in trends.iter().enumerate() {
        let d = disks.get(i);
        println!(
            "{}! {} · {} · {} · wear {} · temp {} · realloc {} · power-on {} h",
            if t.warnings.is_empty() { " " } else { "!" },
            t.model,
            d.map(|x| x.media.as_str()).unwrap_or(""),
            d.map(|x| x.health.as_str()).unwrap_or(""),
            t.wear_last.map(|w| format!("{w}%")).unwrap_or_else(|| "-".into()),
            t.temp_c.map(|c| format!("{c} °C")).unwrap_or_else(|| "-".into()),
            d.and_then(|x| x.reallocated).map(|r| r.to_string()).unwrap_or_else(|| "-".into()),
            d.and_then(|x| x.power_on_hours).map(|r| r.to_string()).unwrap_or_else(|| "-".into()),
        );
        for w in &t.warnings {
            println!("    warning: {w}");
        }
    }
    if trends.is_empty() {
        println!("no disk metrics available");
    }
}

fn cmd_settings(key: Option<String>, value: Option<String>, json: bool) -> i32 {
    let mut s = settings::load();
    match (key, value) {
        (None, None) => {
            if json {
                println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
            } else {
                for (k, desc) in settings::KEYS {
                    let on = settings::get(&s, k).unwrap_or(false);
                    println!("{}  {:<11} {}", if on { "[x]" } else { "[ ]" }, k, desc);
                }
                println!("     {:<11} {}  (one of: {})", "theme", s.theme, tui::theme::theme_keys().join(", "));
                println!("     {:<11} {}  (HTML report theme; one of: {})", "report", s.report_theme, tui::theme::theme_keys().join(", "));
                println!("\nSettings file: {}", settings::path().display());
            }
            0
        }
        (Some(k), Some(v)) if k.eq_ignore_ascii_case("theme") => {
            let Some(i) = tui::theme::theme_index(&v) else {
                eprintln!("unknown theme '{v}' (known: {})", tui::theme::theme_keys().join(", "));
                return 2;
            };
            let key = tui::theme::THEMES[i].key;
            if s.theme == key {
                if json {
                    println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
                } else {
                    println!("theme is already {key}");
                }
                return 0;
            }
            if bfs::dry() {
                if json {
                    println!("{}", serde_json::json!({"ok": true, "dry_run": true, "key": "theme", "would_be": key}));
                } else {
                    println!("Dry run: would set theme = {key}");
                }
                return 0;
            }
            if let Err(e) = settings::set_theme(&mut s, &v) {
                eprintln!("{e}");
                return 2;
            }
            match settings::save(&s) {
                Ok(()) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": true, "key": "theme", "value": key, "settings": s}));
                    } else {
                        println!("theme is now {key}");
                    }
                    0
                }
                Err(e) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": false, "error": e}));
                    } else {
                        eprintln!("Could not save settings: {e}");
                    }
                    1
                }
            }
        }
        (Some(k), Some(v)) if k.eq_ignore_ascii_case("report-theme") || k.eq_ignore_ascii_case("report_theme") => {
            let Some(i) = tui::theme::theme_index(&v) else {
                eprintln!("unknown theme '{v}' (known: {})", tui::theme::theme_keys().join(", "));
                return 2;
            };
            let key = tui::theme::THEMES[i].key;
            if s.report_theme == key {
                if json {
                    println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
                } else {
                    println!("report theme is already {key}");
                }
                return 0;
            }
            if bfs::dry() {
                if json {
                    println!("{}", serde_json::json!({"ok": true, "dry_run": true, "key": "report-theme", "would_be": key}));
                } else {
                    println!("Dry run: would set report theme = {key}");
                }
                return 0;
            }
            if let Err(e) = settings::set_report_theme(&mut s, &v) {
                eprintln!("{e}");
                return 2;
            }
            match settings::save(&s) {
                Ok(()) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": true, "key": "report-theme", "value": key, "settings": s}));
                    } else {
                        println!("report theme is now {key}");
                    }
                    0
                }
                Err(e) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": false, "error": e}));
                    } else {
                        eprintln!("Could not save settings: {e}");
                    }
                    1
                }
            }
        }
        (Some(k), Some(v)) => {
            let Some(on) = settings::parse_bool(&v) else {
                eprintln!("'{v}' is not a switch - use on or off");
                return 2;
            };
            let Some(old) = settings::get(&s, &k) else {
                eprintln!("unknown setting '{k}' (known: intro, animations, confetti, mouse, palette, theme, report-theme)");
                return 2;
            };
            if old == on {
                if json {
                    println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
                } else {
                    println!("{k} is already {}", if on { "on" } else { "off" });
                }
                return 0;
            }
            if bfs::dry() {
                if json {
                    println!("{}", serde_json::json!({"ok": true, "dry_run": true, "key": k, "would_be": on}));
                } else {
                    println!("Dry run: would set {k} = {}", if on { "on" } else { "off" });
                }
                return 0;
            }
            if let Err(e) = settings::set(&mut s, &k, on) {
                eprintln!("{e}");
                return 2;
            }
            match settings::save(&s) {
                Ok(()) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": true, "key": k, "value": on, "settings": s}));
                    } else {
                        println!("{k} is now {}", if on { "on" } else { "off" });
                        if k.eq_ignore_ascii_case("mouse") {
                            println!("Mouse capture changes on the next start of Broom.");
                        }
                    }
                    0
                }
                Err(e) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": false, "error": e}));
                    } else {
                        eprintln!("Could not save settings: {e}");
                    }
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: broom settings [KEY on|off] [--json]\n       broom settings theme NAME [--json]\n       broom settings report-theme NAME [--json]");
            2
        }
    }
}

fn cmd_version(json: bool) -> i32 {
    let info = serde_json::json!({
        "name": "broom",
        "version": util::VERSION,
        "os": util::sys::os_pretty(),
        "arch": util::native_arch(),
        "data_dir": util::data_dir().display().to_string(),
        "repository": "https://github.com/philppplik/broom",
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap_or_default());
    } else {
        println!("broom {} · {} · {}", util::VERSION, util::sys::os_pretty(), util::native_arch());
        println!("repository: https://github.com/philppplik/broom");
        println!("data folder: {}", util::data_dir().display());
    }
    0
}

fn cmd_plan(action: PlanCmd) -> i32 {
    match action {
        PlanCmd::List { json } => {
            let all = plan::list();
            if json {
                let v: Vec<serde_json::Value> = all.iter().map(|(n, p)| serde_json::json!({"name": n, "plan": p})).collect();
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for (name, p) in &all {
                    println!(
                        "{:<14} {}  [clean: {} · tweaks: {} · doctor: {} · freeup: {}]",
                        name,
                        util::ellipsize(&p.description, 70),
                        p.clean.as_deref().unwrap_or("-"),
                        p.tweaks.len(),
                        if p.doctor { "yes" } else { "no" },
                        if p.freeup { "yes" } else { "no" }
                    );
                }
                println!(
                    "\nPlans folder: {}\nPreview: `broom plan show weekly-care` · run: `broom plan run weekly-care --yes`",
                    plan::dir().display()
                );
            }
            0
        }
        PlanCmd::Show { name, json } => match plan::resolve(&name).and_then(|p| match plan::validate(&p) {
            Ok(()) => Ok(p),
            Err(e) => Err(e.join("; ")),
        }) {
            Err(e) => {
                eprintln!("{e}");
                2
            }
            Ok(p) => {
                let steps = plan::preview(&p);
                if json {
                    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"plan": p, "steps": steps})).unwrap_or_default());
                } else {
                    println!("Plan: {} · {}\n", p.name, p.description);
                    for s in &steps {
                        println!(
                            "[{}] {:<9} {}\n          {}",
                            if s.will_change { "change" } else { "read-only" },
                            s.section,
                            s.title,
                            s.detail
                        );
                    }
                    println!("\nPreview only. Run with `broom plan run {name} --yes` (dry run with --dry-run).");
                }
                0
            }
        },
        PlanCmd::Run { name, yes, json } => {
            let p = match plan::resolve(&name) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            if !yes {
                let steps = plan::preview(&p);
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({"dry_run": true, "plan": p, "steps": steps})).unwrap_or_default()
                    );
                } else {
                    println!("Plan: {} · {}\n", p.name, p.description);
                    for s in &steps {
                        println!(
                            "[{}] {:<9} {}\n          {}",
                            if s.will_change { "change" } else { "read-only" },
                            s.section,
                            s.title,
                            s.detail
                        );
                    }
                    println!("\n(preview only - add --yes to run this plan)");
                }
                return 0;
            }
            match plan::run(&p, bfs::dry()) {
                Ok(r) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                    } else {
                        for l in &r.lines {
                            println!("{l}");
                        }
                    }
                    if r.ok {
                        0
                    } else {
                        1
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
            }
        }
    }
}

fn cmd_timeline(json: bool) -> i32 {
    let events = timeline::build();
    if json {
        println!("{}", serde_json::to_string_pretty(&events).unwrap_or_default());
    } else {
        print!("{}", timeline::render_text(&events));
    }
    0
}

fn cmd_monitor(interval_ms: u64, once: bool, json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(&monitor::sample_json()).unwrap_or_default());
        return 0;
    }
    if once {
        let width = crossterm::terminal::size().map(|(w, _)| (w as usize).clamp(40, 200)).unwrap_or(100);
        println!("{}", monitor::render(&monitor::sample(), width));
        return 0;
    }
    match monitor::run(interval_ms.max(250), None) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("broom monitor: {e}");
            1
        }
    }
}

fn cmd_rules(action: RulesCmd) -> i32 {
    match action {
        RulesCmd::List { json } => {
            let r = rules::load();
            if json {
                println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
            } else {
                print!("{}", rules::render_text(&r));
                println!("\nRules file: {}", rules::path().display());
            }
            0
        }
        RulesCmd::Protect { path } => {
            let mut r = rules::load();
            match rules::add_protected(&mut r, &path) {
                Ok(p) => finish_rules(r, format!("protected path: {p}")),
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
            }
        }
        RulesCmd::Unprotect { path } => {
            let mut r = rules::load();
            match rules::remove_protected(&mut r, &path) {
                Some(p) => finish_rules(r, format!("removed protected path: {p}")),
                None => {
                    eprintln!("no protected path matches '{path}'");
                    2
                }
            }
        }
        RulesCmd::Age { path, days } => {
            let mut r = rules::load();
            match rules::add_age(&mut r, &path, days) {
                Ok(p) => finish_rules(r, format!("min-age rule: {p} · files older than {days} day(s) only")),
                Err(e) => {
                    eprintln!("{e}");
                    2
                }
            }
        }
        RulesCmd::NoAge { path } => {
            let mut r = rules::load();
            match rules::remove_age(&mut r, &path) {
                Some(p) => finish_rules(r, format!("removed min-age rule: {p}")),
                None => {
                    eprintln!("no min-age rule matches '{path}'");
                    2
                }
            }
        }
    }
}

fn finish_rules(r: rules::RuleSet, msg: String) -> i32 {
    if bfs::dry() {
        println!("Dry run: would save rules ({msg})");
        return 0;
    }
    match rules::save(&r) {
        Ok(()) => {
            println!("{msg}");
            println!("Saved. Rules can only exclude or restrict cleaning, never add deletions.");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_schedule(action: ScheduleCmd) -> i32 {
    match action {
        ScheduleCmd::Status { json } => {
            let s = schedule::status();
            if json {
                println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
            } else {
                println!("Scheduled care: {}", if s.installed { "installed" } else { "not installed" });
                if let Some(f) = &s.flavor {
                    println!("Plan: {f}");
                }
                println!("Platform: {}", s.platform);
                if !s.detail.is_empty() {
                    println!("{}", s.detail);
                }
                println!("\nScheduled care only analyzes and writes a report. It never deletes or changes anything.");
            }
            0
        }
        ScheduleCmd::Install { weekly_analyze, daily_analyze, json } => {
            let flavor = match (weekly_analyze, daily_analyze) {
                (true, false) => schedule::Flavor::WeeklyAnalyze,
                (false, true) => schedule::Flavor::DailyAnalyze,
                (false, false) => {
                    eprintln!("choose a schedule: --weekly-analyze or --daily-analyze");
                    return 2;
                }
                (true, true) => {
                    eprintln!("choose one: --weekly-analyze or --daily-analyze");
                    return 2;
                }
            };
            match schedule::install(flavor, bfs::dry()) {
                Ok(msg) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": true, "flavor": flavor.key(), "dry_run": bfs::dry(), "result": msg}));
                    } else {
                        println!("{msg}");
                    }
                    0
                }
                Err(e) => {
                    if json {
                        println!("{}", serde_json::json!({"ok": false, "error": e}));
                    } else {
                        eprintln!("{e}");
                    }
                    1
                }
            }
        }
        ScheduleCmd::Remove { json } => match schedule::remove(bfs::dry()) {
            Ok(msg) => {
                if json {
                    println!("{}", serde_json::json!({"ok": true, "dry_run": bfs::dry(), "result": msg}));
                } else {
                    println!("{msg}");
                }
                0
            }
            Err(e) => {
                if json {
                    println!("{}", serde_json::json!({"ok": false, "error": e}));
                } else {
                    eprintln!("{e}");
                }
                1
            }
        },
        ScheduleCmd::Run => match schedule::run_now() {
            Ok(msg) => {
                println!("{msg}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
    }
}

fn cmd_profile(action: ProfileCmd) -> i32 {
    match action {
        ProfileCmd::List { json } => {
            let ps = profile::system_profiles();
            if json {
                let v: Vec<serde_json::Value> = ps
                    .iter()
                    .map(|p| {
                        serde_json::json!({"key": p.key, "name": p.name, "description": p.description, "theme": p.theme, "clean": p.clean, "tweaks": p.tweaks})
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for p in &ps {
                    println!("{:<8} {:<10} {}  (theme {}, clean {})", p.key, p.name, p.description, p.theme, p.clean);
                }
                println!("\nPreview: `broom profile show gaming` · apply: `broom profile apply gaming --yes`");
            }
            0
        }
        ProfileCmd::Show { name, json } => {
            let Some(p) = profile::system_profiles().into_iter().find(|p| p.key.eq_ignore_ascii_case(&name)) else {
                eprintln!("unknown profile '{name}' (known: gaming, work, laptop)");
                return 2;
            };
            let lines = profile::preview_system(&p);
            if json {
                let v = serde_json::json!({"key": p.key, "name": p.name, "description": p.description, "theme": p.theme, "clean": p.clean, "tweaks": p.tweaks, "lines": lines});
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            } else {
                for l in lines {
                    println!("{l}");
                }
            }
            0
        }
        ProfileCmd::Apply { name, yes, json } => match profile::apply_system(&name, yes, bfs::dry()) {
            Ok(lines) => {
                if json {
                    let v = serde_json::json!({"ok": true, "dry_run": bfs::dry() || !yes, "profile": name, "lines": lines});
                    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                } else {
                    for l in &lines {
                        println!("{l}");
                    }
                    if !yes {
                        println!("\n(preview only - add --yes to apply this profile)");
                    }
                }
                0
            }
            Err(e) => {
                if json {
                    println!("{}", serde_json::json!({"ok": false, "error": e}));
                } else {
                    eprintln!("{e}");
                }
                2
            }
        },
        ProfileCmd::Export { out, json } => {
            let p = profile::export();
            match out {
                Some(path) => match profile::save(&p, &path) {
                    Ok(()) => {
                        println!("wrote portable profile to {}", path.display());
                        0
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        1
                    }
                },
                None => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&p).unwrap_or_default());
                    } else {
                        match profile::export_json() {
                            Ok(s) => println!("{s}"),
                            Err(e) => {
                                eprintln!("{e}");
                                return 1;
                            }
                        }
                    }
                    0
                }
            }
        }
        ProfileCmd::Import { file, apply, json } => match profile::import_file(&file, apply, bfs::dry()) {
            Ok(r) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                } else {
                    println!("Import: {}", file.display());
                    if r.settings_changed.is_empty() {
                        println!("Settings: no changes");
                    } else {
                        println!("Settings: {}", r.settings_changed.join(", "));
                    }
                    println!("Rules added: {}", r.rules_added);
                    println!("Tweaks known here: {} · unknown here: {}", r.tweaks_known.len(), r.tweaks_unknown.len());
                    for id in &r.tweaks_unknown {
                        println!("  unknown on this PC: {id}");
                    }
                    if apply && r.dry_run {
                        println!("\nDry run: nothing was changed.");
                    } else if !apply {
                        println!("\n(preview only - add --apply to import this profile)");
                    }
                }
                0
            }
            Err(e) => {
                eprintln!("{e}");
                2
            }
        },
    }
}

fn cmd_treemap(path: Option<std::path::PathBuf>, width: u16, height: u16, json: bool) -> i32 {
    let root = path.unwrap_or_else(util::home);
    if !root.exists() {
        eprintln!("not found: {}", root.display());
        return 2;
    }
    let entries = tree::children(&root, 200);
    if json {
        let v = serde_json::json!({"path": root, "entries": entries});
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return 0;
    }
    println!("Treemap: {}\n", root.display());
    for line in treemap::render(&entries, width.max(20), height.max(6)) {
        println!("{line}");
    }
    println!("\nRead-only. In the TUI (Tools -> Treemap) Enter zooms in and q moves the selected item to quarantine.");
    0
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
