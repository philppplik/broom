# Broom engineering notes

This document records **how features were found**, **why they were built this way**, **how they work
technically**, **how they are tested**, and **how a release is prepared**. It is the reference for
maintainers and reviewers. User documentation lives in [README.md](../README.md) and the other files
in `docs/`.

Last update: 2026-12-31 (branch `main`, Broom 3.6.0).

---

## 1. Method: the potential finder

### 1.1 Goal

Find gaps that are real for users, fit Broom's promise ("no telemetry, every change backed up, one
terminal UI for Windows, macOS and Linux"), and can be shipped without new third-party services or
dependencies. Every candidate had to become a **working, tested** part of the program - not a mock or
a hidden flag.

### 1.2 Process

1. **Inventory every surface.** TUI tabs (`src/tui/*`), CLI commands (`src/main.rs`), installers
   (`scripts/install.*`), release workflow (`.github/workflows/release.yml`), tests and docs
   (`README.md`, `docs/*`, `CHANGELOG.md`), error paths and data folder (`util::data_dir`).
2. **Ask what a user cannot do yet.** The questions were: How do I know my Broom is current? How do
   I report a problem without leaking my user name? Who made this tool? How do I manage leftovers
   from a terminal? How do I move a set of tweaks to a second PC?
3. **Score each candidate.** Five criteria, each 1-5: user value, fit with the safety promise,
   feasibility without new dependencies, testability without a live system or network, and
   cross-platform parity (Windows, macOS, Linux; x64 and ARM64).
4. **Cut weak ideas.** Anything that only looks good in a demo, needs a hosted backend, changes the
   system without an undo path, or cannot be tested without the network was rejected or deferred.
5. **Build, test, document.** Each accepted feature got its own module where practical, unit tests
   that run on every OS, a CLI/TUI entry point, a changelog line, README text and this document.

### 1.3 Candidates and scoring (1-5, higher is better)

| Candidate | Value | Safety fit | No new deps | Testable offline | Cross-platform | Decision |
|---|---|---|---|---|---|---|
| About & developer section | 4 | 5 | 5 | 5 | 5 | **Built** (D1) |
| Verified self-update (`broom update`) | 5 | 5 | 5 | 4 | 5 | **Built** (D2) |
| Redacted support report (`broom report`) | 4 | 5 | 5 | 4 | 5 | **Built** (D3) |
| Quarantine management CLI (`broom backups`) | 4 | 5 | 5 | 5 | 5 | **Built** (D4) |
| Portable tweak profiles (`broom tweaks export/import`) | 4 | 4 | 5 | 5 | 5 | **Built** (D5) |
| Fix failed-undo journal loss | 4 | 5 | 5 | 5 | 5 | **Fixed** (D6) |
| Fix sysctl prefix match deleting unrelated keys | 3 | 5 | 5 | 5 | 3 (Linux only) | **Fixed** (D7) |
| Settings for effects/mouse + animated broom + confetti (D9) | 3 | 5 | 5 | 5 | 5 | **Built** (D9) |
| About Broom + licenses + third-party notices in the About view (D10) | 4 | 5 | 5 | 5 | 5 | **Built** (D10) |
| Offline update pipeline test + fail-closed verification + Windows deferred swap (D11) | 5 | 5 | 5 | 5 | 5 | **Fixed/Built** (D11) |
| Report sanitize pass incl. data folder path (D12) | 4 | 5 | 5 | 5 | 5 | **Fixed** (D12) |
| Built-in virus scanner | 2 | 2 | 1 | 1 | 1 | Rejected: needs an engine, daily signatures and AV-level privileges, and duplicates Windows Defender / XProtect / ClamAV. See 1.5. |
| Curated software installer (winget/brew/flatpak catalog) | 4 | 3 | 5 | 3 | 4 | Deferred: technically feasible after the winutil "Install" idea, but needs network, catalog curation, preview/confirmation and admin elevation. See 1.5. |
| "Stubborn uninstaller" mode (timeouts, forced kills, retries) | 3 | 3 | 4 | 3 | 4 | Deferred: quiet uninstall + leftover hunt already exist; forced kills can lose user data. See 1.5. |
| Auto-update in the background on start | 3 | 2 | 5 | 2 | 5 | Rejected: unexpected network traffic and binary replacement without an explicit command contradict "no telemetry, no network except what the user starts". |
| Code signing with a commercial certificate | 5 | 5 | 2 | 1 | 2 | Deferred: no certificate for a free project. Build provenance attestations (D2) give verifiable origin without a paid certificate. |
| Built-in task scheduler for clean runs | 3 | 3 | 4 | 2 | 2 | Deferred: touches OS schedulers with different semantics per OS and is not reversible in one place. |
| GUI or tray app | 2 | 4 | 1 | 2 | 2 | Rejected: Broom is a terminal tool; a GUI adds a large UI stack. |
| Cloud sync for tweak profiles | 2 | 2 | 1 | 1 | 3 | Rejected: needs a service, adds accounts and data leaving the machine. A JSON file (D5) is enough. |

The two bug fixes (D6, D7) were found during the earlier code hunt and were fixed here because they
undermine the safety promise directly: a lost journal entry can make a tweak impossible to undo, and
a prefix match can delete an unrelated kernel setting.

### 1.5 Ideas validated and their outcome

- **Security / virus checking.** A built-in scanner is not sensible for Broom: a real engine needs
definitions that update daily, kernel/AV privileges and a large service footprint. The useful,
low-risk part is *status*: report Windows Defender/Security Center state (real-time protection,
signature age, last scan, firewall), macOS Gatekeeper/XProtect status and Linux firewall/ClamAV
presence as a read-only Doctor view. **Built in 2.3.0** (D13). A VirusTotal hash lookup is still
not built: it is only acceptable as an explicit command with the user's own API key (hashes leave
the machine; uploads would leak files).
- **Hard-to-remove programs.** Broom already chooses quiet switches per installer type, detects
whether the program is running and hunts leftovers into quarantine. A "stubborn" mode adds a
timeout, a post-check (`still_installed`) and a fallback to the vendor wizard, plus the existing
leftover cleanup for services/tasks/shortcuts. Force-killing uninstaller processes or deleting a
vendor uninstaller is unsafe and can break license deactivation, so that part is rejected.
**Built in 2.3.0** (D15) without any force-kill.
- **Software installer tab (winutil "Install").** Feasible with the system package manager:
`winget install --id <id> -e` (Windows), `brew install --cask` (macOS), `flatpak install` or the
distro package manager (Linux). The catalog is data (winutil's MIT-licensed app list embedded like
`tweaks.json`), the flow needs preview per item, explicit confirmation, network access only after
confirmation and no silent elevation. **Built in 2.3.0** (D14).
- **Quarantine growth.** Quarantine keeps leftovers until the user removes them (the safety net).
Nothing auto-deletes it; large sets come from uninstalling programs whose uninstaller left data
folders behind. `broom backups list` and Backups -> Quarantine show counts and sizes, `purge`
(with `--yes`) frees the space with the link-safe deletion. Documented in the README FAQ.

### 1.4 Definition of done (used for all five features)

