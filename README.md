<div align="center">

<table align="center"><tr><td align="left"><pre>    ____                                    ||
   / __ )_________  ____  ____ ___          ||
  / __  / ___/ __ \/ __ \/ __ `__ \        /||\
 / /_/ / /  / /_/ / /_/ / / / / / /       //||\\   .
/_____/_/   \____/\____/_/ /_/ /_/       ///||\\\ .::</pre></td></tr></table>

### Clean · Free up · Applications · Tweak · Diagnose · Tools — one terminal UI for Windows, macOS and Linux.

Every change backed up. Undo that restores your exact previous settings. No telemetry, no ads, no account.

[![CI](https://github.com/philppplik/broom/actions/workflows/ci.yml/badge.svg)](https://github.com/philppplik/broom/actions/workflows/ci.yml)
[![CodeQL](https://github.com/philppplik/broom/actions/workflows/codeql.yml/badge.svg)](https://github.com/philppplik/broom/actions/workflows/codeql.yml)
[![Release](https://img.shields.io/github/v/release/philppplik/broom?sort=semver&color=3A96DD)](https://github.com/philppplik/broom/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/philppplik/broom/total?color=13A10E)](https://github.com/philppplik/broom/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-C19C00.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-x64%20%7C%20ARM64-881798)
![Rust](https://img.shields.io/badge/built%20with-Rust%20%2B%20Ratatui-B7410E)

[**Download**](#-download) · [Tour](#-a-quick-tour) · [Safety](#-safety-net) · [CLI](#-command-line) · [Developer](#-about-the-developer) · [Docs](#-documentation) · [FAQ](#-faq) · [Credits](#-credits) · [**Website**](https://philppplik.github.io/broom/)

<img src="docs/screenshots/home.svg" alt="Broom home screen" width="900">

</div>

---

## What's inside

| Module | What it does |
|---|---|
| **Free up** | **Quick Free Up** cleans the Quick-tier junk and releases reclaimable RAM in one key. **Memory** shows RAM use and the top memory consumers, and frees cached/standby memory without closing apps. Dry-run aware. |
| **Clean** | 40 Windows / 20 macOS / 17 Linux cleaning items: temp & update caches, Windows.old, WinSxS, browser & Electron app caches, GPU shader caches, package-manager caches, **stale build output in your projects**, Docker cache, registry leftovers. Read-only analysis first. |
| **Applications** | Every Win32, MSI and Store app (macOS: `.app` + Homebrew; Linux: deb/rpm/pacman/Flatpak/Snap) with **measured** sizes. Silent uninstall where it's safe with a **timeout** (never force-closes an uninstaller), a post-check, and the **vendor wizard** as fallback when the program is still installed. Then a **leftover hunt** with confidence levels. Leftovers go to **quarantine**, not oblivion. Plus a **startup manager** and an **Install** view: winutil's MIT app catalogue with winget/Homebrew/flatpak/apt, preview per entry and network only after your confirmation. |
| **Tweaks** | 118 Windows tweaks (71 from winutil's catalog incl. 9 optional Windows features + 47 of Broom's own for privacy, gaming, performance, Explorer, services, network, power), presets, **Debloat** for preinstalled apps, a **DNS manager** that benchmarks resolvers from your PC. macOS and Linux tweaks too. **Undo restores the exact previous value** (80 of 118 tweaks; the rest use their undo script or are marked as one-way). |
| **Doctor** | Knows your hardware (laptop vs. desktop, GPU vendor, SSD/HDD/NVMe, RAM speed vs. rating, battery wear, TPM, Secure Boot…) and checks ~40 things: blue screens, disk errors, driver problems, pending restarts, security gaps. A read-only **Security status** view shows Defender/AV state, signature age and last scan (Windows), Gatekeeper/XProtect (macOS) and firewall/ClamAV (Linux). Hardware-aware recommendations with one-key fixes, plus a **repair toolbox** (SFC, DISM, network & Windows Update reset, …). |
| **Backups** (`7`) | Tweak journal (undo any tweak), registry backups (re-import), quarantine (restore or purge) and the **Timeline** (sessions, plans, tweaks, backups, quarantine and doctor snapshots with rollback hints). The same quarantine sets can be managed from a terminal with `broom backups`. |
| **Tools** (`8`) | Twelve helpers, read-only unless you confirm an action: **Disk tree** (biggest folders and files), **Duplicates** (same size and SHA-256), **File locks** (which process holds a path; Windows Restart Manager), **Manifest** (export and restore installed catalog apps), **Updates** (outdated apps from winget/brew/flatpak/apt), **Boot** time, autostart load and **optimization advice** (startup scripts, optional apps, slow units), **History** (doctor score and disk trends), **Network** diagnosis with baseline diff, **Sessions** rollback for all changes of a Broom session, **Disk trend** (SMART wear and health history), **Treemap** (storage map as blocks) and **Plans** (Broom Plan care plans). Each tool also has a CLI subcommand with `--json`. |
| **Settings** (`9`) | Seven views (`←` `→`): **Settings**, **Overview**, **Developer**, **Credits**, **License**, **Rules** (protected paths and min-age rules) and **Profiles** (Gaming, Work, Laptop and portable profiles). **Settings** holds the switches (boot intro, animations, confetti, mouse, command palette) and the **theme picker** with ten looks: Slate, Midnight, Nord, Gruvbox, Solarized, Dracula, Matrix, Amber CRT, Sunset, Mono. The About views keep the header card (logo, version, platform, repository, data folder, credits, privacy). `o` opens the data folder. Same facts in `broom about [--json]` and `broom settings`. |
| **Desktop app** (`app/`) | Tauri 2 window with a live dashboard (CPU, RAM, battery, disks, network) and tabs for every Broom module: Clean, Applications, Tweaks, Doctor, Free up, Backups, all twelve Tools, Plans, Timeline, Rules, Schedule, Profiles, Report and Settings. Runs on Windows, macOS and Linux and shares the CLI/TUI engine via `src/lib.rs`. |
| **Games** (`broom game`) | Ten small ASCII games in the terminal: Dust snake, 2048, Tic-tac-toe, Minesweeper, Pong, Breakout, Simon, Dust whack, Flappy broom and Tidy boxes. `broom game` opens the hub, `broom game snake` starts one directly, `broom game --list [--json]` lists all. No network, no files, no system changes. |

## A quick tour

<table>
<tr>
<td width="50%"><b>Free up</b> — Quick Free Up: disk junk + RAM in one key<br><img src="docs/screenshots/freeup.svg" alt="Free up tab"></td>
<td width="50%"><b>Memory</b> — RAM use, top consumers, safe clean<br><img src="docs/screenshots/memory.svg" alt="Memory view"></td>
</tr>
<tr>
<td width="50%"><b>Clean</b> — analysis first, then sweep<br><img src="docs/screenshots/clean.svg" alt="Clean tab"></td>
<td width="50%"><b>Applications</b> — biggest first, silent where possible<br><img src="docs/screenshots/uninstall.svg" alt="Applications tab"></td>
</tr>
<tr>
<td><b>Tweaks</b> — presets, live state, exact undo<br><img src="docs/screenshots/tweaks.svg" alt="Tweaks tab"></td>
<td><b>DNS manager</b> — real queries, fastest wins<br><img src="docs/screenshots/dns.svg" alt="DNS benchmark"></td>
</tr>
<tr>
<td><b>Doctor</b> — health score and one-key fixes<br><img src="docs/screenshots/doctor.svg" alt="Doctor findings"></td>
<td><b>Repair toolbox</b><br><img src="docs/screenshots/repair.svg" alt="Repair actions"></td>
</tr>
<tr>
<td width="50%"><b>Boot intro</b> — 3-second start animation, any key skips<br><img src="docs/screenshots/intro.svg" alt="Boot intro"></td>
<td width="50%"><b>Settings</b> — preferences, 10 themes, About views<br><img src="docs/screenshots/about.svg" alt="Settings tab"></td>
</tr>
<tr>
<td colspan="2"><b>Games</b> — ten ASCII games with <code>broom game</code><br><img src="docs/screenshots/game.svg" alt="Broom games"></td>
</tr>
</table>

<sub>Screenshots are rendered from the real UI (`broom snapshot`). The program list uses demo data so no one's actual software is published.</sub>

## Download

| Platform | Get it |
|---|---|
| **Windows** x64 (Intel/AMD) | [`broom-windows-x64.zip`](https://github.com/philppplik/broom/releases/latest/download/broom-windows-x64.zip) |
| **Windows** ARM64 (Snapdragon / Copilot+ PCs) | [`broom-windows-arm64.zip`](https://github.com/philppplik/broom/releases/latest/download/broom-windows-arm64.zip) |
| **macOS** 11+ (Apple Silicon + Intel) | [`broom-macos-universal.dmg`](https://github.com/philppplik/broom/releases/latest/download/broom-macos-universal.dmg) |
| **Debian / Ubuntu / Mint** | `broom_*_amd64.deb` · `broom_*_arm64.deb` on the [release page](https://github.com/philppplik/broom/releases/latest) |
| **Fedora / RHEL / openSUSE** | `broom-*.x86_64.rpm` · `broom-*.aarch64.rpm` on the [release page](https://github.com/philppplik/broom/releases/latest) |
| **Any Linux** | [`broom-linux-x64.tar.gz`](https://github.com/philppplik/broom/releases/latest/download/broom-linux-x64.tar.gz) · [`broom-linux-arm64.tar.gz`](https://github.com/philppplik/broom/releases/latest/download/broom-linux-arm64.tar.gz) |

Every release has a `SHA256SUMS.txt`, and the release workflow attests every file with GitHub build
provenance. Releases are built by GitHub Actions from the tagged source. Check a download with
`sha256sum -c SHA256SUMS.txt` and `gh attestation verify <file> --repo philppplik/broom`.

### Updating

`broom update` asks GitHub for the latest release and compares versions (nothing is downloaded).
`broom update --yes` downloads the asset for your OS and architecture, checks its SHA-256 against the
published `SHA256SUMS.txt`, verifies the build provenance with `gh attestation verify` when the
GitHub CLI is installed and signed in, and only then replaces the running binary. A checksum or
attestation mismatch aborts before anything is extracted or replaced: the download is deleted and
the installed binary stays untouched. The provenance check is pinned to the release workflow
(`--signer-workflow philppplik/broom/.github/workflows/release.yml`). On Windows the running
`broom.exe` is locked; the verified binary is staged next to it and swapped in as soon as Broom
exits, so restart Broom after the update. Broom never updates itself in the background.

### One-line install

**Windows** (PowerShell) — installs to `%LOCALAPPDATA%\Programs\Broom`, adds a Start-menu entry and `broom` to your PATH:

```powershell
irm https://raw.githubusercontent.com/philppplik/broom/main/scripts/install.ps1 | iex
```

**macOS / Linux** — installs to `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/philppplik/broom/main/scripts/install.sh | sh
```

Both installers verify the SHA-256 checksum before installing anything.

<details>
<summary><b>Manual install details per OS</b></summary>

**Windows** — unzip anywhere and run `broom.exe`. It asks for administrator rights (needed for system-wide cleaning, registry and services). Run with `--no-elevate` to skip that.

**macOS** — open the DMG and drag **Broom.app** to Applications. Double-clicking it opens Terminal with Broom. Run *Install command-line tool* from the DMG to get `broom` in every terminal. The app isn't notarized yet, so the first time right-click → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Broom.app`.

