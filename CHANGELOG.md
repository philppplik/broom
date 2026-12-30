# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- **Developer & project info**: `broom about [--json]` and an "About the developer" block in Backups → About & credits, with education, work and approach as given by the author.
- **Verified self-update**: `broom update [--yes] [--json]` checks the latest GitHub release and compares versions; with `--yes` it downloads the asset for the current OS/architecture, verifies SHA-256 against the published `SHA256SUMS.txt`, verifies the build provenance attestation with `gh attestation verify` when the GitHub CLI is installed and signed in, then swaps the binary. A mismatch aborts before any change. No background checks, no new dependencies (SHA-256 is built in).
- **Redacted support report**: `broom report [--out FILE] [--json]` builds an issue-ready markdown or JSON summary from a doctor scan and removes home folder, user name and host name before output.
- **Quarantine management in the CLI**: `broom backups list [--json]`, `broom backups restore <set>` and `broom backups purge <set> [--yes]` (exact name or unique prefix). The Backups tab now uses the same shared module and the link-safe purge helper.
- **Portable tweak profiles**: `broom tweaks export [ids...] [--out FILE]` writes a versioned JSON profile of selected or applied tweaks; `broom tweaks import FILE [--apply]` validates it, reports unknown ids and applies only tweaks known on this machine.
- **Build provenance attestations** for all release files (`actions/attest-build-provenance`, pinned) and release notes that explain checksum and attestation verification.
- **Engineering documentation** in `docs/ENGINEERING.md`: potential-finder method and scoring, decision records, technical reference, security limits, test strategy and release engineering.
- Tests for About, update version/hash/checksum/asset/swap logic, report redaction and rendering, quarantine listing/restore/purge, tweak profiles, failed-undo journal safety and the sysctl key helper.

### Changed
- Backups folder listing and label formatting moved from the TUI into `src/backups.rs` and are shared with the CLI.
- CI smoke tests now cover `about`, `report`, `backups list`, `tweaks export`/`import` and the About view snapshot (all offline).
- README documents updates, verification, the new commands, the developer section and the engineering docs.

### Fixed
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

[Unreleased]: https://github.com/philppplik/broom/compare/v2.2.0...HEAD
[2.2.0]: https://github.com/philppplik/broom/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/philppplik/broom/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/philppplik/broom/compare/v1.0.0...v2.0.0
[1.0.0]: https://github.com/philppplik/broom/releases/tag/v1.0.0
