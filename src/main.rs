//! Broom - clean, uninstall, tweak and diagnose your PC from one terminal UI.
//! https://github.com/philppplik/broom  ·  MIT

// Parts of the API are only used on some operating systems.
#![allow(dead_code)]

mod about;
mod backups;
mod clean;
mod doctor;
mod install;
mod quick;
mod report;
mod settings;
mod tui;
mod tweaks;
mod uninstall;
mod update;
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
            | Some(Command::Install { yes: false, .. })
            | Some(Command::Update { yes: false, .. })
            | Some(Command::Backups { action: BackupCmd::List { .. } })
            | Some(Command::Tweaks { action: None })
            | Some(Command::Tweaks { action: Some(TweakCmd::List { .. }) })
            | Some(Command::Tweaks { action: Some(TweakCmd::Export { .. }) })
            | Some(Command::Tweaks { action: Some(TweakCmd::Import { apply: false, .. }) })
            | Some(Command::Freeup { yes: false, .. })
            | Some(Command::Memory { free: false, .. })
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
        None => match tui::run(tab_index(cli.tab)) {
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
        Some(Command::Snapshot { tab, width, height, keys, svg, wait }) => {
            let buf = tui::snapshot(tab_index(tab), width, height, &keys, std::time::Duration::from_secs(wait));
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
        Some(Command::Report { out, json }) => cmd_report(out, json),
        Some(Command::Backups { action }) => cmd_backups(action),
        Some(Command::Settings { key, value, json }) => cmd_settings(key, value, json),
        Some(Command::Install { app, yes, json }) => cmd_install(app, yes, json),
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

fn cmd_report(out: Option<std::path::PathBuf>, json: bool) -> i32 {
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
                println!("\nSettings file: {}", settings::path().display());
            }
            0
        }
        (Some(k), Some(v)) => {
            let Some(on) = settings::parse_bool(&v) else {
                eprintln!("'{v}' is not a switch - use on or off");
                return 2;
            };
            let Some(old) = settings::get(&s, &k) else {
                eprintln!("unknown setting '{k}' (known: animations, confetti, mouse)");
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
            eprintln!("usage: broom settings [KEY on|off] [--json]");
            2
        }
    }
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
