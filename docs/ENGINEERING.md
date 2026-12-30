# Broom engineering notes

This document records **how features were found**, **why they were built this way**, **how they work
technically**, **how they are tested**, and **how a release is prepared**. It is the reference for
maintainers and reviewers. User documentation lives in [README.md](../README.md) and the other files
in `docs/`.

Last update: 2026-12-30 (branch `fix/hunt`, after Broom 2.2.0).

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
| Auto-update in the background on start | 3 | 2 | 5 | 2 | 5 | Rejected: unexpected network traffic and binary replacement without an explicit command contradict "no telemetry, no network except what the user starts". |
| Code signing with a commercial certificate | 5 | 5 | 2 | 1 | 2 | Deferred: no certificate for a free project. Build provenance attestations (D2) give verifiable origin without a paid certificate. |
| Built-in task scheduler for clean runs | 3 | 3 | 4 | 2 | 2 | Deferred: touches OS schedulers with different semantics per OS and is not reversible in one place. |
| GUI or tray app | 2 | 4 | 1 | 2 | 2 | Rejected: Broom is a terminal tool; a GUI adds a large UI stack. |
| Cloud sync for tweak profiles | 2 | 2 | 1 | 1 | 3 | Rejected: needs a service, adds accounts and data leaving the machine. A JSON file (D5) is enough. |

The two bug fixes (D6, D7) were found during the earlier code hunt and were fixed here because they
undermine the safety promise directly: a lost journal entry can make a tweak impossible to undo, and
a prefix match can delete an unrelated kernel setting.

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
the "About the developer" block at the top of Backups -> About & credits. The README has a matching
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
user.

---

## 3. Technical reference

### 3.1 New and changed files

| File | Role |
|---|---|
| `src/about.rs` | Author/project constants, `info()` JSON, `text()` for CLI. |
| `src/update.rs` | Release metadata, version compare, SHA-256, checksum parsing, download, attestation check, archive extraction, binary swap. |
| `src/report.rs` | Doctor-backed support report, redaction, markdown rendering. |
| `src/backups.rs` | Quarantine/backup folder listing, label formatting, prefix resolution, safe purge. |
| `src/tweaks/profile.rs` | Tweak profile format, validation, resolution, save/load. |
| `src/main.rs` | New CLI commands, read-only classification, handlers, CLI definition test. |
| `src/tui/backups.rs` | Uses `crate::backups`; about block; purge via safe helper. |
| `src/tweaks/mod.rs` | Profile module, undo journal safety, sysctl exact key, tests. |
| `.github/workflows/release.yml` | Build provenance attestation for release files; notes mention verification. |
| `.github/workflows/ci.yml` | Offline smoke tests for the new commands and the About snapshot. |
| `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md` | User and maintainer documentation. |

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
```

Exit codes: `0` success; `1` runtime failure (network, checksum, write error); `2` usage or
validation error (unknown tweak/set/profile, missing ids, unknown profile ids in preview). Read-only
commands are excluded from automatic Windows elevation.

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
  |  gh attestation verify <archive> --repo philppplik/broom     -- if gh installed + signed in
  |    exit 0 -> verified, other -> abort, gh absent -> skipped
  v
  unpack to temp folder -> find broom(.exe) -> swap_binary(new, current_exe)
  |
  remove temp folder; old binary left as <name>.old if it is still locked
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

### 3.5 Safety and security properties

- `broom update` never runs in the background. It is the only command that downloads a binary, and
  only with `--yes`.
- Every downloaded asset is checked against the release checksum before extraction; a mismatch
  aborts with no file changes.
- Build provenance is verified when available; the result is always shown (verified / skipped /
  failed).
- Binary replacement is staged next to the target and renamed into place; on failure the previous
  binary is renamed back.
- `broom backups purge` refuses paths outside `data_dir/Quarantine`, respects dry run and uses the
  link-safe tree deletion.
- `broom report` never uploads data and redacts home folder, user folder name and host name.
- Imported tweak profiles are validated (`kind`, `format`, non-empty, deduplicated) and applied only
  through the normal journaled apply path.
- An undo that fails keeps the journal snapshot; nothing is removed from the journal before all
  restore ops succeeded.
- Sysctl edits affect only the exact key.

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
- The full update download and the positive attestation check need a future attested release; the
  current unit and smoke tests cover parsing, hashing, checksums, swap logic and the CLI, not a
  live download.

---

## 4. Test strategy

| Area | Tests | Where they run |
|---|---|---|
| About | author JSON fields, every bio line in text | all 5 CI runners |
| Update | SHA-256 vectors and padding boundaries, version parse/compare, checksum lookup, asset matrix, tag validation, binary swap | all 5 CI runners |
| Report | redaction, markdown structure and escaping, JSON shape | all 5 CI runners |
| Backups | list order/format, prefix resolution, restore round trip, purge, purge path guard | all 5 CI runners |
| Tweak profiles | round trip/dedupe, invalid files, known/unknown resolution, file save/load | all 5 CI runners |
| Undo safety | failed undo keeps journal, successful undo removes it, retry after fix | all 5 CI runners |
| Sysctl helper | exact-key replacement, append behaviour | all 5 CI runners (helper compiled under `cfg(test)`) |
| CLI | `clap` definition debug assert | all 5 CI runners |
| Smoke | `about`, `report`, `backups list`, `tweaks export/import` headless; About snapshot | CI smoke step on every OS |
| Update check | no automated live call (kept offline by design); manual check documented below | manual |

The live update check was also run manually on Windows 11 ARM64 against v2.2.0 during development
(`newer: false`, correct asset `broom-windows-arm64.zip`). The plan for the next release: build the
tag, let the workflow attest the files, then test `broom update --yes` from the previous release
and confirm the output shows `Build provenance attestation: verified` with `gh` signed in, plus
`checksum mismatch` behaviour with a modified local copy of the checksum file.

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

- `cargo test` covers the five new modules and the two fixes.
- Smoke test additions must stay offline (no live update call).
- After publishing a release with attestations, run the manual update verification described in
  section 4 and note the result in the release PR.

---

## 6. Documentation standards

- Every user-visible change: a line under `## [Unreleased]` in `CHANGELOG.md` (Added / Changed /
  Fixed / Security), README command or feature text, and docs where the detail belongs.
- Security-relevant behavior changes go into this file (decisions + properties) and `SECURITY.md`.
- New modules carry a short `//!` module comment that states the guarantee they uphold.
- Tests document the promise they protect; names read as sentences (`failed_undo_keeps_journal_entry`).
- Releases update version in `Cargo.toml`, move the changelog section, update the compare links and
  check that README download links still match the artifact names.