- Entry point in the CLI (and where it fits, in the TUI).
- Respects dry run (`--dry-run` / F2) and needs no admin rights for read-only use.
- No network unless the user runs the command; no new crate dependencies.
- Unit tests with deterministic inputs; no test touches the real registry, network or user data.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D clippy::correctness -D clippy::suspicious`
  and `cargo test -- --test-threads=1` pass; cross-check with
  `cargo check --target x86_64-unknown-linux-gnu` and `--target aarch64-apple-darwin`.
- `CHANGELOG.md` entry, README text, reference in this document.
- CI smoke test covers the command headlessly.

---

## 2. Decisions

Each decision follows the same shape: context, decision, consequences, tests.

### D1 - About view and `broom about`

**Context.** The About view only listed credits. Users asked who develops Broom.

**Decision.** Add `src/about.rs` with the author facts (name, handle, GitHub, education and work,
approach, public repository count). Two outputs read the same constants: `broom about [--json]` and
the "About the developer" block of the About views (key `9`; moved out of Backups in 3.0.2, part of the Settings tab since 3.2.0, D20). The README has a matching
section.

**Consequences.** One source of truth in code; README repeats the text for GitHub readers. No
network access; the "60+ repositories" figure is a static statement, not a live lookup.

**Tests.** `about::tests::info_contains_author_and_repositories`, `about::tests::text_lists_every_bio_line`;
CI smoke test parses `broom about --json`; headless snapshot checks the About view.

### D2 - Update check and verified self-update (`broom update`)

**Context.** Installed copies had no way to learn about a new release. Broom had no HTTP client
dependency. Releases publish `SHA256SUMS.txt`, but nothing used it after installation.

**Decision.** Add `src/update.rs` and `broom update [--yes] [--json]`.

- Without `--yes`: **check only**. Reads the latest GitHub release metadata (`tag_name`, assets),
  compares semantic versions, and names the asset for this OS/architecture. Nothing is downloaded.
- With `--yes`: download the matching release asset and `SHA256SUMS.txt` from the **tagged**
  release URL, verify SHA-256, then verify the build provenance attestation with
  `gh attestation verify` when the GitHub CLI is installed and signed in. Only then unpack to a
  temp folder and replace the running binary. A mismatch aborts before anything is touched.
- SHA-256 is implemented in plain Rust (`sha256_hex`) to avoid a new crate.
- The release workflow attests all published files (`actions/attest-build-provenance`, pinned to
  commit `96278af6caaf10aea03fd8d33a09a777ca52d62f`, v3.2.0) in the `publish` job.

**Consequences.**
- The update requires an explicit command (`broom update --yes`) and `curl` (built into Windows 10+
  and present on macOS/Linux; PowerShell is the fallback on Windows).
- Attestation status is reported honestly: `verified`, `skipped` with the reason (`gh` missing or
  not signed in), or failure (which aborts the update).
- The checksum file comes from the same release as the asset. The attestation adds an independent
  binding to the repository, workflow and commit; it is checked whenever the tooling is available.
- On Windows the running `.exe` cannot be deleted. The old file is renamed to `broom.exe.old`, the
  new binary is moved in, and the leftover is removed on the next update. On Unix the binary is
  swapped and gets mode `755`.
- There is no rollback channel or key pinning beyond TLS and the release checksum/attestation. A
  compromised GitHub release would still pass; the mitigation is provenance visibility, not a
  different trust root.
- Tags used in URLs are validated (`[A-Za-z0-9._+-]`, max 64 chars) before use.
- Refined by D11: the attestation is pinned to the release workflow and to github.com, the
  pipeline is testable offline, and the Windows swap is deferred until the process exits.

**Tests.** SHA-256 against NIST vectors including padding boundaries (55/56/64 bytes); version
parsing and comparison (`v` prefix, suffix, invalid input); checksum lookup including `*` binary
markers and invalid hashes; asset names for Windows x64/ARM64, Linux x64/ARM64, macOS; binary swap
into a new and an existing path without leaving staging files; CLI shape (`clap` debug assert). The
CI smoke test deliberately stays offline and does not call `broom update`. The live check was run
manually during development (`newer: false` against v2.2.0). A full download/install and the
positive attestation path can only be exercised against a release that contains an attestation.

### D3 - Redacted support report (`broom report`)

**Context.** Issue reports need version, OS, hardware, health findings and log lines - but log
lines and paths contain the user name and computer name.

**Decision.** Add `src/report.rs` and `broom report [--out FILE] [--json]`. It runs one doctor scan
and renders markdown (for GitHub issues) or JSON. Before rendering, `redact()` replaces the home
folder (both slash styles), the user folder name and the computer host name with `<home>`, `<user>`
and `<host>`. Markdown table cells are escaped, log fences are neutralised, and the log tail is
limited to the last 40 lines.

**Consequences.** No personal paths or host names in pasted reports; nothing is uploaded - the
report goes to stdout or a local file the user names. Redaction is literal text replacement; it does
not detect arbitrary personal data typed into file names or custom tweak names. The doctor scan is
read-only.

**Tests.** `redact_removes_home_user_and_host`, `markdown_has_sections_and_escaped_cells`,
`json_report_has_expected_shape`; CI smoke test runs `broom report --json` and checks the shape.

### D4 - Quarantine management CLI (`broom backups`)

**Context.** Quarantine could only be restored or purged in the TUI. Scripted and headless setups
need the same ability. The listing code lived inside the TUI tab and the purge used a bare
`remove_dir_all`.

**Decision.** Move listing/formatting to `src/backups.rs` (`Set`, `list`, `list_quarantine`,
`resolve`, `pretty`, `purge`) and use it from both the Backups tab and `broom backups`:

- `broom backups list [--json]` - timestamped sets newest first.
- `broom backups restore <name>` - exact name or unambiguous case-insensitive prefix.
- `broom backups purge <name> [--yes]` - without `--yes` only reports; with `--yes` uses the safe
  tree deletion (`fs::remove_dir_all_safe`, no link following, respects dry run).

`purge` refuses any path whose parent is not the quarantine root.

**Consequences.** One implementation for TUI and CLI; identical safety checks. Ambiguous prefixes
are rejected instead of guessing.

**Tests.** Listing order/count/bytes and label formatting; prefix resolution (exact, unique,
ambiguous, empty, missing); quarantine -> restore round trip through the shared list; purge removes
a set; purge rejects paths outside quarantine. CI smoke test lists an empty quarantine folder.

### D5 - Portable tweak profiles (`broom tweaks export` / `import`)

**Context.** Presets exist inside Broom, but a user's own selection could not leave the machine or
be checked into a dotfiles repository without copying ids by hand.

**Decision.** Add `src/tweaks/profile.rs` and two subcommands:

- `broom tweaks export [ids...] [--out FILE]` - exports the named ids, or the journal entries when
  no ids are given. Output is JSON:
  `{ "kind": "broom-tweak-profile", "format": 1, "broom": "2.2.0", "exported_at": "...", "tweaks": [ { "id": "...", "name": "..." } ] }`.
- `broom tweaks import FILE [--apply]` - parses and validates `kind` and `format`, deduplicates ids,
  reports unknown ids (exit code 2), and previews which tweaks apply on this machine. With
  `--apply` it applies only ids found in the local catalog, using the normal apply path (journal,
  dry run, exact undo).

**Consequences.** The profile is data, not code: no scripts or values are exported, only ids and
names. Unknown ids are never guessed and never block known ones. The file contains no machine data.
Format changes must bump `FORMAT` and keep the old parser or reject clearly.

**Tests.** Build/parse round trip with deduplication; rejection of foreign JSON, wrong kind, wrong
format and empty profiles; known/unknown resolution against the local catalog; saving and loading
through a nested path. CI smoke test exports a catalog id and previews the imported profile.

### D6 - Undo keeps the journal entry when a restore fails

**Context.** `undo()` and `undo_journal_entry()` removed the journal entry and saved the journal
even when a restore op failed. One failed op (for example a locked registry key) permanently lost
the only record of the previous state.

**Decision.** Collect errors from all restore ops. Remove the journal entry and save only when there
are no errors. On error, return the combined message and keep the entry for a retry.

**Consequences.** Retrying undo re-runs ops that already succeeded. These ops are idempotent in
Broom (set a value to a recorded state, write a file, delete a value). The journal keeps the
oldest snapshot, as before.

**Tests.** Cross-platform tests with `Op::File` and a failing command: failed undo keeps the entry
(and can be retried), successful undo restores the file and removes the entry, a catalog tweak with
a failing journal restore keeps its snapshot and succeeds after the blocker is removed.

### D7 - Sysctl file update matches the exact key

**Context.** The Linux `Op::Sysctl` handler rewrote `/etc/sysctl.d/99-broom.conf` with a prefix
filter (`!l.starts_with(key)`), so writing `vm.swappiness` also deleted `vm.swappiness_extra`.

**Decision.** Replace the filter with a helper `upsert_sysctl(text, key, value)` that keeps lines
without `=`, drops a line only when the trimmed key before `=` equals `key`, and appends
`key = value`.

**Consequences.** Only the exact key is replaced; comments and unrelated keys stay. The helper is
compiled for tests on every OS so the rule is tested on Windows and macOS too.

**Tests.** `upsert_replaces_only_the_exact_key` (prefix-sharing key survives),
`upsert_appends_new_keys_and_empty_bodies`.

### D8 - No new dependencies, no new services

Pure-Rust SHA-256, `curl`/PowerShell for downloads, GitHub's existing release assets and the
already-present `gh` CLI for attestation checks. No HTTP crate, no signing service account, no
telemetry endpoint. Network use happens only in `broom update` and `broom dns`, both started by the
user. The later additions (settings, effects, license view) also add no crate.

### D9 - TUI settings, animated broom and confetti

**Context.** Cleaning was informative but silent. Cosmetic effects must be optional (accessibility,
quiet terminals) and must never affect what Broom does to the system.

**Decision.** Add `src/settings.rs` and `src/tui/fx.rs`.

- Settings live in `data_dir/settings.json`: `{ "format": 1, "theme": "slate", "intro": true, "animations": true, "confetti": true, "mouse": true }`.
  Defaults are on. The `intro` key (3.1.0, default on) toggles the boot intro (D19); the `theme`
  key (3.2.0) selects one of ten palettes (D20); unknown theme names fall back to `slate`.
  `load()` falls back to defaults for a missing/corrupt file and keeps defaults
  for keys missing from an older file; `save()` writes a temp file and renames it into place.
  `broom settings [KEY on|off] [--json]` reads/writes from the CLI; the Settings view (tab 9)
  toggles the same keys with Space/Enter. Dry run (`--dry-run` / F2) blocks writes in both.
- **Broom animation.** `fx::broom_frame(tick)` returns a 6-cell ASCII broom and a 9-cell dust trail
  from 8 frames, selected by the existing 100 ms TUI tick. It is shown in the status line while the
  active tab reports a running job (clean, free up, doctor...).
- **Confetti.** `fx::draw_confetti(buf, area, age)` draws up to 70 single-cell particles computed
  from a stable integer hash (`hash(i)`): starting positions in the top half, vertical speed 1-2
  rows per tick, horizontal drift -1/0/+1 columns per tick, palette colors from the theme. The
  burst lasts `CONFETTI_TICKS = 18` ticks (~1.8 s), is drawn as a `Widget` over the body after the
  tab render and before modals, and is cleared in `App::step`. It starts when a Clean run finishes
  with freed bytes > 0, or Quick Free Up freed disk space, and only when the run was real (not dry
  run) and `confetti` is on.
- **Mouse.** `run()` only enables mouse capture at start when `mouse` is true; the in-app toggle
  takes effect on the next start (the terminal capture state is owned by the event loop).

**Consequences.** No thread, no random crate, deterministic rendering (headless snapshots and unit
  tests need no timing). Per frame the effects touch only a few dozen cells. With `animations` off
  the status line falls back to the plain spinner text; with `confetti` off nothing is drawn. Mouse
  off restores the terminal's native text selection. Settings never touch the registry or system
  files and never trigger network use.

**Tests.** `settings`: defaults, toggle, `get`/`set` errors, `parse_bool`, save/load round trip
  (temp file removed), missing/corrupt/partial file fallback. `fx`: frame cycle and width, confetti
  deterministic for the same age, stops at `CONFETTI_TICKS`, zero-size area is harmless. CI smoke
  reads `broom settings --json`, writes `confetti off` and `theme nord` in a temp `BROOM_DATA_DIR`,
  and snapshots the Settings tab (`theme`, `animations`, `Nord`).

### D10 - About Broom, licenses and third-party notices

**Context.** The About view only had the developer block and credits; version, license, bundled
  data, crate licenses and the MIT text were only in README/THIRD-PARTY-NOTICES.md.

**Decision.** `src/about.rs` is the single source for name, description, license, repository,
  developer facts, `CREDITS` (name, author, license, url, role = embedded/approach/inspired,
  what), `CRATES` (11 direct dependencies with licenses) and `MIT_TEXT` (full MIT license).
  `info()` adds `description`, `platform`, `third_party` and `crates` to the JSON; `text()` prints
  the same sections. Since 3.2.0 the About views are the sub-views **Overview** (About Broom, the
  eight quick actions from Home, data folder and session log), **Developer** (author, education,
  approach), **Credits** (third-party notices grouped by role, direct Rust crates) and **License**
  (MIT text) of the **Settings tab** (key `9`, after its first view Settings, D20). They use the
  same `views` bar with `←` `→` switches as the other tabs. On wide
  terminals (≥ 96 columns, ≥ 15 rows of body) a header card shows the logo and tagline next to
  version/license, platform, repository, data folder, credits count and privacy facts. Each view
  is scrollable with Up/Down/j/k, PgUp/PgDn, Home/End and the mouse wheel; the maximum scroll is
  derived from wrapped line widths so it cannot scroll past the end. Switching views resets the
  scroll; double `Esc` resets the scroll or returns to Overview.

**Consequences.** No duplicated credit data in the TUI, and the quick-action descriptions come
  from the same `home::ACTIONS` list as Home. `mit_text_matches_license_file` fails if
  `LICENSE` and the in-app text drift apart. The header drops away on narrow or short terminals so
  the content keeps the full height.

**Tests.** JSON fields (including third-party and crate counts), every credit name/license/url and
  every crate in `text()`, MIT text equals `LICENSE`, CI snapshots check all four About views
  (Overview, developer, credits, license) inside the Settings tab and the Settings view itself.

### D11 - Updater: pipeline testability, fail-closed verification, workflow pin, Windows deferred swap

**Context.** The earlier updater could only be tested with a live release and the real `gh`:
  `perform()` hardcoded the GitHub checksum URL, the verifier and the target path. The `gh` check
  asked `gh auth status` for all hosts (a signed-in user with another host configured could be
  downgraded to "skipped"), `gh attestation verify --repo` accepted any workflow in the repo, and
  on Windows the running `.exe` cannot be renamed - so a verified update would fail at the swap
  step. Failure paths had no end-to-end test.

**Decision.**
- Split the pipeline: `perform()` resolves the current exe and calls
  `perform_with(rel, sums_url, target, verify)`. The checksum source, target path and provenance
  check are parameters, so tests use a real local `file://` fake release, the real curl download,
  the real zip/tar extraction and the real swap. `install_binary()` first tries `swap_binary()`; on
  Windows, if that fails and the target is the running exe, it copies the verified binary to
  `.<name>.new` next to the target and starts a hidden PowerShell helper
  (`deferred_swap_script`) that waits up to 120 s for the PID to exit, moves the old binary to
  `<name>.old`, moves the staged binary into place and removes `.old`. `UpdateResult.apply_after_exit`
  tells the CLI to print that the swap happens when Broom exits.
