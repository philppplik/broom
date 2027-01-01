# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [3.7.1] - 2027-01-02

### Added
- **Remembered preferences on every Broom surface.** The shared `settings.json` (CLI, TUI and desktop app) now stores `dry_run`, `desktop_tab`, `desktop_tool`, `tui_tab`, `window_w`, `window_h` and `window_max` next to the existing theme and effect switches. Missing or invalid values fall back to safe defaults (`dry_run: false`, `desktop_tab: "overview"`, `desktop_tool: "tree"`, `tui_tab: 0`, `window_w: 0`, `window_h: 0`, `window_max: false`).
  - **TUI**: applies the saved `dry_run` on start, `F2` saves the new dry-run state, and switching tabs stores the tab index in `tui_tab`. `broom --tab NAME` overrides the saved tab for one start; without `--tab` the last TUI tab opens.
  - **Desktop app**: restores the last tab, the last tool in the Tools tab, the dry-run switch, the window size (when at least 980 × 640 logical pixels) and the maximized state. Tab and tool changes, the dry-run switch and the window size/maximized state on close are saved through the `ui_remember` action and `set_dry_run` in `app/src-tauri/src/main.rs`.
- **Custom Windows titlebar for Broom Desktop.** On Windows the `main` and `setup` windows drop the native frame (`set_decorations(false)`) and draw an app-native titlebar with the Broom logo and own minimize, maximize/restore and close buttons (`index.html`, `setup.html`, `app.js`, `setup.js`, `app.css`, `setup.css`). Dragging uses `data-tauri-drag-region`; the window control permissions are in `app/src-tauri/capabilities/default.json`. macOS and Linux keep their native titlebar (`custom_titlebar` is false there).

### Fixed
- **Windows installer pages were blank or cropped.** `broom-ui.nsh` and `broom-unui.nsh` read the window rectangle with a broken `System::Call` buffer (`RECT` fields now use `@r0` with `*$0(i.r1, i.r2, i.r3, i.r4)`), so the page width was 0 and the wizard showed an empty body. The layout, DPI-scaled hero logo (`LoadImage` reads the correct handle and bitmap size), label heights on the welcome, options, progress, finish and uninstall pages, and the window chrome layout were repaired. Checkbox captions on the dark pages now use coloured labels beside the box (themed Windows 11 checkboxes ignored custom colours) and `&` in "Apps & features" renders correctly.
- **Windows GNU builds crashed with `Entry Point Not Found: TaskDialogIndirect`.** The GNU `windres` shim does not write the Common-Controls 6 manifest into the resource object, so a GNU-built `broom-desktop.exe` loaded the old `comctl32` without `TaskDialogIndirect`. MSVC release builds (all CI installers) embed the manifest through `tauri-build`. For GNU builds, `app/src-tauri/build.rs` writes `broom-desktop.exe.manifest` next to the executable and the NSIS installer and portable zip now ship that manifest beside the exe (`app/src-tauri/nsis/broom-desktop.exe.manifest`); the uninstaller removes it again. Installed GNU builds and portable copies start without the entry-point error.
- **Installer "What's new" text** on the update welcome page now lists the 3.7.1 changes.

### Changed
- **Navigation without numbering.** Removed all zero-padded indices from the desktop sidebar, Tools list, Setup wizard steps and their CSS rules (`app.js`, `tools.js`, `setup.js`, `app.css`, `setup.css`).
- **No one-sided border accents.** Removed the active-nav left bar, severity left borders on findings/error cards, toast left border, Settings/Setup step left border, inline row underlines and the Setup help-link underline (`app.css`, `setup.css`, `views2.js`).
- **README** documents the persisted settings keys, the Windows custom titlebar and the restored state behavior.
- Version 3.7.1 in the CLI, desktop app and installers.

## [3.7.0] - 2026-12-31

### Added
- **Custom installers per OS for Broom Desktop:**
  - **Windows**: custom NSIS template (`app/src-tauri/nsis/`) in the **Broom One** design — dark hero welcome, install folder and shortcut/PATH options, progress with phases, update mode with "What's new", error panel and uninstaller with a keep-data toggle.
  - **macOS**: DMG in the **Drag to Applications** design — new dark background artwork (`app/src-tauri/dmg/background.png`, 660×420, plus `@2x`) with Broom and Applications positions for the Tauri DMG bundler.
  - **Linux**: **Breeze Dark Wizard** setup window (`app/ui/setup.*`, `app/src-tauri/src/setup.rs`) that opens on first start from an AppImage or with `broom-desktop --setup`; it creates the app menu entry, icon, optional `broom` command and desktop shortcut, checks for updates with SHA-256 verification and can uninstall while keeping your data.