**Debian/Ubuntu** — `sudo apt install ./broom_*_amd64.deb` · **Fedora** — `sudo dnf install ./broom-*.x86_64.rpm`

Use `sudo broom` for system-wide items (package caches, journal, system logs); without sudo Broom cleans your user data and skips the rest.

**From source** — `cargo install --git https://github.com/philppplik/broom` (Rust 1.85+).
</details>

### Desktop app (Tauri)

**Broom Desktop** (`app/`) wraps every Broom module in a native window for Windows, macOS and Linux — the same engine as the CLI and TUI, linked as a library (`src/lib.rs`). It needs only the OS webview (WebView2 on Windows 10/11, WebKit2GTK on Linux, WKWebView on macOS).

- **Dashboard**: live CPU, RAM, battery (level, status, health), uptime, disks, network, SMART, top processes, hardware and read-only security status.
- **Tabs like the TUI**: Overview, Monitor, Clean, Applications (programs, startup manager, install catalogue), Tweaks (catalog, presets, journal, DNS benchmark), Doctor (findings, fixes, repair toolbox), Free up (Quick Free Up and Memory), Backups (quarantine, registry, journal), Tools (all twelve, including Boot with optimization advice and Treemap), Plans, Timeline, Rules, Schedule, Profiles, Report (Markdown/HTML card) and Settings/About.
- **Remembers where you left off**: the last tab, the last tool, the dry-run switch, the window size and the maximized state are stored in the shared `settings.json` and restored on the next start.
- **Windows custom titlebar**: on Windows the app draws its own dark titlebar with the Broom mark and its own minimize, maximize/restore and close buttons; macOS and Linux keep the native titlebar.
- A global **Dry run** switch (`F2`), confirmation dialogs for every change and the shared `settings.json` with the ten themes.