- `verify_attestation()` checks `gh auth status --hostname github.com` (skip with reason only when
  `gh` is missing or not signed in to github.com) and calls
  `gh attestation verify <archive> --repo philppplik/broom --signer-workflow philppplik/broom/.github/workflows/release.yml`.
  A non-zero exit is `Failed` with the gh output and aborts the update.
- Order is fixed: download asset + sums -> lookup + compare SHA-256 -> attestation -> extract ->
  find binary -> install. The temporary folder is removed in every case; nothing is extracted or
  written to the target before both checks pass.

| Condition | Result | Installed binary |
|---|---|---|
| No checksum entry / checksum mismatch | `Err` ("has no entry" / "checksum mismatch"); verifier is not called | untouched |
| Attestation `Failed` | `Err` ("build provenance check failed..." + reason) | untouched |
| Attestation `Skipped` (no gh / not signed in) | install proceeds; result reports `skipped` + reason | replaced |
| Archive without the Broom binary | `Err` | untouched |
| Missing asset or unsafe tag | `Err` before any download | untouched |
| Swap fails (target writable, not locked) | `Err`, previous binary restored | untouched |
| Windows target is the running exe | staged; helper swaps after exit; `apply_after_exit = true` | replaced after exit |

**Consequences.** Verification failures are fail-closed and leave the system exactly as it was.
  The checksum stays mandatory; without `gh` the attestation is reported as skipped (documented
  limit). The offline test cannot prove a real GitHub attestation verifies positively - that needs
  a tagged release built by the updated workflow; the `gh` invocation itself is pinned to the
  release workflow and to github.com.

**Tests.** `pipeline_tests` (offline, no network): full success path (download via `file://`, SHA-256,
  extraction, swap, no staging leftovers, one attestation call), skipped attestation installs,
  checksum mismatch aborts without calling the verifier, failed attestation aborts and preserves
  the gh reason, missing checksum entry, missing asset, archive without binary, unsafe tag. Plus
  `deferred_swap_script_waits_and_quotes_paths` on Windows.

### D12 - Report sanitize pass

**Context.** Redaction was applied field by field during `build()`; the OS string was not redacted
  and the data folder path was only safe because of one inline `redact()` call, with no test for it.

**Decision.** `build()` collects raw values and calls `SupportReport::sanitize(home, host)` once.
  `sanitize` redacts `environment.os`, `environment.data_dir`, `machine.os/cpu/gpus/disks.mount`,
  every finding title and every log line. `redact()` replaces the home path in both slash styles
  and ASCII case-insensitively on Windows and macOS (`replace_ci` keeps byte offsets stable), the
  user folder name and the host name. The markdown and JSON are rendered from the sanitized struct.

**Consequences.** Data folder path, session log path and paths inside log lines are always
  redacted (e.g. `<home>/Library/Application Support/Broom`, `<home>/.local/share/broom`).
  Redaction is still literal text replacement; unusual personal data in custom file names is not
  detected.

**Tests.** `redact_removes_home_user_and_host`, `redact_handles_case_and_slash_variants`, and
  `sanitize_redacts_data_folder_and_logs` which sets a home-based data dir, OS, CPU, finding and log
  lines and asserts both JSON and markdown contain `<home>` and no user/host, including the
  redacted `Data folder:` line in markdown.

### D13 - Read-only security status in the Doctor

**Context.** Virus checking was validated in 1.5: a built-in scanner is out of scope, but the OS
already knows most of the relevant state. Users had to open several Windows/macOS/Linux tools to see
whether protection is active, signatures are fresh and a scan ran recently.

**Decision.** Add a `SecurityStatus` struct to the Doctor report (`security` in `broom doctor
--json`) and a fourth TUI view **Security**. Windows extends the existing batched PowerShell/CIM
query (`Get-MpComputerStatus`, `Get-NetFirewallProfile` on/off lists) and maps the cached facts in
`windows::security()`. macOS runs `spctl --status`, `pkgutil --pkg-info` for the XProtect packages
and `socketfilterfw --getglobalstate`. Linux reads `ufw status`, `firewall-cmd --state`, `nft list
ruleset`, `iptables -S`, `clamscan --version` and the modification time of `/var/lib/clamav/*.cvd|cld`.
All parsing is done by pure helpers in `doctor/mod.rs` (`pick_last_scan`, `parse_pkg_info`,
`macos_firewall_state`, `parse_clamscan_version`, `db_age_days`, `linux_firewall_decision`) so tests
run on every OS.

**Consequences.** The status is read-only: no repair, no signature download, no scan started. Missing
fields stay `null` and are skipped in the text rows. Signature age > 7 days is flagged; the existing
Findings view keeps its security findings and fixes (for example disable SMBv1).

**Tests.** `doctor::tests` cover last-scan selection, `pkgutil` parsing, macOS firewall parsing,
ClamAV version and age, Linux firewall combinations and row rendering for the Windows, macOS and Linux
field shapes. The live Windows check on 11 ARM64 showed Defender real-time on, 0 day old signatures,
quick scan time and firewall on for all profiles.

### D14 - Install catalogue (winutil "Install" list)

**Context.** WinUtil's Install tab is a list of popular apps installed through package managers.
The user asked to build it with preview, clear confirmation, no network before confirmation and no
silent admin elevation.

**Decision.** `src/install.rs` embeds winutil's `applications.json` unmodified (MIT, same pinned
commit as the other winutil files; added to `third_party/winutil/SOURCE.txt` and
`THIRD-PARTY-NOTICES.md`). Every entry with a `winget` id (236 apps) is offered on Windows; a static
`CROSS` table adds Homebrew and flatpak/apt ids for 29 popular apps on macOS/Linux. `plan_for()`
builds the exact command per platform: `winget install --id <id> --exact --source winget|msstore
--accept-package-agreements --accept-source-agreements`, `brew install [--cask] <name>`, `flatpak
install --user --noninteractive --assumeyes flathub <id>` (preferred on Linux) or `sudo apt-get
install -y <pkg>`. Manager detection is a PATH lookup (`on_path`) instead of spawning `where`, which
takes about 0.7 s per call on Windows.

**Consequences.** `broom install` (catalogue) and `broom install APP` (preview) are read-only and
fully offline; `--yes` or the TUI confirmation runs the shown command. `Command::Install` is
excluded from automatic Windows elevation: winget/brew/flatpak run as the current user; `sudo
apt-get` is executed in the real terminal (TUI: `Cmd::Foreground` via `confirmed()` returning `Cmd`,
CLI: inherited stdio) so the password prompt is visible. `--dry-run` prints the command without
running it. The TUI view lives in Applications -> Install (third view) with search, preview pane and a
confirmation dialog that repeats the command and the network/admin note.

**Tests.** Catalogue parse (236 apps, `7zip` winget id, no `_comment` keys), every `CROSS` key
exists in the catalogue, plan matrix per platform (cask/formula, flatpak preference, apt fallback,
msstore source, missing manager reasons), `find` by key/name and command quoting.

### D15 - Stubborn uninstallers: timeout, post-check, vendor wizard

**Context.** Some uninstallers hang (hidden dialog, pending restart) or exit early and relaunch
from `%TEMP%`. The old code waited forever on `child.wait()` and returned a plain error string,
without distinguishing "still installed after a silent run" from other failures.

**Decision.** `uninstall()` now returns `UninstallReport { status, message, wizard_available }` with
`Removed / StillInstalled / TimedOut / Failed`. Silent runs wait up to 5 minutes, wizard runs up to
15 minutes (`timeout_for`). `wait_with_timeout` polls `try_wait` and on timeout returns `Ok(None)`
**without killing the process**; macOS/Linux use `run_captured_timeout` with the same no-kill rule.
After exit `wait_gone` polls `still_installed` for up to 60 s (Windows/macOS/Linux entries). When a
silent attempt ends with the program still installed and the entry has both a quiet command and a
vendor `UninstallString`, `wizard_fallback()` sets `wizard_available`; the TUI queues the program and
offers the vendor wizard with `w` (confirm dialog, then `Interactive` mode). Timeouts never offer the
wizard because the old uninstaller may still be running.

**Tests.** `uninstall::tests` cover timeout ordering, wizard fallback rules (no quiet command, no
wizard string, protected, timeout, wizard mode) and real child processes: fast exit status, timeout
without kill (child still alive after the timeout, then reaped), and captured-output timeout.

### D16 - Ten read-only Tools with a workbench tab (twelve since 3.3.0, see D24)

**Context.** After 2.x the TUI had five tabs, and diagnostics (disk usage, duplicates, locks, health
trends, network state) lived in separate CLI commands or not at all. Users asked for them in one
place without turning Broom into a system monitor.

**Decision.** Ten focused modules (`tree`, `dupes`, `hash`, `locks`, `manifest`, `updates`, `boot`,
`history`, `netdiag`, `smart`) each expose pure parsers/calculators with unit tests and one thin
collector. Every tool is a CLI subcommand with `--json` and a pane in a new **Tools** tab (`8`): a
left tool list with descriptions and a right pane, focus model list ↔ pane (`Enter` opens, `Esc`
returns). Analysis is read-only; actions (quarantine a pick, restore a manifest, run an update,
roll back a session) use the shared confirmation dialog and `--yes` in the CLI; dry run blocks
them. `hash.rs` provides streaming SHA-256 (FIPS vectors) so duplicate detection adds no crate.
Windows file locks use native Restart Manager via `windows-sys` feature `Win32_System_RestartManager`
(no new dependency); Unix paths parse `lsof`/`fuser`.

**Tests.** Parsers and rules for every tool: FIPS SHA-256 vectors and block boundaries, tree sizes
and largest entries, duplicate grouping/min size/single files, lsof/fuser parsing, manifest name
matching and restore statuses, winget/brew/flatpak/apt output parsing and plan matrices, boot
parsers for systemd/Windows JSON/boottime, history diff/trend/baseline, network parsers (ss,
lsof, Windows connections, ping, DNS, resolv.conf, scutil, netcfg) and baseline compare, SMART
parsers (NVMe, ATA, Windows JSON, scan list) and degradation warnings, session resolve/rollback
with real journal, registry and quarantine hooks.

### D17 - Sessions bundle all changes; explicit quarantine picks may restore into personal folders