- **Desktop app:** live Task-Manager style charts on Overview and Monitor (CPU, memory, per-process list), shape-matching skeleton loaders while loading, Lucide icon set (iconify.design) in the sidebar and Tools list, responsive tables that turn into labelled cards on narrow widths, squarified treemap, and fixes for the Boot and Network tools.
- **Website**: Broom Desktop download button with icon in the hero (below the terminal mock-up, follows your OS), per-OS GUI download buttons in the Download section and a desktop download strip.

### Fixed
- **Desktop app `Cannot set properties of null (setting 'onclick')`**: views no longer bind handlers to elements that a tab switch or re-render removed while a request was in flight. Also fixed the Network baseline output, the Free up body being detached while loading, and the Clean tier / Tweaks category filters.
- **Desktop app:** removed the unused "live" pill from the top bar.

### Changed
- Version 3.7.0 in CLI and desktop app.

## [3.6.0] - 2026-12-31

### Added
- **Installers for Broom Desktop** (built with Tauri CLI bundling in `.github/workflows/desktop.yml`):
  - **Windows**: NSIS setup `.exe` for x64 and ARM64 (`broom-desktop-windows-x64-setup.exe`, `broom-desktop-windows-arm64-setup.exe`) with Start-menu entry, uninstaller and WebView2 bootstrapper when the runtime is missing. The portable `.zip` stays available.
  - **macOS**: universal `.dmg` (`broom-desktop-macos-universal.dmg`) plus zipped `Broom.app` and portable `.tar.gz`.
  - **Linux**: AppImage (`broom-desktop-linux-x64.AppImage`, `broom-desktop-linux-arm64.AppImage`), `.deb` and `.rpm` for x64 and ARM64, plus the portable `.tar.gz`.
  - Stable release asset names, Tauri bundle metadata (publisher, copyright, homepage, MIT licence) and a regenerated `icon.ico` with 16–256 px sizes for installer icons.
- Release download table, README desktop section and website download links now point to the installers. Installers are unsigned for now; Windows SmartScreen and macOS Gatekeeper need the usual “Run anyway” / right-click → Open confirmation.
- **Security red-team lab** (`.github/workflows/security.yml`, `scripts/security/redteam.py`): runs only in a throwaway cloud VM with a sandboxed HOME and data folder. It fuzzes CLI arguments and config files, tests symlink traps in clean, tampered quarantine manifests, report redaction / HTML escaping, shell-injection payloads in file names and desktop static checks.

### Fixed (found by the red-team pass)
- **Self-update archives**: extraction now validates the archive listing, rejects `..`/absolute paths, backslashes, control characters and duplicate binaries, extracts only the checked binary member on Linux/macOS, rejects zip-slip entries on Windows, and never returns or follows symlinks as the new binary.
- **Quarantine restore**: a tampered `manifest.json` could restore a symlink entry. Symlinks stored in a quarantine set are now rejected (quarantine never creates links itself).
- **Support report privacy**: a custom data folder (`BROOM_DATA_DIR`) outside the home folder was not redacted in Markdown/JSON reports. The data folder path is now replaced with `<data>` everywhere, including log lines and findings.
- **Desktop webview**: added a Content-Security-Policy (`default-src 'self'; connect-src ipc: http://ipc.localhost; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'`) instead of running without one.

### Changed
- Version 3.6.0 in CLI and desktop app.

## [3.5.0] - 2026-12-31