**Install (downloads from the latest release):**

| Platform | Installer | Portable / packages |
|---|---|---|
| Windows x64 / ARM64 | [`broom-desktop-windows-x64-setup.exe`](https://github.com/philppplik/broom/releases/latest/download/broom-desktop-windows-x64-setup.exe) / [ARM64](https://github.com/philppplik/broom/releases/latest/download/broom-desktop-windows-arm64-setup.exe) | `broom-desktop-windows-*.zip` |
| macOS (Apple Silicon + Intel) | [`broom-desktop-macos-universal.dmg`](https://github.com/philppplik/broom/releases/latest/download/broom-desktop-macos-universal.dmg) | `broom-desktop-macos-universal.zip` / `.tar.gz` |
| Linux x64 / ARM64 | [`broom-desktop-linux-x64.AppImage`](https://github.com/philppplik/broom/releases/latest/download/broom-desktop-linux-x64.AppImage) / [ARM64](https://github.com/philppplik/broom/releases/latest/download/broom-desktop-linux-arm64.AppImage) | `.deb`, `.rpm`, portable `.tar.gz` |

Run the Windows `.exe` to install Broom with a Start-menu entry and uninstaller (it also installs the WebView2 runtime if missing). Open the macOS `.dmg` and drag **Broom** to Applications. On Linux make the AppImage executable (`chmod +x broom-desktop-linux-x64.AppImage` and run it) or install the `.deb`/`.rpm` with your package manager.

The desktop installers are not code-signed yet: Windows SmartScreen → **More info → Run anyway**; macOS right-click the app → **Open** the first time (or `xattr -dr com.apple.quarantine /Applications/Broom.app`). Linux builds use WebKit2GTK 4.1 (the `.deb`/`.rpm` declare it). All files are built by `.github/workflows/desktop.yml` with Tauri CLI bundling.

Build from source: `cargo build --release --manifest-path app/src-tauri/Cargo.toml --features custom-protocol`, or build installers with `cd app && npx @tauri-apps/cli@2 build` (add `--bundles nsis`, `--bundles dmg` or `--bundles appimage,deb,rpm` for your OS). On Debian/Ubuntu install `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf libxdo-dev libssl-dev rpm` first.

## Using it

```
broom                 open the TUI (starts with the 3-second boot intro)
broom --no-intro      skip the boot intro
broom --tab settings  open a specific tab (home, clean, applications, tweaks, doctor, freeup, backups, tools, settings; `uninstall`/`apps` alias applications, `about` alias settings)
broom --dry-run       nothing is changed, everything is reported
```

| Keys | |
|---|---|
| `1`–`9`, `Tab`, mouse click | switch tabs (8 = Tools, 9 = Settings) |
| `Esc` twice | cancel the running action of the current tab |
| `←` `→` | switch views inside a tab (Programs ↔ Startup ↔ Install, Tweaks ↔ Debloat ↔ DNS, Findings ↔ Repair ↔ Hardware ↔ Security…) |
| `↑` `↓` `PgUp` `PgDn`, mouse wheel | move |
| `Space` | tick / untick |
| `Enter` | the main action of the tab (analyze, apply, fix, restore…) |
| `/` | search (Applications, Tweaks) |
| `F2` | **dry-run mode** for everything |
| `?` | help · `q` quit |

### Boot intro

When the TUI starts, a 3-second bootscreen plays: an ASCII broom sweeps in and kicks up dust, the
Broom ASCII logo types in with the tagline and a boot progress bar, ASCII grain covers the screen,
then everything fades away and the TUI appears. Any key or mouse click skips it at once.
`broom --no-intro` skips it for one run; `broom settings intro off` disables it permanently. The
intro changes nothing on the system and needs no network.

### Tools tab

The Tools tab is a small workbench: the left list holds the twelve tools, the right side shows the
selected tool. `↑` `↓` picks a tool, `Enter` opens it, `Esc` goes back to the list. Each tool shows
its own keys in the footer hint and status line. Read-only tools measure and explain; destructive
steps (move duplicate/disk-tree items to quarantine, restore a manifest, run an update, roll back a
session) always show a confirmation first and respect dry run (`F2` / `--dry-run`). Details and
platform limits are in [docs/TOOLS.md](docs/TOOLS.md).

<img src="docs/screenshots/help.svg" alt="Help overlay" width="700">

### Games

`broom game` opens a hub with ten small ASCII games. Pick one with `↑` `↓` and `Enter`, or press
`1`–`9`/`0`. `broom game snake` starts a game directly. Inside a game, `r` restarts and `Esc` / `q`
returns to the hub; `Ctrl+C` quits. The games are deterministic, need no network and touch no files.

| | Game | Keys | Goal |
|---|---|---|---|
| 1 | **Dust snake** | Arrows / WASD | Eat dust, grow longer, avoid walls and yourself |
| 2 | **2048** | Arrows / WASD | Merge equal numbers up to 2048 |
| 3 | **Tic-tac-toe** | `1`–`9` | Beat Broom at three in a row |
| 4 | **Minesweeper** | Arrows, `Space`, `f` | Clear a 9×9 field with 10 mines; first field is always safe |
| 5 | **Pong** | `↑` / `↓` | First to 5 points against Broom's paddle |
| 6 | **Breakout** | `←` / `→` | Break every brick with three lives |
| 7 | **Simon** | `A S D F` / `1`–`4` | Repeat the pattern up to level 12 |
| 8 | **Dust whack** | `1`–`9` | Hit the mole 12 times before the timer ends |
| 9 | **Flappy broom** | `Space` / `↑` | Flap through the gaps |
| 10 | **Tidy boxes** | Arrows / WASD | Push both boxes onto the two dots |

`broom game --list` prints the catalog, `--json` gives it to scripts. `broom snapshot --game snake`
renders a game headless (used by CI and docs).

### Settings, themes & About

Tab `9` (**Settings**) holds everything: the seven views (`←` `→`) are **Settings**, **Overview**,
**Developer**, **Credits**, **License**, **Rules** and **Profiles**. In **Settings**, `Space` toggles a switch or cycles the
theme, `t` / `T` jump to the next / previous theme, `r` reloads the file. The four switches and
the theme are stored in `settings.json` in the data folder:

| Setting | Default | Effect |
|---|---|---|
| `intro` | on | 3-second boot intro when the TUI starts (any key skips it; `--no-intro` for one run) |
| `animations` | on | Animated ASCII broom and dust in the status line while a job runs |
| `confetti` | on | Short confetti burst after a clean or Quick Free Up that freed space |
| `mouse` | on | Mouse clicks and wheel in the TUI (applies on the next start) |
| `theme` | `slate` | Look of the TUI, boot intro and games: `slate`, `midnight`, `nord`, `gruvbox`, `solarized`, `dracula`, `matrix`, `amber`, `sunset`, `mono` |
| `palette` | on | `Ctrl+P` / `:` command palette for tabs, tools, tweaks, themes and actions |
| `report-theme` | `slate` | Theme of the HTML report card (`broom report --html [--theme NAME]`) |
| `dry_run` | off | Remembered dry-run state (set with `F2` in the TUI or the Dry run switch in the desktop app) |
| `tui_tab` | `0` | Last open TUI tab; `broom --tab NAME` overrides it for one start |
| `desktop_tab` | `overview` | Last open tab in the desktop app |
| `desktop_tool` | `tree` | Last open tool in the desktop Tools tab |
| `window_w`, `window_h` | `0`, `0` | Desktop window size in logical pixels, saved when the window closes (0 = default size) |
| `window_max` | `false` | Whether the desktop window was maximized when it closed |

`settings.json` is shared by the CLI, TUI and desktop app. `broom settings animations off` changes one value, `broom settings theme nord` changes the theme
(both dry-run aware); `broom settings --json` prints the current file. Settings only change the look
of the TUI - never what Broom does to the system.

## Safety net

Broom is aggressive about junk and conservative about everything else.

| Guard | How it works |
|---|---|
| **Analyze before delete** | Clean analyzes read-only on open. `F2` / `--dry-run` turns every module into a simulation. |
| **Restore point** | Created before cleaning and before applying tweaks (Windows, as admin; the 1-per-24h limit is lifted for that call). |
| **Registry export** | Every key Broom changes or deletes is exported to `.reg` first — re-import from the Backups tab. |
| **Exact undo** | Registry, service and settings tweaks journal the *actual* previous value (or "didn't exist"), so undo restores precisely what you had. Script-based tweaks use their undo script; the few one-way actions are flagged red before you confirm. |
| **Quarantine** | Uninstall leftovers are moved, not deleted. Restore with one key; purge when you're sure. Files you pick yourself in Tools → Disk tree or Duplicates can be restored into personal folders, but never into protected roots. |
| **Session rollback** | Every change is bundled into a session (`data_dir/Sessions`). `broom sessions rollback <id>` previews first and restores tweaks, registry backups and quarantine sets together. |
| **Read-only tools** | Disk tree, Duplicates, File locks, Boot, Network and Disk trend only read data. Manifest restore, Update radar and session rollback show the exact action and ask first; `--yes` is needed in the CLI. |
| **No link following** | Deletion never traverses junctions, symlinks or cloud placeholders (OneDrive "files on demand"). [Tested in CI](src/util/fs.rs). |
| **Protected places** | Documents, Downloads, Pictures, Music, Videos, OneDrive/iCloud/Dropbox and system roots are hard-blocked. Downloads is excluded even from Windows' own Disk Cleanup. |
| **Conservative "missing" test** | A registry entry is orphaned only if the drive exists, the parent folder is readable, and no `System32`↔`SysWOW64`/`SysArm32` or `Program Files`↔`(x86)`/`(Arm)` variant exists. |
| **Thread-safe dry run** | An analysis running in one tab can never turn a real job in another tab into a simulation, or vice versa. |
| **Memory cleaning** | Only cached/standby pages of background apps are trimmed. No process is killed; the foreground app, system processes and personal data stay. Linux needs `sudo`, Windows purges the standby list as admin. |
| **Verified updates** | `broom update --yes` accepts only tagged GitHub releases, checks the SHA-256 against `SHA256SUMS.txt`, verifies the build provenance attestation (pinned to the release workflow) when `gh` is signed in to github.com, and only then extracts and swaps the binary. Any verification failure aborts, deletes the download and leaves the installed binary untouched. On Windows the locked running `.exe` is replaced right after Broom exits. |
| **Uninstaller stays alive** | Broom waits for an uninstaller (5 min silent, 15 min wizard) and never force-closes it: a half-killed uninstall can break license deactivation and leave junk. After the exit it checks again whether the program is gone; if a silent uninstall did not finish, the Applications tab offers the vendor wizard (`w`). |
| **Installs only after you confirm** | `broom install` lists the catalogue offline. Nothing is downloaded before the confirmation dialog (TUI) or `--yes` (CLI). Broom never elevates itself for installs: winget/Homebrew/flatpak run as the current user; apt runs `sudo` visibly in the terminal. The exact command is shown before you confirm. |
| **Redacted reports** | `broom report` builds an issue-ready summary locally and removes your home folder, data folder path, user name and computer name (also inside log lines) before printing. Nothing is uploaded. |
| **Logs** | Everything is logged to the data folder (`%ProgramData%\Broom`, `~/Library/Application Support/Broom`, `~/.local/share/broom`). |

## Command line

Everything the TUI does is scriptable — great for scheduled maintenance and fleets.

```bash
broom clean --tier quick              # analysis only (read-only)
broom clean --tier deep --yes         # actually clean
broom clean --tier nuclear --json     # machine-readable
broom freeup                          # Quick Free Up analysis (disk + RAM, read-only)
broom freeup --yes                    # clean Quick-tier junk and free memory
broom memory                          # RAM use and top memory consumers
broom memory --free                   # release cached/standby memory now
broom memory --json                   # machine-readable RAM report
broom applications --measure --json   # inventory with real sizes (aliases: uninstall, apps)
broom tweaks list                     # ● applied  ○ not applied  ? unknown
broom tweaks apply ads-id-off game-dvr-off hags-on
broom tweaks undo hags-on
broom doctor --json > health.json
broom dns                             # benchmark public DNS from this machine
broom update                          # check for a newer release (no download)
broom update --yes                    # download, verify (SHA-256 + attestation) and install
broom settings                        # show intro, effects and mouse settings
broom settings confetti off           # change one setting (dry-run aware, --json for machines)
broom settings intro off              # skip the 3-second boot intro on every start
broom settings theme nord             # switch the look (10 themes, see `broom settings`)
broom game                            # terminal game hub with ten ASCII games
broom game snake                      # start one game directly
broom game --list                     # list all ten games (--json for scripts)
broom install                         # browse the app catalogue for this platform (offline)
broom install firefox                 # preview: description, manager, exact command (no network)
broom install firefox --yes           # run the shown install command (needs internet)
broom doctor --json                   # includes the read-only "security" status block
broom about                           # project, licenses, credits and developer details (--json for machines)
broom report                          # issue-ready markdown, home folder and host redacted
broom report --out report.md          # save the report to a file (--json for JSON)
broom backups list                    # quarantined leftover sets (--json for machines)
broom backups restore <set>           # put a set back in its original place
broom backups purge <set> --yes       # delete a set for good (without --yes: report only)
broom tweaks export --out my-profile.json   # export applied tweaks (or name ids)
broom tweaks import my-profile.json   # preview; add --apply to apply known tweaks
broom tree src --top 10               # disk tree: biggest folders and files (read-only, --json)
broom dupes src --min-mb 1            # duplicate files by size + SHA-256 (read-only, --json)
broom locks Cargo.toml                # which process holds a path? (read-only, --json)
broom manifest export                 # save installed catalog apps to data_dir/manifest.json
broom manifest restore                # preview a restore; add --yes to install
broom outdated                        # outdated apps from winget/brew/flatpak/apt (--json)
broom outdated firefox --yes          # run the shown update command
broom boot                            # boot times and autostart load (read-only, --json)
broom history --record                # save a doctor snapshot for trends
broom history                         # snapshots and trend (--json)
broom net                             # network diagnosis and connections per process (--json)
broom net --save-baseline             # save a baseline for before/after diffs
broom sessions list                   # Broom sessions (--json)
broom sessions rollback <id>          # preview; add --yes to roll back the whole session
broom smart                           # disk health trend (read-only, --json)
broom smart --record                  # append current values to the SMART history
broom treemap src --width 80          # storage map as blocks (read-only, --json)
broom plan list                       # built-in and own Broom Plans (--json)
broom plan show weekly-care           # preview every step (read-only, --json)
broom plan run disk-rescue --yes      # preview without --yes; runs clean, freeup, doctor
broom timeline                        # sessions, plans, tweaks, backups, doctor snapshots (--json)
broom monitor --once                  # live dashboard frame: CPU, RAM, disks, network, battery (--json)
broom rules list                      # protected paths and min-age rules (--json)
broom rules protect ~/Projects        # clean will never touch this path
broom schedule status                 # is scheduled read-only care installed? (--json)
broom schedule install --weekly-analyze
broom profile list                    # Gaming, Work, Laptop + portable profile (--json)
broom profile show gaming             # preview a built-in profile
broom report --html --theme nord      # self-contained HTML report card
broom version --json                  # version, OS, arch and data folder
```

## FAQ

<details><summary><b>Is it safe?</b></summary>

As safe as a deep cleaner can be — see the [safety net](#-safety-net). Aggressive items (old restore points, Windows.old, hibernation, COM registry…) are clearly marked red and never part of the Quick preset. Try `--dry-run` first.
</details>

<details><summary><b>Does freeing memory close my apps?</b></summary>

No. It asks the OS to move cached pages of background apps and the standby/file cache out of RAM. Windows frees memory automatically when an app needs it, so this mainly helps right after closing a heavy app or game. The foreground app, system processes and Broom itself are left alone. Run `broom memory --free --dry-run` to see what would happen.
</details>

<details><summary><b>Windows SmartScreen / my antivirus warns about broom.exe</b></summary>

Broom isn't Authenticode-signed yet (certificates are expensive for a free project). Tools that delete files and edit the registry also trip heuristics. Every release file carries a build provenance attestation and a SHA-256 checksum: verify with `gh attestation verify broom-windows-arm64.zip --repo philppplik/broom` and compare the hash with `SHA256SUMS.txt`, or build it yourself with `cargo build --release`.
</details>

<details><summary><b>Will I be logged out of websites?</b></summary>

No. Only cache folders are emptied. Cookies, passwords, history and extensions stay.
</details>

<details><summary><b>How do I undo a tweak?</b></summary>

Tweaks tab → select it → `u`. Or Backups → Tweak journal → `Enter`. Undo uses the value Broom recorded before applying it. If a tweak was applied by another tool, Broom falls back to the documented default.
</details>

<details><summary><b>An uninstall removed too much / a leftover was needed</b></summary>

Backups → Quarantine → select the set → `Enter`. Files go back to where they were. Registry keys can be re-imported from Backups → Registry backups.
</details>

<details><summary><b>What is quarantine - and why does it grow to several GB?</b></summary>

When Broom uninstalls a program it does not delete the leftovers it finds (install folder remnants,
app data folders, shortcuts). Files and folders are moved into `Quarantine/<date>-<label>` inside
the data folder, together with a `manifest.json` that records where each item came from. That is
why Backups → Quarantine can put everything back with one key. Broom never deletes quarantine sets
automatically - that safety net is the reason the folder can grow to several GB after uninstalling
large programs whose uninstallers left data behind. Check the sizes in Backups → Quarantine or with
`broom backups list`, restore what you still need, then delete sets for good with `d` in the view or
`broom backups purge <set> --yes` (use `--dry-run` to preview). The data folder is
`%ProgramData%\Broom`, `~/Library/Application Support/Broom` or `~/.local/share/broom` (or where
`BROOM_DATA_DIR` points).
</details>

<details><summary><b>Why does the Doctor say "Limited scan"?</b></summary>

Disk health (SMART), BitLocker, restore points and the Windows component store can only be read with administrator rights. Start Broom normally (it asks for elevation) instead of with `--no-elevate`.
</details>

<details><summary><b>Does it work on Snapdragon / ARM64?</b></summary>

Yes — Broom is developed on a Windows 11 ARM64 laptop and ships native ARM64 builds for Windows, macOS and Linux. CI tests on ARM64 Windows and Linux runners.
</details>

<details><summary><b>Does it phone home?</b></summary>

No. There is no telemetry and no background traffic. Network use only happens when you start it: the DNS benchmark (queries to the providers listed), `broom update` (release metadata, and with `--yes` the release files), `broom install APP --yes` (or a confirmed install in the TUI: winget/brew/flatpak/apt download the chosen package), `broom outdated` / Tools → Updates (asks the package managers for newer versions, and only downloads when you confirm an update or pass `--yes`), `broom manifest restore --yes` (installs the listed apps), and the package downloads Windows/winget make when you reinstall a removed Store app. `broom install` without an app or `--yes` is fully offline; the other Tools (disk tree, duplicates, file locks, boot, history, network, sessions, disk trend) make no network connections.
</details>

<details><summary><b>Where did the PowerShell version go?</b></summary>

Broom 1.x lives on in [`legacy/`](legacy/) and its [v1.0.0 release](https://github.com/philppplik/broom/releases/tag/v1.0.0). 2.0 is a rewrite in Rust with a real TUI and macOS/Linux support.
</details>

## Project layout

```
app/           Tauri 2 desktop app: `src-tauri/` (Rust backend over the broom library) and `ui/` (embedded HTML/CSS/JS)
src/
  lib.rs       library target exposing every module for the CLI and the desktop app
  clean/       cleaning catalog per OS + shared browser/app/developer items
  quick.rs     Quick Free Up: Quick-tier clean + RAM release
  install.rs   app catalogue (winutil applications.json) and install plans for winget/brew/flatpak/apt
  about.rs     developer facts (`broom about`, Settings tab -> About views)
  backups.rs   quarantine and backup folders (Backups tab + `broom backups`)
  report.rs    redacted support report (`broom report`)
  settings.rs  TUI preferences: boot intro, effects, mouse and theme (`broom settings`, tab 9)
  update.rs    update check + verified self-update (`broom update`)
  tree.rs      disk tree: folder sizes, largest files, quarantine pick
  dupes.rs     duplicate finder (size + SHA-256), quarantine extras
  hash.rs      pure streaming SHA-256 (FIPS test vectors)
  locks.rs     file lock finder (Windows Restart Manager, lsof/fuser parsers)
  manifest.rs  app manifest export, restore preview and restore
  updates.rs   update radar parsers + plans for winget/brew/flatpak/apt
  boot.rs      boot time and autostart analysis per OS
  history.rs   doctor snapshots, diffs and trend summaries
  netdiag.rs   network diagnosis, baseline save/load/compare
  smart.rs     disk health metrics (smartctl / Windows counters) and trends
  plan.rs      Broom Plan care plans: clean tier, tweaks, freeup, doctor (built-in + data_dir/Plans)
  timeline.rs  activity timeline across sessions, plans, tweaks, backups, quarantine and doctor snapshots
  rules.rs     protected paths and min-age rules consulted by every clean run (rules.json)
  schedule.rs  optional scheduled read-only analysis (Task Scheduler, systemd timers, launchd, cron)
  profile.rs   built-in Gaming/Work/Laptop profiles and portable profiles
  treemap.rs   storage treemap layout and renderer
  monitor.rs   live read-only dashboard snapshot (CPU, RAM, disks, network, processes, SMART)
  report_html.rs self-contained HTML report card in the TUI look
  palette.rs   command palette catalog and fuzzy search
  explain.rs   explain text for clean items, tweaks, doctor findings and tools
  session.rs   session bundle + rollback for tweaks, registry backups, quarantine
  uninstall/   programs, leftovers, quarantine, startup manager
  tweaks/      tweak engine + journal, catalogs, winutil interpreter, debloat, DNS, portable profiles
  doctor/      hardware facts, findings, repair actions per OS
  tui/         Ratatui app: tabs (incl. Free up and Settings), boot intro, 10 themes, jobs, modals, effects, headless snapshot/export
  game/        `broom game`: ten ASCII games and the terminal game hub
  web/         website (`index.html`, `design.html` design-system docs, `assets/` logo + favicons + `ds.css` + `components.css`, `tailwind.config.js`; live on GitHub Pages)
  util/        safe file system, registry with backups, RAM helpers, system facts
third_party/   embedded winutil data (MIT)
packaging/     macOS app bundle + DMG builder
scripts/       one-line installers
legacy/        Broom 1.x (PowerShell)
docs/          reference docs, screenshots and engineering notes
```

## Documentation

- [docs/ENGINEERING.md](docs/ENGINEERING.md) — how features were chosen, decision records, technical reference, update verification and its failure modes, settings/effects, test strategy and release engineering
- [docs/CLEAN.md](docs/CLEAN.md) — cleaning items, tiers and risks
- [docs/TWEAKS.md](docs/TWEAKS.md) — tweak catalog and undo classes
- [docs/DOCTOR.md](docs/DOCTOR.md) — health checks, read-only security status and repair actions
- [docs/TOOLS.md](docs/TOOLS.md) — the ten Tools, their CLI commands, data files and platform limits
- [Design system](https://philppplik.github.io/broom/design.html) ([`web/design.html`](web/design.html)) — color, spacing and type tokens in `assets/ds.css`, the Tailwind mapping in `web/tailwind.config.js`, and twelve components (Button, Card, Input, Modal, Toast, Navbar, Comparison table, Tabs, Badge, Toggle, Progress, Accordion) shown live in all ten themes

## About the developer

**Philipp Paulik** ([@philppplik](https://github.com/philppplik)) builds Broom in his spare time.

- **Education & work.** After his Abitur in 2024 he spent a year in social work at a primary school in Neunkirchen-Seelscheid. Since August 2025 he is doing an apprenticeship as *Mediengestalter Digital & Print* with a focus on crossmediale Gestaltung at YES Investmedia GmbH in Bonn, accompanied by the Heinrich-Hertz-Europakolleg.
- **How he works.** He connects classic UI/UX and media design with software development and applied AI. On GitHub he maintains more than 60 public repositories, almost all under the MIT licence — most of them small, lean tools for gaps in everyday work that he wanted to close himself.

The same text is in the program: `broom about`, `broom --tab settings` or the Settings tab (key `9`),
in the four About views (`←` `→`): **Overview** (about Broom, what it does, data folder and session
log), **Developer**, **Credits** (third-party notices and direct crate licenses) and **License**
(full MIT text). A header card shows version, platform, repository, data folder, credits count and
privacy. Scroll with `↑` `↓` / `PgUp` `PgDn`; `broom about --json` exposes the same facts, including
`third_party` and `crates`, for scripts. The CI renders every Settings/About view, boot-intro frames
and game screens headless with `broom snapshot`.

## Website

**Live:** [philppplik.github.io/broom](https://philppplik.github.io/broom/) — deployed from `main` by
`.github/workflows/pages.yml` whenever `web/` changes.

[`web/index.html`](web/index.html) is a self-contained one-pager in the TUI look: ASCII logo (left
aligned so the rows stay in column), animated broom sweep and ASCII grain, a typewriter line and a
boot bar in the hero that fills once to 100%. Each section has its own layout: the nine tabs move
through a scroll-guided horizontal carousel, the ten themes sit in a TUI-style deck with a palette
strip and a plain text list, downloads are three typographic OS columns, the CLI is two plain
command columns, safety is a numbered rule list and the footer is a balanced three-column grid.
There is no card box around everything, no eyebrow labels and no stats strip. The page follows the
same ten palettes as the app, has a minimal 6 px scrollbar and loads no external fonts, scripts or
images. `broom game` is left out on purpose: the games stay a discovery inside the terminal.
Open it directly in a browser or serve it with `python -m http.server` inside `web/`.

The page ships the broom signet as app icon and favicon (`web/assets/logo.svg` mark,
`app-icon.svg` / `favicon.svg` tile, `favicon.ico`, PNGs from 16 to 512 px, `apple-touch-icon.png`
and `site.webmanifest`). A **Compare** section puts Broom against four paid suites (IObit Advanced
SystemCare Pro, CCleaner Professional, AVG TuneUp, Wise Care 365 Pro): price per year, licence,
platforms, native ARM64 build and a feature checklist with yes / partial / no marks, built with the
comparison-table component of the design system. The design system itself lives in
`assets/ds.css` (tokens), `assets/components.css` (twelve components) and `web/tailwind.config.js`,
with a live documentation page at [`web/design.html`](web/design.html).

## Contributing

Bug reports, new cleaning items and tweaks are very welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## Credits

Broom stands on the shoulders of these projects — please star them:

- **[winutil](https://github.com/ChrisTitusTech/winutil)** by Chris Titus Tech (MIT) — Broom embeds its tweak, feature, debloat, DNS and install catalogs unmodified.
- **[Bulk Crap Uninstaller](https://github.com/BCUninstaller/Bulk-Crap-Uninstaller)** by Marcin Szeniak (Apache-2.0) and **[Prune](https://github.com/jimman0I/prune)** by jimman0I (MIT) — the uninstaller follows their approach to silent uninstalls, leftover detection and quarantine.
- **[Optimizer](https://github.com/hellzerg/optimizer)** (hellzerg), **[Sparkle](https://github.com/thedogecraft/sparkle)** (thedogecraft), **[ReviOS Playbook](https://github.com/meetrevision/playbook)** (Revision), **[Slate](https://github.com/QuiteAFancyEmerald/Slate-Desktop-for-Windows-11)** (QuiteAFancyEmerald) and **[MangoDisk](https://github.com/harry0703/MangoDisk)** (harry0703) — their feature sets inspired Broom's own tweaks, DNS benchmark, repair tools, memory cleanup and developer cleanup. These are GPL/CC-BY-SA, so no code was copied.

Details in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## License

[MIT](LICENSE) © 2026 Philipp Paulik

<sub>Broom is provided as is, without warranty. It deletes things — that's the point. Read what an item does before you tick it.</sub>