**Context.** Quarantine restore deliberately rejects personal folders (Documents, Desktop, …) to
protect cleanup leftovers. Files the user explicitly picks in Disk tree or Duplicates are different
- the user chose them and may want them back. Also, tweaks, registry backups and quarantine sets
were restorable one by one but not as one timeline.

**Decision.** `session.rs` records tweaks, registry backup set names and quarantine set names in
`data_dir/Sessions/<id>.json`. Hooks in the tweak engine (`apply`/`undo`), registry backup
(`new_backup_set`/`backup`) and quarantine call `note_*`; the file is created lazily on the first
change, so read-only commands write nothing. Sessions are reset at TUI start and grouped per CLI
run. `rollback(id, dry)` undoes tweaks newest first, re-imports `.reg` backups and restores
quarantine sets; dry run toggles the thread dry flag for quarantine restore and never touches files
or registry. `QuarantineEntry` gains `explicit: bool`; `quarantine_any` marks user picks, and
restore accepts those into personal folders but still rejects protected roots, outside paths and
tampered manifests. Normal cleanup quarantine keeps the strict guard.

**Tests.** Session tests cover lazy creation, hook de-duplication, list/resolve (exact and prefix)
and a full rollback with a tweak journal entry and a quarantined file, including a dry-run preview
that changes nothing. `util::fs::tests` cover that explicit items restore into personal folders but
not into protected roots, plus the existing tamper and symlink guards.

### D18 - TUI redesign: adaptive chrome, focus model, clearer confirmations

**Context.** The 2.x UI worked but had seven fixed-width tabs, footer hints that could overflow,
and a confirm modal without a clear danger level or key legend.

**Decision.** Tabs are data-driven with `Tab::description()`; the tab bar is adaptive (all names
when they fit, compact numbers plus the active name on narrow terminals). The status bar shows the
active tab description when idle; the footer clips hints cleanly. The confirm modal has a danger
banner, a button row and an explicit `Enter`/`Y` · `Esc`/`N` hint. The help overlay lists keys
`1`–`8` and a tab overview. Home quick actions list all eight tabs. The Tools tab uses the list ↔
pane focus model with per-tool hints.

**Tests.** `tui` snapshots (CI and local) render all tabs at 140×40, narrow layouts, the Tools pane
switching and the About/Settings/Install/Security views; `cargo check` covers all targets.

### D19 - Boot intro (3-second start animation)

**Context.** Broom opened straight into the tab bar. A short bootscreen like an operating system
  gives the start a recognizable moment and shows the brand before any scan runs. It must never
  delay work, block automation or touch the system.

**Decision.** Add `src/tui/intro.rs` with 40 deterministic frames of 75 ms (3.0 s total). The
  phases are pure functions of the frame number: an 11-row ASCII broom eases in from the left and
  sweeps while kicking up dust (frames 0-13), the `theme::LOGO` art types in column by column with
  the tagline and a `Broom v<version>  [bar]  N%` boot line (frames 9-18), ASCII grain grows to 42 %
  of all cells and changes every frame (frames 18-30), then a dither fade dims and erases grain,
  logo and boot line (frames 30-39). The last frame is empty, then the normal TUI draws over it.
  `intro::play()` renders on the real terminal and polls input with the remaining frame time; a key
  press or mouse click ends the intro immediately. Since 3.2.0 queued console events are drained
  before the first frame and only `KeyEventKind::Press` / a mouse button down count as a skip: in
  Windows PowerShell and Windows Terminal the launch key-up and focus events previously skipped
  the intro at once. `run(start_tab, with_intro)` skips the intro when
  `--no-intro` is passed or the `intro` setting is off. The intro runs before `session::begin()`,
  writes nothing, makes no network calls and ignores dry run (it changes nothing).

**Consequences.** Every frame is reproducible for tests and snapshots; no extra thread, no random
  crate. On slow terminals the elapsed-time frame index skips frames instead of extending the
  intro. Scripts and snapshots (`broom snapshot`, all CLI subcommands) never play the intro.

**Tests.** `intro`: total length is 3000 ms, phase order (broom at frame 6, logo and boot line at
  frame 24, blank last frame), grain density and determinism, fade reduces painted cells, tiny
  areas and wrapped frames are harmless. CI renders frames 6, 24 and 39 headless
  (`broom snapshot --intro-frame N`) and checks broom, logo line and the blank end frame.

### D20 - Settings tab (9) with ten themes

**Context.** Settings lived inside Backups and the About pages had their own tab 9. Two places for
  preferences was confusing, and the TUI had one fixed palette while users asked for looks.

**Decision.** Tab 9 is now **Settings** (`src/tui/settings_tab.rs`) with five views (`←` `→`):
  Settings, Overview, Developer, Credits, License. Backups has its three views again. Settings
  lists the four switches plus a theme row; `Space`/`Enter` toggles a switch or cycles the theme,
  `t`/`T` step through themes, `r` reloads. `--tab about` is a CLI alias for `--tab settings`.
  Themes: `src/tui/theme.rs` keeps the base palette constants used by every widget and adds ten
  `Theme` palettes (slate, midnight, nord, gruvbox, solarized, dracula, matrix, amber, sunset, mono)
  with a global active index. `ThemePaint` is rendered last in every TUI frame (and in the boot
  intro) and remaps each cell's base palette color to the active theme; non-palette colors pass
  through. The theme is stored as `theme` in `settings.json`, loaded at start (`App::new`, `run`)
  and applied live when changed. `broom settings theme NAME` validates and stores it; dry run
  blocks the write. The active theme also applies to `broom game`.

**Consequences.** No widget code had to change for themes; a new palette is one struct entry.
  Cells styled with palette colors follow the theme; non-palette colors stay fixed. The default
  `slate` maps every color to itself, so the original look and snapshots are unchanged.

**Tests.** `theme`: ten unique keys with readable palettes, case-insensitive lookup, cycling wraps,
  remap maps every base color to the active theme and passes other colors, slate is identity,
  `ThemePaint` rewrites palette cells only. `settings`: theme validation and fallback for unknown
  names, `set_theme` stores lowercase keys. CI checks `theme` in `settings --json`, `theme nord`,
  and the `Nord` theme row in a Settings snapshot.

### D21 - `broom game`: ten ASCII games

**Context.** A long-running system tool benefits from a small break, and Broom already owns a
  terminal renderer. Games must stay optional, offline, safe (no file or system access) and fit
  the terminal.

**Decision.** `src/game/` adds `broom game [NAME]`, `broom game --list [--json]` and a hidden
  `broom snapshot --game KEY [--ticks N]`. Ten games as deterministic Rust state machines in
  `play.rs`: Dust snake, 2048, Tic-tac-toe, Minesweeper, Pong, Breakout, Simon, Dust whack, Flappy
  broom and Tidy boxes. A small xorshift `Rng` with a fixed seed per game replaces any random crate;
  every game exposes `key()`, `tick()`, `lines()`, `status()`, `outcome()` and `tick_ms()`.
  `mod.rs` renders the hub (game list + info pane) and each game inside a rounded block with a
  footer hint; `r` restarts, `Esc`/`q` returns to the hub, `Ctrl+C` quits. The game module is
  read-only classified, makes no network calls, writes no files and uses the active theme.

**Consequences.** Games work on every platform Broom supports, add no dependency and are fully
  testable without a terminal. `broom game` without a name starts the hub even when stdin is not a
  TTY, same as the main TUI.

**Tests.** `game`: ten unique catalog entries and JSON fields, every game renders with its name and
  footer, random keys and ticks never panic, restart works, and each game has a win or loss path
  (snake wall, tic-tac-toe finish, mines first click safe, Simon right/wrong key, flappy fall,
  Sokoban solution). CI asserts the catalog (`games.json`) and snapshots snake, sokoban and 2048.

### D22 - Website one-pager (`web/index.html`)

**Decision.** A single self-contained HTML file presents Broom in the TUI look: the same palette
  as `theme.rs` (ten CSS themes selectable on the page), the ASCII logo, an ASCII broom sweep, an
  ASCII grain canvas, a typewriter tagline and a boot bar in the hero that fills once from 0 to
  100% on load and stays full. No external fonts, scripts, images or trackers; animations respect
  `prefers-reduced-motion`.

**Layout rules.** Each section has its own layout instead of one repeated card grid: "What's
  inside" is a scroll-guided horizontal carousel (tall section, sticky 100vh pin, vertical scroll
  drives the track with `translate3d`; without JS or with reduced motion it falls back to a plain
  3-column grid), themes are a TUI-style deck (large name, palette strip from the computed CSS
  variables, plain text button list, prev/next arrows), downloads are three typographic OS columns
  with inline commands and copy buttons, the CLI is two plain command columns, safety is a numbered
  hairline rule list and the footer is a balanced three-column grid plus a legal line. There are no
  eyebrow labels, no stats strip, no pill badges and no boxed buttons or swatches. The custom
  scrollbar is 6 px and uses theme variables. `broom game` is left out on purpose: the page names
  nine tabs, ten themes and no games, so the games stay a discovery inside the terminal.

**ASCII logo.** Centered inherited text on a `<pre>` centers every row separately and shears
  multi-line art. Website `pre` blocks are left aligned (`text-align:left`) and the logo sits in a
  centered flex column. All five logo rows are 54 columns wide (logo 36 + broom 18, same strings as
  `theme::LOGO` and `theme::BROOM`). README uses the same fix with a left-aligned table cell inside
  the centered header block.

**Consequences.** Works offline from `file://` or any static host; no build step to maintain. The
  page is documentation, not part of the release binaries.

**Tests.** Checked in the embedded browser: no console errors, 32/32 bar cells and 100% after
  load, carousel class set and track translated at mid-scroll with the rail at 50%, theme deck
  switches palettes and persists the choice, logo rows all 54 columns, no eyebrow, no stats strip,
  no game mention, seven nav tabs.

### D23 - GitHub Pages deployment (`.github/workflows/pages.yml`)

**Context.** The one-pager should be reachable at a stable URL without a server, secrets or a
  manual copy step.

**Decision.** A dedicated workflow publishes `web/` with the official Pages actions
  (`configure-pages` v6 with `enablement: true`, `upload-pages-artifact` v5.0.1, `deploy-pages`
  v5.0.1, all pinned by commit SHA). It triggers on pushes to `main` that touch `web/**` or the
  workflow itself, plus `workflow_dispatch`. Permissions are minimal: `contents: read` at workflow
  level; the deploy job adds `pages: write` and `id-token: write` and runs in the `github-pages`
  environment with the deployed URL as output. An empty `web/.nojekyll` skips Jekyll.

**Consequences.** Live at <https://philppplik.github.io/broom/>. Pushes that do not touch the site
  do not redeploy. The site is static, so there is no runtime, no secrets and no supply chain beyond
  the pinned Pages actions.

### D24 - Boot advice, twelve Tools, plans, rules, schedule, profiles, monitor, palette, explain and HTML report (3.3.0)

**Context.** The Tools tab had ten helpers and the boot tool only listed samples and autostart
  counts. Users wanted to know what to turn off. Several new capabilities were added on top:
  repeatable care plans, protected paths, optional scheduled analysis, portable profiles, a live
  read-only dashboard, quick navigation and a shareable report card.