### Security
- **CodeQL alert `rust/hard-coded-cryptographic-value` fixed** (#1): the fade-out dither in the boot intro (`src/tui/intro.rs`) no longer passes a fixed value as a "salt" to the deterministic cell hash. The hash parameter is now `layer`, and the dither layer is derived from the current fade value (`fade.to_bits()`), so the pattern stays deterministic per frame and CodeQL no longer sees a hard-coded cryptographic value.

### Changed
- **Uninstall tab renamed to Applications** in the TUI and the desktop app, because it bundles Programs (uninstall), Startup and Install. Help, home quick actions, command palette, taglines, boot advice and hints now point to Applications → Startup.
- **CLI**: `broom applications` is the command for the installed-app inventory; `broom uninstall` and `broom apps` remain as aliases. `broom --tab applications` opens the tab; `--tab uninstall` and `--tab apps` still work. The desktop sidebar and heading say Applications.
- Version 3.5.0 in CLI and desktop app; docs, website and CI smoke tests updated.

## [3.4.0] - 2026-12-31

### Added
- **Broom Desktop (Tauri 2)** in `app/`: a native desktop app for Windows, macOS and Linux with an embedded UI (no dev server or extra runtime needed beyond the OS webview). It uses the new `broom` library target (`src/lib.rs`) so every module is shared with the CLI and TUI.
  - **Dashboard**: live CPU, RAM, battery (level, status, health), uptime, disk usage, network throughput, SMART lines, top memory processes, hardware summary and read-only security status, refreshed every 2 seconds.
  - **Monitor**: large live view with CPU/RAM sparklines, processes, disks, network and SMART.
  - **Tabs for everything in the CLI/TUI**: Overview, Monitor, Clean, Uninstall (programs with sizes and quiet uninstall + leftover quarantine, Startup manager, Install catalogue), Tweaks (catalog, presets, apply/undo, journal, DNS benchmark), Doctor (findings, fixes, repair toolbox, hardware, security), Free up (Quick Free Up and Memory), Backups (Quarantine restore/purge, registry backups, tweak journal), Tools (all twelve: Disk tree, Duplicates, File locks, Manifest, Update radar, Boot with optimization advice, History, Network, Sessions, Disk trend, Treemap, Plans), Plans, Timeline, Rules, Schedule, Profiles, Report (Markdown + HTML card), Settings/About (shared `settings.json`, ten themes, update check, data folder).
  - Global **Dry run** switch (F2), confirmation dialogs for every change, toasts and a boot splash; errors are shown inline.
- **Desktop workflow** (`.github/workflows/desktop.yml`): builds the desktop app in release mode on Windows x64/ARM64, Linux x64/ARM64 and macOS universal, packages zip/tar.gz/.app and uploads the files to the GitHub release for version tags. Windows needs WebView2 (present on Windows 10/11), Linux uses WebKit2GTK 4.1.

### Changed
- **Library target**: `src/lib.rs` exposes all Broom modules; `src/main.rs` is now the CLI shell over the `broom` library `broom::*`. Tests run once in the library target.
- **Release workflow**: download table lists the desktop packages too; `broom version` reports 3.4.0.

## [3.3.1] - 2026-12-31

### Fixed
- **Linux and macOS build of the live monitor**: `sysinfo` 0.40 returns a `Result` from `System::new_with_specifics`; `monitor::cpu_percent` now handles it instead of calling methods on the `Result`. This blocked the v3.3.0 release workflow on Linux; Windows was not affected.

## [3.3.0] - 2026-12-31

### Added
- **Boot optimization advice (`broom boot`, Tools → Boot)**: every autostart entry is now classified (script, chat, game launcher, cloud sync, media, browser, vendor updater, security, other) with a short hint and its source (registry, startup folder, launchd, XDG autostart, systemd user). The report adds ranked suggestions: broken entries pointing at missing files, logon scripts, optional apps at logon, many enabled entries (8+ and 15+), a last boot slower than the average, boot time rising over several samples, boots over 30 seconds, and concrete hints for slow systemd units (`NetworkManager-wait-online`, `snapd`, CUPS, Bluetooth, ModemManager, package maintenance, container runtimes, databases, any unit over five seconds). Each suggestion includes the action or exact command. `--json` gains `startup` and `suggestions`.
- **Twelve Tools**: the Tools tab now also has **Treemap** (`broom treemap [PATH] [--width N] [--height N] [--json]`) and **Plans** (preview and run Broom Plans). The Tools tab loads each tool lazily in its own background job, so one slow tool never blocks another.
- **Broom Plan** (`broom plan list|show NAME|run NAME [--yes] [--json]`): JSON care plans bundle a clean tier, tweaks, Quick Free Up and a doctor check. Built-ins `weekly-care` and `disk-rescue`; own plans live in `data_dir/Plans/`. Running previews every step first and needs `--yes` or a confirmation in the TUI.
- **Protected paths and clean rules** (`broom rules list|protect|unprotect|age|no-age`, `data_dir/rules.json`): clean never touches protected paths or anything below them, and min-age rules only clean files older than N days. Editable in Settings → Rules.
- **Scheduled care** (`broom schedule status|install|remove|run`): optional read-only weekly or daily analysis (Windows Task Scheduler, systemd timers, launchd or cron) that writes a report file and deletes nothing.
- **Profiles** (`broom profile list|show|apply KEY [--yes]|export|import FILE`): built-in Gaming, Work and Laptop profiles plus portable profiles that carry settings, theme and rules to another PC. Editable in Settings → Profiles.
- **Live monitor** (`broom monitor [--interval-ms N] [--once] [--json]`): read-only live view of CPU, RAM, disks, network throughput, top processes, battery and SMART values.
- **Command palette and Explain**: `Ctrl+P` or `:` opens a single field for tabs, tools, tweaks, themes and actions; `i` or `?` explains the selected item (purpose, risk, source, undo).
- **HTML report card**: `broom report --html [--theme NAME]` writes a self-contained report in the TUI look; `broom settings report-theme NAME` stores the default theme. Also `broom version [--json]` prints version, OS, architecture and data folder.
- **Activity timeline**: Backups → Timeline (and `broom timeline`) lists sessions, plans, tweaks, backups, quarantine and doctor snapshots with rollback hints.
- **Clean rules hook**: every clean run now consults protected paths and min-age rules before deleting anything.
- **Live website on GitHub Pages**: `.github/workflows/pages.yml` publishes `web/` to <https://philppplik.github.io/broom/> on every push to `main` that touches the site. It uses the official Pages actions, runs in the `github-pages` environment and needs no server or secrets.
- **Broom signet, app icon and favicons** in `web/assets/`: `logo.svg` (broom mark, transparent), `app-icon.svg` / `favicon.svg` (rounded tile), `favicon.ico` (16/32/48/64), PNGs from 16 to 512 px, `apple-touch-icon.png` and `site.webmanifest`. Linked from the website and the design-system docs page.
- **Broom design system**: `web/assets/ds.css` defines color, spacing (4 px scale), type, radius, shadow and motion tokens as CSS custom properties with the ten Broom palettes; `web/assets/components.css` ships twelve components (Button, Card, Input, Modal, Toast, Navbar, Comparison table, Tabs, Badge, Toggle, Progress, Accordion); `web/tailwind.config.js` maps the same tokens to Tailwind utilities.
- **Design-system docs page** at `web/design.html`: every token live (color swatches, spacing bars, type specimens) and all twelve components as working examples with a ten-theme switcher, snippets and interactive modal, toast and tabs demos.
- **Comparison table on the website**: new **Compare** section with Broom against IObit Advanced SystemCare Pro, CCleaner Professional, AVG TuneUp and Wise Care 365 Pro — price per year, free tier, licence, platforms, native ARM64 build and a feature checklist with yes / partial / no marks, plus a note that prices are approximate December 2026 list prices.

### Changed
- **Website redesign**: the page no longer puts every section in boxes. "What's inside" is a scroll-guided horizontal carousel (plain grid without JS or with reduced motion), themes sit in a TUI-style deck with a big name, palette strip and text list, downloads are three typographic OS columns, the CLI is two plain command columns, safety is a numbered rule list and the footer is a balanced three-column grid with a legal line.
- **Hero load bar**: the boot bar now sits in the hero, fills once from 0 to 100% on page load and stays full (32 cells, eased). The boot window keeps the ASCII broom, logo and tagline.
- **Cleaner page**: removed every eyebrow label, the stats strip (9 tabs / 10 themes / 10 games / 1 undo), boxed buttons and boxed swatches. A minimal 6 px scrollbar follows the active theme.
- **`broom game` is hidden from the website**: no tab, tagline or CLI mention. The games stay a discovery inside the terminal.
- **README website section** and engineering notes describe the live site, the new layout rules and the Pages workflow.

### Fixed
- **ASCII logo distortion on the website and in README**: the logo block inherited centered text, which centered every row separately and sheared the 5-line art. Website `pre` blocks are left aligned now; README wraps the logo in a left-aligned table cell (`<table align="center"><td align="left"><pre>`). All five rows are 54 columns wide and the broom art lines up with the logo like in the TUI.

## [3.2.0] - 2026-12-31

### Added
- **Settings tab (`9`)**: settings, themes and all About views in one tab (`←` `→`): **Settings**, **Overview**, **Developer**, **Credits**, **License**. Backups is back to its three views (Tweak journal, Registry backups, Quarantine); `--tab about` is an alias for `--tab settings`.
- **Ten themes**: Slate (default), Midnight, Nord, Gruvbox, Solarized, Dracula, Matrix, Amber CRT, Sunset and Mono. Pick one in Settings with `Space` or `t`/`T`, or with `broom settings theme nord`. The whole TUI, the boot intro and `broom game` follow the theme; stored as `theme` in `settings.json`.
- **`broom game`**: ten small ASCII games in the terminal — Dust snake, 2048, Tic-tac-toe, Minesweeper, Pong, Breakout, Simon, Dust whack, Flappy broom and Tidy boxes. `broom game` opens the hub, `broom game snake` starts one directly, `broom game --list [--json]` lists them. No network, no files, no system changes. `broom snapshot --game KEY [--ticks N]` renders a game headless.
- **Website one-pager** in `web/index.html`: the TUI look as a single HTML file with ASCII logo, broom sweep, ASCII grain, typewriter line, theme picker with the same ten palettes, game list and download links. No external assets.

### Fixed
- **Boot intro no longer aborts in Windows PowerShell**: queued console events (key releases, focus events from launching the command) skipped the intro immediately. Pending input is drained before the first frame and only a real key press or mouse click skips.

### Changed
- Help overlay, Home quick actions, README, screenshots and engineering notes updated for the Settings tab (with themes), the games and the site. CI checks the Settings tab, all four About views, themes, the game catalog and three game snapshots.

## [3.1.0] - 2026-12-31

### Added
- **Boot intro**: a 3-second terminal bootscreen when the TUI starts. An ASCII broom sweeps in and kicks up dust, the Broom ASCII logo types in with the tagline and a boot progress bar, ASCII grain covers the screen, then everything fades away and the TUI appears. Any key or mouse click skips it; `--no-intro` and `broom settings intro off` disable it. `broom snapshot --intro-frame N` renders one frame headless.
- **Settings key `intro`** (default on) in `broom settings`, next to `animations`, `confetti` and `mouse` (the switches moved to the Settings tab in 3.2.0).

### Changed
- **About tab (`9`) redesigned as four views** (`←` `→`): Overview, Developer, Credits and License. A header card shows logo, version, platform, repository, data folder, credits count and the privacy line at a glance. Overview lists what Broom does, Developer holds education and approach, Credits groups third-party notices and Rust crates, License shows the MIT text. `Esc` `Esc` resets the scroll or returns to Overview.
- About tab snapshots in CI cover all four views; the boot intro frames are snapshotted too.

## [3.0.2] - 2026-12-31

### Added
- **About tab (`9`)**: About Broom, the developer, third-party notices, direct Rust crate licenses and the MIT license moved out of Backups into their own tab. `o` opens the data folder; `broom --tab about` opens it directly.
- **Double Esc cancels the running action**: press `Esc` twice within about a second to abort the active job or state of the current tab (clean, free up, uninstall, tweaks, doctor, tools). A single `Esc` still leaves the Tools pane, closes a dialog or clears a search.

### Changed
- Backups has four views now: Tweak journal, Registry backups, Quarantine and Settings. Keys `1`–`9` switch tabs; Home quick actions and the help overlay list all nine tabs.

## [3.0.1] - 2026-12-31

### Fixed
- `broom report` redaction now works the same on Windows, macOS and Linux: home folder variants in both slash styles and the host name are matched case-insensitively, the user name is derived from either path separator, and the host name is removed before the user name so a host like `ALICE-PC` is not split. Fixes the report tests that failed on the Linux and macOS CI runners.

## [3.0.0] - 2026-12-31

### Added
- **Tools tab (`8`)** — a workbench with ten read-only helpers, each also available as a CLI subcommand with `--json`:
  - **Disk tree** (`broom tree [PATH] [--top N]`): biggest folders and files below a path, measured without following links. The TUI moves into folders (`Enter`), goes up (`Backspace`) and can move the selected item to quarantine (`q`, after confirmation).
  - **Duplicates** (`broom dupes [PATHS] [--min-mb N]`): files grouped by size and SHA-256 with a streaming pure-Rust SHA-256; extras can be marked and moved to quarantine in the TUI.
  - **File locks** (`broom locks PATH...`): which process keeps a path open. Windows uses the native Restart Manager, Linux/macOS use `lsof`/`fuser`; a hint names the likely fix.
  - **Manifest** (`broom manifest export|list|restore [--yes]`): exports installed catalog apps to `data_dir/manifest.json`, previews a restore on another PC and only runs install commands after confirmation or `--yes`.
  - **Update radar** (`broom outdated [APP] [--yes]`): outdated apps from winget / brew / flatpak / apt; shows the exact update command and asks before running it.
  - **Boot time** (`broom boot`): recent boot durations (Windows Diagnostics-Performance events, Linux `systemd-analyze`, macOS kernel boot time), slowest boot units and autostart load.
  - **History** (`broom history [--record]`): doctor snapshots stored under `data_dir/History/`, score and disk trends, new and resolved warnings; the TUI shows the trend between snapshots.
  - **Network** (`broom net [--save-baseline]`): gateway, gateway ping, DNS servers, DNS lookup, TCP internet check and open connections per process, with an optional saved baseline and before/after diff.
  - **Sessions** (`broom sessions list|show|rollback [--yes]`): every Broom session bundles its tweaks, registry backups and quarantine sets; rollback previews first and restores all of them together. CLI and TUI changes are recorded.
  - **Disk trend** (`broom smart [--record]`): SMART wear, temperature, reallocated sectors, media errors and power-on hours from `smartctl -j` (Linux/macOS) or `Get-StorageReliabilityCounter` (Windows), with a stored history and degradation warnings.
- **TUI redesign**: clear focus model (list ↔ pane, `Esc` returns), new Tools tab with tool list and detail pane, adaptive tab bar (compact numbers plus active name on narrow terminals), footer hints clipped cleanly, a short description of every tab in the status bar, a redesigned confirmation dialog (danger banner, button row, `Enter`/`Y` · `Esc`/`N`), an updated help overlay (keys `1`–`8`, tab overview) and tab descriptions everywhere.
- **Explicit quarantine restore**: files the user picks themselves (Tools → Disk tree / Duplicates) can be restored into personal folders, never into protected roots; normal cleanup leftovers keep the strict guard.
- **Session tracking** hooks in the tweak engine, registry backups and quarantine, with `data_dir/Sessions/<id>.json`.
- Engineering doc decisions D16–D18, data formats, CLI reference, safety properties and test rows; new [docs/TOOLS.md](docs/TOOLS.md).
- CI smoke tests for all ten new commands and their JSON shapes, plus Tools tab rendering and tool switching.

### Changed
- `Cargo.toml` version `3.0.0`; native Windows Restart Manager bindings via the existing `windows-sys` crate (feature `Win32_System_RestartManager`, no new dependency).
- Keys `1`–`8` switch tabs (Tools is tab 8); Home quick actions list all eight tabs.
- `broom history --record`, `broom smart --record` store data under `BROOM_DATA_DIR` when set.
- README documents the Tools tab, new keys, safety rules and CLI examples; SECURITY lists 3.0.x as supported.

## [2.3.0] - 2026-12-31

### Added
- **Doctor security status (read-only)**: Doctor has a fourth view, **Security**, and `broom doctor [--json]` now carries a `security` block. Windows reads Defender / registered antivirus state (real-time protection, signature age and update time, last quick/full scan) and firewall profiles from the existing batched query; macOS reports Gatekeeper (`spctl`), XProtect version and install date (`pkgutil`) and the application firewall; Linux reports the firewall (ufw, firewalld, nftables, iptables) and optional ClamAV (version, signature database age). Nothing is changed, repaired or downloaded.
- **Install catalog (winutil list)**: Uninstall → **Install** and `broom install [APP] [--yes] [--json]` browse winutil's MIT app catalogue (embedded `applications.json`, 236 apps) with package ids for winget (Windows), Homebrew (macOS) and flatpak/apt (Linux). A preview shows description, homepage, package manager, exact command and whether admin rights are needed. No network access before the confirmation dialog or `--yes`; `broom install` is never auto-elevated, winget/brew/flatpak run as the current user and apt runs `sudo` visibly in the terminal. Dry run only prints the command.
- **Stubborn uninstallers**: uninstall jobs now stop waiting after a timeout (5 minutes silent, 15 minutes wizard) and never kill a running uninstaller. After the process exits Broom checks again (up to 60 seconds) whether the program is gone. If a silent uninstall finishes with the program still installed and a vendor uninstaller is registered, the Uninstall tab offers the vendor wizard (`w`); a timeout reports that the uninstaller may still be open.
- **Developer & project info**: `broom about [--json]` and an "About the developer" block in Backups → About & credits, with education, work and approach as given by the author. The About view is now scrollable and also has **About Broom** (version, platform, license, repository, data/log paths), **Third-party notices**, the direct Rust crate licenses and the full MIT license text; `broom about --json` adds `description`, `platform`, `third_party` and `crates`.
- **Settings & effects**: Backups → Settings and `broom settings [KEY on|off] [--json]` toggle `animations`, `confetti` and `mouse`, saved in `data_dir/settings.json` (atomic write, defaults on missing/corrupt file, dry-run aware). While a job runs the status line shows an animated ASCII broom with dust; after a clean or Quick Free Up that freed space a deterministic ~1.8 s confetti burst plays over the body. Both are pure functions of the TUI tick (no extra thread, no new crate).
- **Offline update pipeline test**: the whole self-update runs against a local `file://` fake release (download, SHA-256 checksum, archive extraction, swap) plus failure cases: checksum mismatch, failed attestation, missing checksum entry, missing asset, archive without the binary, unsafe tag. Failure tests assert the old binary stays untouched, no staging files remain and attestation is not reached after a bad checksum.
- **Verified self-update**: `broom update [--yes] [--json]` checks the latest GitHub release and compares versions; with `--yes` it downloads the asset for the current OS/architecture, verifies SHA-256 against the published `SHA256SUMS.txt`, verifies the build provenance attestation with `gh attestation verify` when the GitHub CLI is installed and signed in, then swaps the binary. A mismatch aborts before any change. No background checks, no new dependencies (SHA-256 is built in).
- **Redacted support report**: `broom report [--out FILE] [--json]` builds an issue-ready markdown or JSON summary from a doctor scan and removes home folder, user name and host name before output.
- **Quarantine management in the CLI**: `broom backups list [--json]`, `broom backups restore <set>` and `broom backups purge <set> [--yes]` (exact name or unique prefix). The Backups tab now uses the same shared module and the link-safe purge helper.
- **Portable tweak profiles**: `broom tweaks export [ids...] [--out FILE]` writes a versioned JSON profile of selected or applied tweaks; `broom tweaks import FILE [--apply]` validates it, reports unknown ids and applies only tweaks known on this machine.
- **Build provenance attestations** for all release files (`actions/attest-build-provenance`, pinned) and release notes that explain checksum and attestation verification.
- **Engineering documentation** in `docs/ENGINEERING.md`: potential-finder method and scoring, decision records, technical reference, security limits, test strategy and release engineering.
- Tests for About, update version/hash/checksum/asset/swap logic, report redaction and rendering, quarantine listing/restore/purge, tweak profiles, failed-undo journal safety and the sysctl key helper.

### Changed
- Uninstall has three views now: Programs, Startup and Install. Doctor has four views: Findings, Repair, Hardware and Security.
- `broom doctor` (text and JSON), `broom report` (via the doctor scan) and the Doctor tab show the read-only security status; `broom doctor --json` adds `security` with the platform fields that exist.
- Backups folder listing and label formatting moved from the TUI into `src/backups.rs` and are shared with the CLI.
- Backups has five views now: Tweak journal, Registry backups, Quarantine, Settings, About & credits.
- `broom report` runs one `sanitize()` pass over the finished report, so the data folder path, OS strings, findings, machine fields and log lines are all redacted consistently (including case and slash variants on Windows/macOS).
- CI smoke tests now cover `about`, `report`, `backups list`, `settings` (read and write in a temp data dir), `tweaks export`/`import`, `install` (catalog list and preview, offline), the `security` block of `doctor --json`, the About, Settings, Install and Security view snapshots.
- README documents updates and their failure behavior, verification, the new commands, install catalog, security status, uninstaller timeout/wizard fallback, settings/effects, quarantine sizes, the expanded About view and the engineering docs.
- Tests for doctor security parsing (last scan selection, `pkgutil`, Gatekeeper firewall output, ClamAV version, signature age, Linux firewall decision, status rows), install catalog/plan matrices (winget incl. msstore source, brew cask/formula, flatpak preference, apt fallback, missing managers, cross-mapping keys), and uninstall timeouts (`wait_with_timeout`, `run_captured_timeout`, wizard fallback rules).

### Fixed
- Updater verification failure mode: a checksum mismatch or failed attestation now aborts before extraction or swap, deletes the temp download and leaves the installed binary untouched (covered by the new pipeline tests). The attestation check is pinned to the release workflow (`--signer-workflow`) and uses `gh auth status --hostname github.com`, so a signed-in user is not silently downgraded to "skipped". On Windows the locked running `broom.exe` is staged and swapped by a hidden helper after Broom exits instead of failing on rename.
- `broom report` no longer leaks the data folder path (or home/host variants in logs); the redaction test now covers data folder, log, finding and OS fields.
- Restoring a quarantine folder with a missing or damaged manifest no longer deletes the stored files; the folder stays for manual recovery.
- Undo no longer removes the journal entry when a restore operation fails; the snapshot stays for a retry and is removed only after a complete undo.
- The Linux sysctl writer replaces only the exact key in `/etc/sysctl.d/99-broom.conf`; keys sharing a prefix (for example `vm.swappiness_extra`) are no longer deleted.

## [2.2.0] - 2026-12-30

### Changed
- Terminal UI refresh: calmer palette, a clearer tab bar with a filled active tab, more spacing between sections, and columns that adapt to the terminal width and end long text with "…" instead of running into the next column. The Memory, DNS and Free up panels now show all their lines, the header shortens cleanly on narrow terminals, and list scrollbars sit inside the panel border.
- Refreshed README screenshots; the tour now also shows the Free up and Memory views.

## [2.1.0] - 2026-12-29

### Added
- **Free up tab** (`6`): **Quick Free Up** cleans the Quick-tier junk and releases reclaimable RAM in one key; the **Memory** view shows RAM use, the top memory consumers and frees cached/standby memory without closing apps.
- **RAM cleaning** (`src/util/mem.rs`): Windows trims working sets of background processes and purges the standby list (as admin); Linux drops the page cache via `/proc/sys/vm/drop_caches` (as root); macOS runs `purge`. The foreground app, system processes and Broom itself are never touched, no process is killed, and dry run only reports.
- CLI: `broom freeup [--yes] [--json]` (alias `quick`) and `broom memory [--free] [--json]` (aliases `mem`, `ram`).
- Doctor's high-memory finding now opens the Free up tab.
- CodeQL workflow for Rust and GitHub Actions; Dependabot now also watches Cargo dependencies.
- Tests for RAM helpers, Quick items, quarantine manifest safety, Unicode paths and `msiexec` command extraction.

### Fixed
- Dry run now covers the Backups tab too: restoring/purging quarantine, importing registry backups and undoing journal entries no longer change anything while dry run is on.
- Quarantine restore rejects manifest entries that leave the quarantine folder or point at protected/personal folders; the folder is kept for manual recovery if anything could not be restored.
- Cross-volume quarantine copies no longer follow symlinks/junctions.
- Windows registry parsing no longer panics or mis-slices on non-ASCII paths (`path_missing`, `exe_from_command`, MSI quiet-uninstall detection) and reads only the first 4 MiB of an uninstaller.
- macOS app removal passes the path as an `osascript` argument instead of pasting it into the script.
- Elevated relaunch quotes arguments correctly.
- Home quick actions now show the real tab numbers.
- Stale project build output uses the safe delete helper and tolerates a missing system clock.
- Tweaks view no longer creates a restore point while dry run is on.

### Security
- Updated `serde_json` to 1.0.157 (RUSTSEC-2026-0649, -0650, -0659) and `rustix` to 1.1.6 (RUSTSEC-2026-0486).

## [2.0.0] - 2026-10-04

Broom 2.0 is a rewrite in Rust with a real terminal UI and support for **Windows, macOS and Linux** (x64 and ARM64).

### Added
- **Terminal UI** (Ratatui): Home dashboard, tabs, sub-views, mouse support, search, help overlay, live progress,
  background jobs that never freeze the UI, global dry-run toggle (F2).
- **Clean**: 40 Windows items (all 1.x items plus font cache, stale project build output, Docker/Podman cache,
  AI download leftovers and more package managers), 20 macOS items (caches, logs, Xcode, simulators, Homebrew, Trash…),
  17 Linux items (thumbnails, journal, apt/dnf/pacman caches, orphans, old snaps, unused Flatpak runtimes…).
- **Uninstall**: Win32, MSI and Store apps; macOS `.app` bundles and Homebrew; Linux deb/rpm/pacman/Flatpak/Snap.
  Measured sizes, silent uninstall detection (MSI, Inno Setup, NSIS, Squirrel), leftover scan with confidence levels,
  quarantine with one-key restore, startup manager (Task-Manager-compatible on Windows, LaunchAgents, XDG autostart, systemd).
- **Tweaks**: tweak engine with a journal that restores the exact previous value; winutil's catalog embedded (71 tweaks
  and optional features, presets); 47 own Windows tweaks (privacy, gaming, performance, Explorer, services, network, power);
  22 macOS and 12 Linux tweaks; debloat for preinstalled Store apps with reinstall; DNS manager with real benchmark.
  Undo class (exact / script / none) shown everywhere, one-way changes flagged red.