**Decision.**

- **Boot advice (`src/boot.rs`).** `analyze()` now also builds `startup: Vec<StartupSummary>` and
  `suggestions: Vec<Suggestion>`. `startup_category(name, command)` classifies every entry as
  `script`, `chat`, `game launcher`, `cloud sync`, `media`, `browser`, `updater`, `security` or
  `other` with a short hint. `suggestions(samples, slowest, startup)` is pure and ranked high →
  medium → info: broken entries pointing at missing files (high), logon scripts (medium, with the
  Task Scheduler / systemd timer alternative), optional autostart apps (medium), vendor helpers
  (info), 8+ enabled entries (medium) or 15+ (high), a last boot at least 2 s slower than the average
  or at least 2 s slower than the oldest sample, boots over 30 s, and per-unit hints for
  `systemd-analyze blame` (`NetworkManager-wait-online`, `snapd`, CUPS, Bluetooth, ModemManager,
  package maintenance, container runtimes, databases, any unit over 5 s). Suggestions only advise;
  nothing is toggled automatically. The TUI boot pane and `broom boot` print the ideas, the enabled
  autostart entries and the next place to manage them. Windows/macOS have no per-unit breakdown.
- **Tools 11 and 12 (`src/treemap.rs`, `src/plan.rs`, `src/tui/tools.rs`).** Treemap uses a
  squarified layout over `tree::children` entries; Plans lists, previews and runs Broom Plans.
  Tools load lazily per tool slot (one background job per tool), so a slow measurement never blocks
  another tool.
- **Broom Plan (`src/plan.rs`).** JSON plan: name, description, optional clean tier
  (`quick`/`deep`/`nuclear`), tweak ids, `freeup`, `doctor`. Built-ins `weekly-care` and
  `disk-rescue`; own plans in `data_dir/Plans/`. Validation limits name length, tweak count and
  known tier. `preview()` is read-only; `run()` needs `--yes`/confirmation and respects dry run.
- **Rules (`src/rules.rs`, hook in `src/util/fs.rs`).** `data_dir/rules.json` holds protected paths
  and min-age rules. `clear()` consults `rules::blocked(path, now)` so protected paths and
  everything below them are never touched, and min-age rules only clean old files. Invalid paths
  are rejected; saving respects dry run; `Settings → Rules` and `broom rules` edit them.
- **Timeline (`src/timeline.rs`).** `build()` merges sessions, plans, tweaks, registry backups,
  quarantine sets and doctor snapshots into one newest-first event list with rollback hints.
  Shown in Backups → Timeline and `broom timeline`.
- **Scheduled care (`src/schedule.rs`).** Optional weekly/daily task that runs
  `broom --no-intro schedule run`: a read-only analysis that writes a report file and deletes
  nothing. Windows uses `schtasks`, Linux systemd user timers (cron fallback), macOS launchd.
  `status/install/remove` and dry-run aware.
- **Profiles (`src/profile.rs`).** Built-in Gaming, Work and Laptop profiles (theme, clean tier,
  platform tweaks) with preview/apply, plus a portable profile carrying settings, theme and rules.
- **Monitor (`src/monitor.rs`).** `broom monitor` samples CPU, RAM, disks, network throughput, top
  processes and SMART values read-only; `--once --json` returns one snapshot for scripts.
- **Palette and Explain (`src/palette.rs`, `src/explain.rs`).** `Ctrl+P`/`:` opens a searchable
  command palette over tabs, tools, tweaks, themes and actions (`settings palette on`). `i`/`?`
  explains the selected item: what it does, risk, source and undo. Both are pure catalogs with
  search functions and unit tests.
- **HTML report card (`src/report_html.rs`) and `version`.** `broom report --html [--theme NAME]`
  renders the redacted doctor report as a self-contained HTML file in the TUI look (same ten
  themes, no external assets); `settings report-theme` stores the default. `broom version [--json]`
  prints version, OS, architecture, data folder and repository.

**Consequences.** All additions stay offline, read-only by default and dry-run aware. Boot advice
  needs no extra privileges; per-unit hints are Linux-only. Own plans and rules are plain JSON in
  the data folder and can be copied between machines. The Tools tab opens instantly (no job starts
  until a tool is opened).

**Tests.** `boot::tests` cover categorization, script detection, broken/script/optional-entry
  suggestions, disabled and security entries not being flagged, 9/16-entry thresholds, average and
  rising trend hints, the 30 s threshold and slow-unit mapping. Plan, rules, timeline, schedule,
  profile, treemap, monitor, palette, explain and report_html each have pure parser/layout/guard
  tests; CI smoke tests every new CLI command with `--json` and checks the rendered HTML report.

### D25 - Broom Desktop: Tauri 2 app over the shared library (3.4.0)

**Context.** Users asked for a graphical app next to the terminal tool. A separate implementation
  would drift from the CLI/TUI quickly, and the app had to work on Windows, macOS and Linux
  without a bundled browser engine or a Node toolchain in the shipped product.

**Decision.** Add a Tauri 2 app in `app/`:

- **Shared engine.** `src/lib.rs` exposes every module as `pub mod`; `src/main.rs` is now only the
  CLI shell (`use broom::*`). The desktop crate `app/src-tauri` depends on `broom = { path = "../.." }`,
  so fixes and modules are shared, not duplicated. The TUI itself is not embedded; its modules and
  JSON data are exposed through one backend command.
- **Backend.** `app/src-tauri/src/main.rs` has one Tauri command `api(action, params)` that runs on a
  blocking worker (`spawn_blocking`, async command) and dispatches to a `dispatch()` match: shell
  (`state`, `version`, `about`, `open_data_dir`, `set_dry_run`), `dashboard` (live monitor sample +
  cached hardware/security/battery), monitor, clean catalog/analyze/run, uninstall list/run/leftovers,
  startup list/toggle/delete, install catalog/run, tweaks list/apply/undo/journal, DNS benchmark,
  free up/memory, backups list/restore/purge, all twelve tools (tree, tree quarantine, treemap,
  dupes + quarantine, locks, manifest info/export/restore, outdated scan/preview/run, boot, history,
  net + baseline, sessions + rollback, smart, plans + plan preview/run, timeline), rules, schedule,
  profiles, settings, report (Markdown + HTML), update check and game catalog. Read-only actions
  never change data; write actions respect the global dry-run flag and are only called after the
  frontend's confirmation dialog. Hardware and security facts are cached for 30-60 s, battery for
  15 s, so the 2 s dashboard poll stays cheap.
- **Battery.** `battery_live()` reads charge and AC state per OS: `Win32_Battery` via PowerShell
  (Windows), `pmset -g batt` (macOS) and `/sys/class/power_supply/BAT*` (Linux). Health (full vs
  design capacity) comes from `doctor::hardware()`.
- **Frontend.** `app/ui/` is plain HTML/CSS/JS with no bundler and no external assets. The left
  sidebar mirrors the TUI tabs plus the new modules; each view calls `api()` and renders data.
  Custom views: dashboard and monitor (CPU/RAM sparklines, disks, battery, processes, network,
  SMART, security), clean with tier presets and item checkboxes, boot with ranked optimization
  cards, doctor findings with fix buttons, treemap as proportional blocks, report HTML in a
  sandboxed iframe. Other data uses a generic table/key-value renderer. Global Dry run switch (F2),
  confirm modal, toasts and ten theme palettes mapped to CSS variables.
- **Packaging.** `custom-protocol` feature embeds the UI in the binary. `.github/workflows/desktop.yml`
  builds in release mode on Windows x64/ARM64, Linux x64/ARM64 (WebKit2GTK 4.1 deps installed) and
  macOS universal (`lipo` of both targets, packaged as `Broom.app` + tar.gz), uploads artifacts and
  attaches the archives to the GitHub release for version tags.

**Consequences.** One engine for CLI, TUI and desktop. The desktop bundle is larger than the CLI
  (Tauri + webview bindings) but still one binary with an embedded UI. Linux needs WebKit2GTK 4.1
  and an AppIndicator library; Windows needs WebView2 (preinstalled on Windows 10/11). The macOS
  bundle is ad-hoc signed, not notarized. Actions that need administrator rights run with the rights
  of the desktop process (no self-elevation from the GUI). On Windows, the MSVC toolchain embeds the
  Common-Controls 6 manifest via tauri-build; GNU toolchain builds skip the inline manifest (the
  windres shim drops it) and write `broom-desktop.exe.manifest` next to the exe instead, which the
  build script generates in the target profile directory.

**Tests.** `app/src-tauri/src/tests.rs` calls every read-only action through `dispatch()` and
  checks the returned JSON (state/themes, dashboard monitor/hardware/security, catalogs, doctor +
  Markdown/HTML report, all tools, plans, rules, schedule, profiles, games). `node --check` validates
  `app/ui/app.js`. The desktop workflow compiles and packages the app on all five OS/arch runners.

### D26 - Applications naming and CodeQL alert 1 (3.5.0)

**Context.** The third tab holds three views: Programs (uninstall), Startup and Install. Calling the
  tab "Uninstall" hid Startup and Install in navigation. CodeQL also flagged the boot intro fade
  dither as a hard-coded cryptographic value (`rust/hard-coded-cryptographic-value`, alert 1):
  `faded_out()` passed the literal `7` as the `salt` parameter of `cell_hash()`.

**Decision.** Rename the tab to **Applications** in the TUI (tab title, help, home quick actions,
  command palette keywords, taglines), the desktop sidebar and heading, and all boot/doctor/tool
  hints (`Applications -> Startup`). CLI: `broom applications` is now the canonical command for the
  installed-app inventory; `uninstall` and `apps` remain as aliases so existing scripts keep
  working. `broom --tab applications` opens the tab; `--tab uninstall` and `--tab apps` remain value
  aliases. Internal identifiers (`TAB_UNINSTALL`, `uninstall_*` API actions, `src/uninstall/`) stay
  unchanged. For the CodeQL alert, the third hash parameter is renamed `layer` and `faded_out()`
  derives it from `fade.to_bits()`: the dither stays deterministic per frame, but no fixed value is
  passed as a salt.

**Consequences.** Programs, Startup and Install sit under one clear name; old commands still work.
  Docs, website, CI smoke (`applications` plus alias check) and desktop tests are updated. The
  underlying modules do not change behavior.

### D27 - Desktop installers: NSIS .exe, universal .dmg, AppImage/.deb/.rpm (3.6.0)

**Context.** The desktop workflow only produced portable archives (zip/tar.gz/app.zip), so users
  had to unpack a folder and start a binary by hand. Windows, macOS and Linux users asked for
  normal installers.

**Decision.** Switch the desktop workflow to Tauri CLI bundling (`npx --yes @tauri-apps/cli@2 build`
  from `app/`, with `src-tauri/tauri.conf.json`):

- **Windows** (x64, ARM64): `--bundles nsis` produces the NSIS setup `.exe`; the workflow copies it
  to the stable asset name `broom-desktop-windows-<arch>-setup.exe`. Tauri embeds WebView2 bootstrapper
  support, Start-menu shortcut and uninstaller metadata; `bundle.publisher`, `bundle.copyright`,
  `bundle.homepage` and `bundle.license` are set. Portable zip stays.
- **macOS** (universal): `--target universal-apple-darwin --bundles dmg` builds both Apple Silicon
  and Intel slices with `lipo` and creates `Broom_<version>_universal.dmg`; the dmg step removes its
  staging `.app`, so the workflow runs a cached `--bundles app` pass to keep `Broom.app` for the zip.
  Stable names: `broom-desktop-macos-universal.dmg`, `.zip` (zipped `Broom.app`), portable `.tar.gz`.
  No Apple Developer ID is configured, so the app is not notarized (right-click → Open).
- **Linux** (x64, ARM64): `--bundles appimage,deb,rpm` creates the AppImage, `.deb` and `.rpm`
  (`rpm` and `libfuse2` added to the apt prerequisites). Stable names: `broom-desktop-linux-<arch>.AppImage`,
  `.deb`, `.rpm`; portable tar.gz stays.
- The Tauri CLI enables the `custom-protocol` feature and embeds the UI; the Windows MSVC runners
  embed the Common-Controls manifest. GNU-toolchain builds still need the external
  `broom-desktop.exe.manifest` generated by `build.rs` (portable zip only; not used by CI).
- `icon.ico` was regenerated from `icon.png` with 16, 24, 32, 48, 64, 128 and 256 px entries so the
  NSIS installer and executable icons are sharp.
- The publish job stays unchanged: it downloads all artifacts and uploads `dist/*` to the release.

**Consequences.** Users get one-click installers plus the portable files, with stable links from
  README/website (`/releases/latest/download/<name>`). The installers are unsigned: SmartScreen and
  Gatekeeper warnings remain until code-signing keys are added. Linux AppImages need FUSE or
  `--appimage-extract-and-run`; `.deb`/`.rpm` use the system package manager. CI needs network access
  to fetch NSIS/WiX/AppImage tooling through the Tauri CLI on each run.

### D28 - Red-team lab in a disposable cloud VM (3.6.0)

**Context.** Security and bug hunting must never run against a real machine with personal files.
  Local Docker/Podman/QEMU and WSL distros are unavailable on the development PC, so the attack lab
  runs on a GitHub-hosted `ubuntu-latest` runner (a fresh disposable VM) with a sandboxed `HOME`,
  `XDG_*` folders and `BROOM_DATA_DIR` under a temp directory.

**Decision.** `.github/workflows/security.yml` builds the release CLI, runs the unit tests and
  executes `scripts/security/redteam.py <broom>`. The harness covers: symlink traps in clean, rule
  protection and min-age checks, tampered quarantine manifests (stored traversal, relative/`..`
  originals, protected roots, symlink entries), report redaction and HTML escaping, corrupt/deep
  JSON config fuzzing, CLI argument and file-name injection payloads, and static desktop checks
  (CSP, escaping helpers, no `eval`). It writes `security-report.json` as an artifact and fails on any
  finding. The workflow is manual (`workflow_dispatch`) plus pushes touching the harness.

**Findings fixed in 3.6.0.** (1) Support reports leaked a `BROOM_DATA_DIR` outside the home folder in
  Markdown and JSON; `SupportReport::sanitize()` now replaces the data folder path with `<data>`
  after home/host redaction. (2) `restore_quarantine` accepted a symlink stored in a tampered
  manifest; `quarantine_entry_ok()` now rejects links. (3) Desktop ran with `csp: null`; a strict CSP
  is set. (4) Self-update extraction trusted the archive: it now validates the tar listing, extracts
  only the checked binary on Unix, validates zip entries on Windows, rejects duplicates, and
  `find_file()` skips symlinks. Tests: `tar_listing_rejects_traversal_and_ambiguous_binaries`,
  `find_file_skips_symlinks`, `restore_rejects_symlink_entries_and_keeps_the_set`,
  `sanitize_redacts_custom_data_folder_outside_home`.

**Consequences.** Red-team runs cost one short CI job and leave no state on the user's machine.
  A clean run was 102 harness checks plus 186 unit tests; installers are built separately by the
  desktop workflow.

---

## 3. Technical reference

### 3.1 New and changed files

| File | Role |
|---|---|
| `src/about.rs` | Project/author constants, credits, crate licenses, MIT text, `info()` JSON, `text()` for CLI. |
| `src/update.rs` | Release metadata, version compare, SHA-256, checksum parsing, download, attestation check (workflow-pinned), archive extraction, binary swap, Windows deferred swap, testable pipeline. |
| `src/report.rs` | Doctor-backed support report, `sanitize()` pass, redaction, markdown rendering. |
| `src/settings.rs` | TUI preferences (`theme`, `intro`, `animations`, `confetti`, `mouse`), JSON load/save, theme validation, CLI helpers. |
| `src/tui/intro.rs` | Boot intro: deterministic frame renderer, skip-on-input player (drains queued events), headless frame snapshot, tests. |
| `src/tui/settings_tab.rs` | Settings tab (9): switches, theme picker, and the four About views (Overview, Developer, Credits, License) with header card. |
| `src/tui/theme.rs` | Base palette, ten `Theme` palettes, theme lookup/cycling, `ThemePaint` remap widget, tests. |
| `src/game/mod.rs`, `src/game/play.rs` | `broom game`: catalog, hub UI, game loop, headless game snapshot, ten deterministic games, tests. |
| `web/index.html` | Self-contained onepager website in the TUI look (ASCII logo, grain, hero load bar, scroll carousel, theme deck, OS columns, command columns, numbered rules, 3-column footer, custom scrollbar). |
| `.github/workflows/pages.yml` | GitHub Pages deployment of `web/` on pushes touching the site. |
| `src/install.rs` | Embedded winutil app catalogue, `CROSS` mapping for macOS/Linux, install plans, PATH manager check, dry-run aware runner. |
| `third_party/winutil/applications.json` | Unmodified winutil app catalogue (MIT, same commit as the other files). |
| `src/doctor/mod.rs`, `windows.rs`, `macos.rs`, `linux.rs` | `SecurityStatus`, parser helpers, per-OS read-only security facts, tests. |
| `src/uninstall/mod.rs`, `windows.rs`, `macos.rs`, `linux.rs` | `UninstallReport`, timeouts, `wait_with_timeout`, `run_captured_timeout`, `wait_gone`, wizard fallback rule, tests. |
| `src/tui/doctor.rs` | Fourth view Security (read-only status rows). |
| `src/tui/uninstall.rs` | Third view Install (catalogue, search, preview, confirm), wizard offer flow, `confirmed()` returns `Cmd` for foreground sudo. |
| `src/tui/mod.rs` | `Tab::confirmed` returns `Cmd`; modal confirm forwards `Cmd::Foreground`. |
| `src/tui/fx.rs` | Deterministic broom animation frames and confetti particle overlay. |
| `src/backups.rs` | Quarantine/backup folder listing, label formatting, prefix resolution, safe purge. |
| `src/tweaks/profile.rs` | Tweak profile format, validation, resolution, save/load. |
| `src/main.rs` | New CLI commands, read-only classification, handlers, CLI definition test. |
| `src/tui/backups.rs` | Uses `crate::backups`; Tweak journal, Registry backups and Quarantine views; purge via safe helper. |
| `src/tui/mod.rs`, `clean.rs`, `freeup.rs` | Settings in `Ctx`, broom animation in the status line, confetti trigger + overlay, mouse capture setting. |
| `src/tweaks/mod.rs` | Profile module, undo journal safety, sysctl exact key, tests. |
| `.github/workflows/release.yml` | Build provenance attestation for release files; notes mention verification. |
| `.github/workflows/ci.yml` | Offline smoke tests for the new commands, the four About views, Settings and the boot intro frames. |
| `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md` | User and maintainer documentation. |
| `src/hash.rs` | Pure streaming SHA-256 (no crate), file hashing, FIPS 180-4 vectors. |
| `src/tree.rs` | Disk tree: `children`, `largest_files`, `quarantine` for picked items; no link following. |
| `src/dupes.rs` | Duplicate groups by size + SHA-256, `quarantine_extras`, default roots. |
| `src/locks.rs` | File lock finder: Windows Restart Manager FFI, Unix `lsof`/`fuser` parsers, hints. |
| `src/manifest.rs` | Manifest export/list/restore preview/restore, catalog name matching, `manifest.json`. |
| `src/updates.rs` | Update radar parsers for winget/brew/flatpak/apt, scan, exact plans. |
| `src/boot.rs` | Boot time analysis: Windows events JSON, systemd-analyze/blame, macOS boottime. |
| `src/history.rs` | Doctor snapshots under `History/`, diffs, baselines, trend summaries. |
| `src/netdiag.rs` | Network checks, connections per process, baseline save/load/compare, parsers. |
| `src/smart.rs` | SMART metrics (smartctl / Windows counters), fallback doctor facts, trends, warnings. |
| `src/session.rs` | Session file, lazy hooks, resolve, rollback (tweaks, registry, quarantine) with dry run. |
| `src/tui/tools.rs` | Tools workbench (list + pane per tool, async jobs, confirmations, sessions rollback). |
| `src/util/fs.rs` | `quarantine_any`, `explicit` flag, `is_protected_root`, restore guards, session hook. |
| `src/util/reg.rs`, `src/tweaks/mod.rs` | Session hooks on registry backup and tweak apply/undo. |
| `src/plan.rs` | Broom Plan schema, built-ins, validation, read-only preview, guarded run. |
| `src/rules.rs` | Protected paths and min-age rules (`rules.json`), validation, clean hook decision. |
| `src/timeline.rs` | Merged activity timeline across sessions, plans, tweaks, backups, quarantine, doctor. |
| `src/schedule.rs` | Scheduled read-only care: Task Scheduler / systemd timer / launchd / cron generation, status, install, remove, run. |
| `src/profile.rs` | Built-in Gaming/Work/Laptop profiles and portable profile import/export. |
| `src/treemap.rs` | Squarified treemap layout, hit testing and ASCII renderer. |
| `src/monitor.rs` | Live read-only snapshot: CPU, RAM, disks, network, processes, SMART. |
| `src/palette.rs`, `src/explain.rs` | Command palette catalog/search and item explanations. |
| `src/report_html.rs` | Self-contained HTML report card in the TUI look (ten themes). |
| `src/boot.rs` | Boot samples, startup categorization and ranked optimization suggestions. |
| `app/src-tauri/` | Tauri 2 desktop backend (`api` dispatcher over the broom library), config, capabilities, icons, tests. |
| `app/ui/` | Embedded desktop frontend: `index.html`, `app.css`, `app.js` (all tabs, dashboard, tools), `logo.svg`. |
| `src/lib.rs` | Library target exposing all Broom modules to the CLI and the desktop app. |
| `.github/workflows/desktop.yml` | Builds and packages the desktop app on Windows x64/ARM64, Linux x64/ARM64 and macOS universal; uploads to the release on tags. |
| `docs/TOOLS.md` | User reference for the twelve tools, commands, data files and limits. |