- **Doctor**: hardware detection, ~40 checks per OS, health score, hardware-aware recommendations with one-key fixes,
  repair toolbox (SFC, DISM, network & Windows Update reset and more), JSON report export.
- **Backups** tab: undo tweaks, re-import registry backups, restore or purge quarantine, credits.
- **CLI**: `clean`, `uninstall`, `tweaks list/apply/undo`, `doctor`, `dns`, all with `--json` and `--dry-run`.
- Headless `snapshot` command that renders the real UI to text/SVG (used for tests and README screenshots).
- Packages: Windows zip (x64, ARM64), macOS universal DMG with Broom.app, Linux tar.gz/.deb/.rpm (x64, ARM64),
  one-line installers with checksum verification.
- CI on Windows x64/ARM64, Linux x64/ARM64 and macOS with unit tests for junction safety, quarantine and exact undo.

### Changed
- Broom 1.x (PowerShell) moved to `legacy/`.


## [1.0.0] - 2026-10-03

### Added
- Interactive TUI with ASCII logo, main menu, item picker, confirm screen, live progress and summary with a "biggest wins" chart.
- Modes: Quick Sweep (12 items), Deep Clean (28), Nuclear (36), Custom, Analyze (dry run).
- 36 cleaning items across system junk, updates & installers, browsers & apps and registry.
- Auto-detection of Electron / Chromium / WebView2 app caches.
- Restore point before every real run; `.reg` backup of every touched registry key; restore screen.
- Unattended mode: `-Mode`, `-Yes`, `-NoRestorePoint`.
- Native support for Windows 11 x64 and ARM64; WOW64-aware orphan detection.