### 3.2 CLI reference (new commands)

```
broom about [--json]                 read-only, no network
broom report [--out FILE] [--json]   read-only, runs a doctor scan, redacts home/host
broom backups list [--json]          read-only
broom backups restore <name>         restores the set (respects --dry-run)
broom backups purge <name> [--yes]   without --yes: report only; respects --dry-run
broom update [--yes] [--json]        check only without --yes; --yes downloads and installs
broom tweaks export [ids...] [--out FILE]   JSON to stdout or a file
broom tweaks import FILE [--apply]   preview by default; --apply applies known ids
broom --no-intro                     skip the 3-second boot intro for this run
broom snapshot [--tab T] [--keys ..] [--intro-frame N] [--game KEY --ticks N]  hidden: render UI, intro frame or game headless
broom settings [KEY on|off] [--json]  read/show or change TUI settings (dry-run aware)
broom settings theme NAME [--json]   pick one of the ten themes (dry-run aware)
broom game [NAME] [--list] [--json]  open the game hub, start one game, or list the ten games (read-only)
broom install [--json]               list the embedded catalogue for this platform (offline)
broom install APP [--json]           preview one entry: description, manager, exact command (offline)
broom install APP --yes [--json]     run the shown install command (needs internet; dry-run aware)
broom doctor                         now also prints the read-only security status rows
broom tree [PATH] [--top N] [--json]              read-only
broom dupes [PATHS...] [--min-mb N] [--json]      read-only
broom locks PATH... [--json]                      read-only
broom manifest export [--out FILE] [--json]       writes manifest.json or FILE
broom manifest list [--json]                      read-only
broom manifest restore [FILE] [--yes] [--json]    preview without --yes; installs only actionable apps
broom outdated [APP] [--yes] [--json]             read-only without APP/--yes; runs the exact update command
broom boot [--json]                               read-only; includes startup classification and optimization suggestions
broom treemap [PATH] [--width N] [--height N] [--json]  read-only
broom plan list|show NAME [--json]                read-only
broom plan run NAME [--yes] [--json]              preview without --yes; dry-run aware
broom timeline [--json]                           read-only
broom monitor [--interval-ms N] [--once] [--json] read-only
broom rules list|protect|unprotect|age|no-age    list read-only; edits respect dry-run
broom schedule status|install|remove|run [--json] status read-only; install/remove respect dry-run
broom profile list|show KEY|export|import [--json] read-only; apply needs --yes
broom report --html [--theme NAME]                self-contained HTML report card
broom version [--json]                            version, OS, arch, data folder
broom history [--record] [--json]                 --record runs a doctor scan and saves a snapshot
broom net [--save-baseline] [--json]              read-only; probes gateway/DNS/TCP; baseline write only with flag
broom sessions list|show ID [--json]              read-only
broom sessions rollback ID [--yes] [--json]       preview without --yes (dry-run aware)
broom smart [--record] [--json]                   read-only; --record appends a sample
```

Exit codes: `0` success; `1` runtime failure (network, checksum, write error); `2` usage or
validation error (unknown tweak/set/profile/setting/app, missing ids, invalid switch, unknown
profile ids in preview, install plan unavailable). Read-only commands (including `broom settings`,
`broom install` without `--yes`) are excluded from automatic Windows elevation; `broom install` is
also excluded with `--yes` (winget runs as the user, apt uses explicit `sudo`).

### 3.3 Update verification chain

```
broom update --yes
  |
  |  GET https://api.github.com/repos/philppplik/broom/releases/latest   (metadata only)
  |  compare version(latest) > version(current)
  v
  GET <tagged release>/broom-<os>-<arch>.(zip|tar.gz)   -> temp folder
  GET <tagged release>/SHA256SUMS.txt                   -> temp folder
  |
  |  checksum_for(SHA256SUMS.txt, asset) == sha256_file(archive)   -- hard requirement
  v
  |  gh auth status --hostname github.com    -- if missing / not signed in -> skipped
  |  gh attestation verify <archive> --repo philppplik/broom
  |     --signer-workflow philppplik/broom/.github/workflows/release.yml
  |    exit 0 -> verified, other -> abort, gh absent/not signed in -> skipped
  v
  unpack to temp folder -> find broom(.exe) -> install_binary(new, current_exe)
  |    swap_binary direct; Windows + running exe -> stage .<name>.new + hidden helper
  |    waits for this PID, swaps target, removes .old after exit
  |
  remove temp folder (also on any failure); old binary left as <name>.old if still locked
```

The release workflow creates the attestation in the `publish` job after checksums were written:

```yaml
permissions:
  contents: write
  id-token: write
  attestations: write
steps:
  - uses: actions/attest-build-provenance@96278af6caaf10aea03fd8d33a09a777ca52d62f # v3.2.0
    with:
      subject-path: 'dist/*'
```

Manual verification for users:

```bash
gh attestation verify broom-windows-arm64.zip --repo philppplik/broom
sha256sum -c SHA256SUMS.txt
```

### 3.4 Data formats

**Tweak profile** (`broom tweaks export`):

```json
{
  "kind": "broom-tweak-profile",
  "format": 1,
  "broom": "2.2.0",
  "exported_at": "2026-12-30 23:55:29",
  "tweaks": [
    { "id": "game-dvr-off", "name": "Disable Game DVR" },
    { "id": "hags-on", "name": "Hardware-accelerated GPU scheduling" }
  ]
}
```

**Support report JSON** (`broom report --json`): `environment` (version, os, arch, admin, data_dir,
generated_at), `health` (score, critical, warning, advice, ok), `machine` (os, arch, cpu, cores,
ram_total, is_laptop, gpus, disks), `findings` (severity, area, title), `log_tail` (last 40 log
lines, redacted).

**Quarantine sets** are unchanged: `data_dir/Quarantine/<YYYYMMDD-HHMMSS-label>/manifest.json` plus
the stored files. `broom backups` works on the same folders the Backups tab shows.

**Settings** (`broom settings --json`, `data_dir/settings.json`):

```json
{
  "format": 1,
  "theme": "slate",
  "intro": true,
  "animations": true,
  "confetti": true,
  "mouse": true
}
```

`format` is informational; unknown keys are ignored, missing keys keep their default. `broom about
--json` adds `description`, `platform: { os, arch }`, `third_party: [{ name, author, license, url,
role, what }]` and `crates: [{ name, license }]` to the existing fields.

**Doctor security status** (`broom doctor --json` → `security`): every field is optional. Windows
fills `antivirus`, `realtime`, `signature_age_days`, `signature_updated`, `last_scan`,
`last_scan_kind`, `firewall`, `firewall_active`; macOS fills `gatekeeper`, `xprotect`,
`xprotect_updated`, `firewall`, `firewall_active`; Linux fills `firewall`, `firewall_active`,
`clamav`, `clamav_db_age_days`. Fields the OS does not expose are `null`.

**Tool data files** (all under `data_dir`):

- `manifest.json`: `{ kind: "broom-manifest", format: 1, broom, exported_at, platform, apps: [{ key, name, installed_as }] }`. `broom manifest export --json` returns `{ path, manifest }`; restore preview returns a list of `{ key, name, installed_as, status, manager, command, needs_admin, reason }`.
- `network-baseline.json`: `{ time, gateway, dns, checks, connections }` written by `broom net --save-baseline`; newer runs add `baseline_diff`.
- `smart-history.json`: `{ samples: [{ time, time_unix, disks: [DiskMetrics] }] }`; `DiskMetrics` has `model`, `media`, `health`, `wear_pct`, `temp_c`, `reallocated`, `media_errors`, `power_on_hours`, `read_errors`, `write_errors` (all optional except model/media/health).
- `History/doctor-<unix>.json`: history `Snapshot { time, time_unix, score, critical, warning, advice, ok, disks, findings }`; `broom history --json` returns `{ snapshots, trend }`.
- `Sessions/<id>.json`: `{ id, started, started_unix, tweaks: [{ id, name }], registry_sets: [name], quarantine_sets: [name], rolled_back_at }`. IDs are `YYYYMMDD-HHMMSS` (with `-N` suffix on collisions).
- `Quarantine/<set>/manifest.json`: existing format plus optional `explicit: true` on user-picked entries.

### 3.5 Safety and security properties

- `broom update` never runs in the background. It is the only command that downloads a binary, and
  only with `--yes`.
- Every downloaded asset is checked against the release checksum before extraction; a mismatch
  aborts with no file changes. Build provenance must pass before extraction when `gh` is signed in
  to github.com; it is pinned to the release workflow and the result is always shown (verified /
  skipped / failed). Temp downloads are deleted on every failure path and the old binary stays.
- Binary replacement is staged next to the target and renamed into place; on failure the previous
  binary is renamed back. On Windows the locked running `.exe` is replaced after exit by a hidden
  helper that only swaps the already verified staged file.
- `broom backups purge` refuses paths outside `data_dir/Quarantine`, respects dry run and uses the
  link-safe tree deletion.
- `broom report` never uploads data and redacts home folder, data folder path, user folder name,
  host name and all log lines through one `sanitize()` pass.
- `broom settings` and the Settings view (tab 9) only write `data_dir/settings.json` (atomic rename),
  respect dry run and never touch system settings; effects are deterministic TUI rendering only.
- Imported tweak profiles are validated (`kind`, `format`, non-empty, deduplicated) and applied only
  through the normal journaled apply path.
- An undo that fails keeps the journal snapshot; nothing is removed from the journal before all
  restore ops succeeded.
- Sysctl edits affect only the exact key.
- `broom install` never downloads anything before the TUI confirmation or `--yes`, never
  auto-elevates (winget/brew/flatpak as user, `sudo apt-get` visibly in the terminal), and prints the
  exact command it will run. The catalogue is embedded data (winutil `applications.json`, MIT); no
  metadata is fetched from winutil at runtime.
- Uninstall never kills an uninstaller process. Timeouts only stop waiting and report that the
  uninstaller may still be open; the vendor wizard starts only after a confirmation dialog and only
  when a silent attempt left the program installed.
- The Doctor security status only queries local OS tools/APIs. It does not start scans, change
  protection settings or download definitions.
- Tool actions need a confirmed dialog or `--yes` (manifest restore, update commands, session
  rollback); dry run blocks them. Disk tree, Duplicates, File locks, Boot, Network and Disk trend are
  read-only. `broom net` is the only tool that sends network probes by itself (ping, DNS, one TCP
  dial); `broom outdated` only queries local package managers.
- Quarantine from Disk tree and Duplicates is link-safe and marked `explicit`. Restore accepts
  explicit picks in personal folders but still rejects protected roots, paths outside the quarantine
  folder and manifests with mismatched hashes/sizes. Normal uninstall leftovers keep the strict
  personal-folder guard.
- Session rollback never deletes a backup set (it restores it), respects dry run in every step and
  reports each step's result. Session, history and manifest files are written under `data_dir` only.