[Unreleased]: https://github.com/philppplik/broom/compare/v3.7.1...HEAD
[3.7.1]: https://github.com/philppplik/broom/compare/v3.7.0...v3.7.1
[3.6.0]: https://github.com/philppplik/broom/compare/v3.5.0...v3.6.0
[3.5.0]: https://github.com/philppplik/broom/compare/v3.4.0...v3.5.0
[3.4.0]: https://github.com/philppplik/broom/compare/v3.3.1...v3.4.0
[3.3.1]: https://github.com/philppplik/broom/compare/v3.3.0...v3.3.1
[3.3.0]: https://github.com/philppplik/broom/compare/v3.2.0...v3.3.0
[3.2.0]: https://github.com/philppplik/broom/compare/v3.1.0...v3.2.0
[3.1.0]: https://github.com/philppplik/broom/compare/v3.0.2...v3.1.0
[3.0.2]: https://github.com/philppplik/broom/compare/v3.0.1...v3.0.2
[3.0.1]: https://github.com/philppplik/broom/compare/v3.0.0...v3.0.1
[3.0.0]: https://github.com/philppplik/broom/compare/v2.3.0...v3.0.0
[2.3.0]: https://github.com/philppplik/broom/compare/v2.2.0...v2.3.0
[2.2.0]: https://github.com/philppplik/broom/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/philppplik/broom/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/philppplik/broom/compare/v1.0.0...v2.0.0
[1.0.0]: https://github.com/philppplik/broom/releases/tag/v1.0.0