- Session ids and set names are validated (`[A-Za-z0-9_-]`, max 64 chars) before they become paths.

### 3.6 Limits and known gaps

- The checksum and the asset come from the same GitHub release. Without `gh` the attestation is
  skipped, so trust is the same as downloading from GitHub over TLS.
- No support for pre-release channels or downgrades (`broom update` only moves to a higher
  semantic version from the latest stable release).
- Update cannot replace binaries in read-only locations (for example Homebrew Cellar); the error
  from `swap_binary` is shown and the user can update through their package manager.
- Report redaction is literal and cannot find personal data that appears in unusual forms.
- `broom backups` handles quarantine sets; registry backup import stays in the TUI and needs
  Windows.
- Quarantine has no automatic expiry (by design). Large sets are visible and removable in the
  Backups tab and with `broom backups list/purge`; the README FAQ explains why they can grow.
- The positive attestation check against github.com still needs a future attested release. The
  offline pipeline test covers the real download (curl via `file://`), checksum, zip/tar
  extraction, swap and every failure mode with the same code paths, but not the live `gh` verify.
- The Windows deferred swap is tested through script generation and compile checks only; the first
  release after this change needs the manual update test from section 4 / 5.3.
- Effects are TUI-only and tick-based; `mouse` takes effect on the next start of Broom. No
detection of terminal reduced-motion settings - the user toggles animations/confetti in Settings.
- Install catalogue covers all 236 winutil winget entries on Windows, but only 29 apps are mapped to
  Homebrew/flatpak/apt on macOS/Linux; other winutil apps are Windows-only. Package ids can change
  upstream; a failed install shows the package manager output and Broom changes nothing else.
- Linux install plans support flatpak (user) and apt (Debian family, visible sudo); dnf/pacman
  users get the flatpak-mapped apps. `broom install` does not stream progress and does not remove or
  upgrade packages.
- Linux firewall detection reads tool output: a non-empty nftables ruleset counts as active, custom
  or container-managed firewalls may show "no firewall tool detected". macOS has no on-demand scan
  history, so "Last scan" stays empty there.
- On timeout Broom leaves the uninstaller running and does not retry automatically; the vendor
  wizard fallback exists only for Windows entries that have both a quiet command and a vendor
  uninstall command. The timeout paths are tested with generic child processes; a real hung vendor
  uninstaller was not produced on the dev machine yet.

- History and SMART history grow with one file per snapshot / sample and have no automatic pruning; delete files manually if needed (documented in TOOLS.md).
- Network diagnosis relies on OS commands (`ping`, `nslookup`, `ss`/`lsof`, PowerShell); restricted or offline networks show `ok: false` or notes, not errors.
- File lock results on Windows come from Restart Manager (user-mode holders); Unix parsing depends on `lsof`/`fuser` formats. A real third-party lock was not reproduced on every OS in CI.
- Boot duration samples are empty on macOS (no history) and on Windows machines without boot tracing; Linux has one sample from `systemd-analyze`.
- SMART values are `null` when the drive/driver/tool does not expose them; the fallback uses Doctor disk facts only. No real failing drive was tested.
- Manifest restore covers catalog apps only; session rollback covers changes recorded through Broom's hooks (tweaks, registry backup sets, quarantine sets), not manual changes.
- Tools tab snapshot tests on CI wait a bounded time for background analysis; slow home folders show partial results by design.

---

## 4. Test strategy

| Area | Tests | Where they run |
|---|---|---|
| About | author/project JSON fields, third-party + crate lists, every bio/credit line in text, MIT text equals `LICENSE` | all 5 CI runners |
| Update | SHA-256 vectors and padding boundaries, version parse/compare, checksum lookup, asset matrix, tag validation, binary swap, Windows deferred-swap script | all 5 CI runners |
| Update pipeline (offline integration) | local `file://` fake release: download, checksum, extraction, swap; checksum mismatch, failed/skipped attestation, missing checksum entry/asset, archive without binary, unsafe tag; old binary untouched on every failure | all 5 CI runners (needs curl, tar on Unix, PowerShell on Windows) |
| Report | redaction (incl. case/slash variants on every platform, host before user), sanitize of data folder/logs/OS/findings/machine, markdown structure and escaping, JSON shape | all 5 CI runners |
| Settings | defaults, toggles, boolean parsing, save/load round trip, missing/corrupt/partial file fallback | all 5 CI runners |
| Effects | broom frame cycle, deterministic confetti, burst end, zero-size area | all 5 CI runners |
| Doctor security | last-scan selection, `pkgutil` version/date, macOS firewall parser, ClamAV version/age, Linux firewall combinations, status rows for all three OS shapes | all 5 CI runners |
| Install catalogue | embedded parse (236 apps, no `_comment`), every `CROSS` key exists, plan matrix (winget/msstore, brew cask/formula, flatpak preference, apt fallback, missing managers), find by key/name, quoting | all 5 CI runners |
| Uninstall timeouts | timeout ordering, real child fast exit, timeout without kill, captured-output timeout, wizard fallback rules | all 5 CI runners |
| Backups | list order/format, prefix resolution, restore round trip, purge, purge path guard | all 5 CI runners |
| Tweak profiles | round trip/dedupe, invalid files, known/unknown resolution, file save/load | all 5 CI runners |
| Undo safety | failed undo keeps journal, successful undo removes it, retry after fix | all 5 CI runners |
| Sysctl helper | exact-key replacement, append behaviour | all 5 CI runners (helper compiled under `cfg(test)`) |
| CLI | `clap` definition debug assert | all 5 CI runners |
| Tools: tree/dupes/hash | SHA-256 FIPS vectors + block boundaries, file hashing, tree children and largest files, absolute paths, quarantine of picks; duplicate grouping, min size, single files, quarantine extras | all 5 CI runners |
| Tools: locks | lsof and fuser parsers, Windows explanation hints | all 5 CI runners |
| Tools: manifest | catalog name matching, build from installed, save/load/export round trip, restore preview statuses and plans | all 5 CI runners |
| Tools: update radar | winget table (header-aligned columns), brew JSON, flatpak and apt outputs, find by id/name, per-manager plan matrix | all 5 CI runners |
| Tools: boot | systemd-analyze durations, blame list, Windows boot JSON, `kern.boottime` | all 5 CI runners |
| Tools: history | snapshot from report, record/list round trip, diff, baseline index, trend summary | all 5 CI runners (temp data dir) |
| Tools: network | ss, lsof connections, Windows connections JSON, ping ms, DNS lookup, resolv.conf, macOS/Windows gateway+DNS parsers, baseline compare | all 5 CI runners (parsers); smoke runs `net --json` |
| Tools: disk trend | NVMe/ATA smartctl JSON, scan list, Windows counter JSON, evaluate degradation warnings, record/load history | all 5 CI runners (temp data dir) |
| Tools: sessions | lazy creation, hook de-dup, list/resolve/prefix ambiguity, rollback with tweak journal + quarantine, dry-run preview changes nothing | all 5 CI runners |
| Quarantine explicit picks | restore into personal folder allowed, protected roots rejected, tamper and link guards still active | all 5 CI runners |
| Smoke | `about`, `report`, `backups list`, `settings` (read + write in temp data dir), `install` catalogue + preview, `doctor --json` security block, `tweaks export/import` headless; all ten Tools commands with JSON shape checks in `.smoke-data`; About, Settings, Install, Security snapshots, Tools tab loop and Tools manifest pane snapshot | CI smoke step on every OS |
| Update check | no automated live call (kept offline by design); manual check documented below | manual |

The live update check was also run manually on Windows 11 ARM64 against v2.2.0 during development
(`newer: false`, correct asset `broom-windows-arm64.zip`). The plan for the next release: build the
tag, let the workflow attest the files, then test `broom update --yes` from the previous release
and confirm the output shows `Build provenance attestation: verified` with `gh` signed in, that the
running exe is replaced after Broom exits on Windows, and that a modified local checksum file makes
the update abort with the old binary still in place (the failure paths are already covered offline
by `update::pipeline_tests`).

---

## 5. Release engineering

Broom uses [Semantic Versioning](https://semver.org/) and
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The release workflow triggers on `v*.*.*`
tags. It refuses tags that do not match `Cargo.toml`.

### 5.1 Pipeline

1. **Build matrix.** Windows x64 and ARM64 zip, macOS universal `.dmg` and tar.gz, Linux x64/ARM64
   tar.gz, `.deb`, `.rpm`. Each job uploads artifacts.
2. **Publish job.** Downloads all artifacts, creates `SHA256SUMS.txt`, checks version against tag,
   takes release notes from `CHANGELOG.md`, attests all files with build provenance
   (`dist/*`), and creates the GitHub release with `--verify-tag`.
3. **Assets.** Every published binary archive is covered by the checksum file and the attestation.
   The one-line installers verify the SHA-256 before installing.

### 5.2 Best practices applied

- Actions are pinned to full commit SHAs with the version in a comment.
- `permissions` are minimal; the publish job adds only `id-token: write` and `attestations: write`
  for the attestation step.
- `persist-credentials: false` on every checkout.
- Tags are never moved or reused. A broken release gets a new patch version; a severely broken
  release can be marked as pre-release so `releases/latest` does not point at it, followed by a fix.
- The changelog section is the single source for release notes; the workflow fails if it is
  missing.
- Build provenance replaces a paid code-signing certificate for origin verification. Windows
  SmartScreen may still warn because the `.exe` is not Authenticode-signed; README and SECURITY
  explain this and point to checksum + attestation verification.

### 5.3 Maintainer checklist

See [CONTRIBUTING.md](../CONTRIBUTING.md), section *Releases*. Changes in this branch add:

- `cargo test -- --test-threads=1` covers the modules, the fixes, settings/effects, the expanded
  About data, report sanitizing, doctor security parsing, install plan matrices, uninstall timeouts
  and the offline update pipeline integration test.
- Smoke test additions must stay offline (no live update call).
- After publishing a release with attestations, run the manual update verification described in
  section 4 (including the Windows after-exit swap) and note the result in the release PR.
- Settings/effects changes must stay deterministic functions of the TUI tick so snapshots remain
  stable; new credits, crates or licenses belong in `src/about.rs` and `THIRD-PARTY-NOTICES.md`.
- Changes in this branch add ten Tools modules with pure parsers, the Tools tab, session hooks and
explicit quarantine restore; CI smoke tests every new command and the Tools pane. Keep new Tools
read-only unless an action is confirmed or `--yes` is given, and document data files in section 3.4
and `docs/TOOLS.md`.

---

## 6. Documentation standards

- Every user-visible change: a line under `## [Unreleased]` in `CHANGELOG.md` (Added / Changed /
  Fixed / Security), README command or feature text, and docs where the detail belongs.
- Security-relevant behavior changes go into this file (decisions + properties) and `SECURITY.md`.
- New modules carry a short `//!` module comment that states the guarantee they uphold.
- Tests document the promise they protect; names read as sentences (`failed_undo_keeps_journal_entry`).
- Releases update version in `Cargo.toml`, move the changelog section, update the compare links and
  check that README download links still match the artifact names.
