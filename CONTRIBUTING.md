# Contributing to Broom

Thanks for helping keep computers tidy! 🧹

## Setup

```bash
git clone https://github.com/philppplik/broom && cd broom
cargo run -- --dry-run          # TUI, nothing is changed
cargo test -- --test-threads=1  # includes real deletion/junction/undo tests in temp folders
cargo clippy && cargo fmt
```

Windows needs the Visual Studio C++ build tools; macOS needs the Xcode command line tools.
Cross-check other platforms without running them: `rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin`
then `cargo check --target <triple>`.

Look at any screen without a terminal: `cargo run -- --dry-run snapshot --tab tweaks --keys "Right,b"`.

New commands to try locally (all read-only or dry-run): `cargo run -- about`, `cargo run -- report`,
`cargo run -- backups list`, `cargo run -- settings`, `cargo run -- install`, `cargo run -- install firefox`,
`cargo run -- tweaks export --out /tmp/profile.json`,
and `cargo run -- update` (one metadata request to GitHub; `--yes` installs an update and is only for
release testing). `cargo test -- --test-threads=1` also runs the offline update pipeline test: it
builds a fake release archive in the temp folder (zip via PowerShell on Windows, tar.gz on
Unix/macOS), serves it to the real downloader as a `file://` URL and checks download, SHA-256,
extraction, swap and every verification failure mode. It needs `curl` and `tar` (Unix) or
PowerShell (Windows), but no network. The engineering notes in [docs/ENGINEERING.md](docs/ENGINEERING.md)
describe the method, decisions, technical reference and test strategy for the features added in
this branch.

## Ground rules

Broom runs as administrator/root and deletes things. Every contribution must keep these guarantees:

1. **Dry run first.** Everything must respect `util::fs::dry()` and change nothing when it is true. Use the helpers
   (`fs::clear`, `fs::remove_file`, `fs::quarantine`, `reg::set`, `reg::delete_*`) - they already do.
2. **Never follow links.** Walk with `fs::walk_files` / delete with `fs::clear`. No `remove_dir_all` on folders that
   might contain junctions or symlinks.
3. **Registry changes go through `util::reg`** so they are exported to `.reg` first.
4. **Judge "missing" paths with `clean::windows_paths::path_missing`**, never with a bare `exists()`.
5. **No user data.** Documents, Downloads, Pictures, Videos, Music and cloud folders are off limits.
6. **No telemetry, no network** except what the user starts explicitly.
7. **Licenses.** Broom is MIT. Do not paste code, data or text from GPL / CC-BY-SA projects. MIT/Apache sources need an
   entry in `THIRD-PARTY-NOTICES.md`.

## Adding a cleaning item

In `src/clean/<os>.rs` (or `common.rs` if it works everywhere):

```rust
fn zoom_cache() -> Outcome {
    let mut o = Outcome::default();
    for h in util::profiles() {
        o += bfs::clear_all(h.join("AppData/Roaming/Zoom/data/Cache"));
    }
    o
}
// in items():
mk("zoom", "Browsers & apps", "Zoom cache", 2, Risk::Safe, "Rebuilt automatically.", zoom_cache),
```

Choose the tier honestly: **1** Quick = nothing anyone would miss · **2** Deep = rebuilt automatically or a small
convenience lost · **3** Nuclear = removes a way back.

## Adding a tweak

In `src/tweaks/catalog_<os>.rs`. Prefer registry / service / `defaults` / `gsettings` / `sysctl` ops: they get **exact undo**
for free. A PowerShell or command op makes the tweak "Script" or "None" undo - add an `undo` list where possible.

## Before opening a PR

- `cargo fmt --check`, `cargo clippy`, `cargo test -- --test-threads=1`
- Keep the smoke test offline and add new CLI commands there (`about`, `report`, `backups`, `settings`, `install` list/preview, `tweaks export/import` already are)
- Install catalogue data stays in `third_party/winutil/applications.json` (unmodified, pinned); new macOS/Linux package ids go into the `CROSS` table in `src/install.rs` and must exist as a winutil key (covered by a test)
- Uninstaller jobs must keep the no-kill rule: timeouts only stop waiting, and the vendor wizard is offered only after a silent attempt with the program still installed
- New TUI prefs go into `src/settings.rs`; effects live in `src/tui/fx.rs` and must stay deterministic functions of the tick (headless snapshots depend on it)
- Run your change once with `--dry-run` and once for real in a VM or on a test machine
- Update `docs/ENGINEERING.md` when a decision, guarantee or format changes
- Regenerate docs if you changed catalogs (see the generator notes at the top of `docs/CLEAN.md` / `docs/TWEAKS.md`)
- Add a line to `CHANGELOG.md` under *Unreleased*

## Releases

Releases follow [Semantic Versioning](https://semver.org/) and [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The release workflow builds Windows (x64/ARM64) zips, a universal macOS DMG, Linux tarballs and .deb/.rpm packages,
writes `SHA256SUMS.txt`, attests build provenance for every file with `actions/attest-build-provenance` (pinned
commit, `id-token: write` and `attestations: write` only in the publish job), takes the release notes from
`CHANGELOG.md` and publishes the GitHub release. Never move or delete a published tag; if a release is broken,
publish a new patch version (or mark the broken one as pre-release first so `releases/latest` stays valid).

Maintainer checklist for a release `X.Y.Z`:

1. **Version and changelog.** Bump `version` in `Cargo.toml` (and descriptions if the feature set changed), move the
   `Unreleased` entries in `CHANGELOG.md` into a new `## [X.Y.Z] - YYYY-MM-DD` section, and update the compare links at
   the bottom of the changelog.
2. **Docs.** Update `README.md`, `docs/*.md` (including `docs/ENGINEERING.md` for decisions, formats and
   guarantees) and `.github/ISSUE_TEMPLATE/` placeholders for user-visible changes. Security-relevant fixes go
   into the `Security` section of the changelog.
3. **Checks locally.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test -- --test-threads=1`,
   and a dry-run smoke test of every CLI command (`clean`, `freeup`, `memory`, `tweaks list`, `applications`, `doctor`,
   `about`, `report`, `backups list`, `settings`, `install`, `install firefox`, `tweaks export`/`import`). Cross-check other platforms with
   `cargo check --target x86_64-unknown-linux-gnu` and `--target aarch64-apple-darwin`. Never run `broom update --yes`
   against a published release from a dev checkout unless you are specifically testing the update path.
4. **Pull request.** Commit on a branch, open a PR, and wait until **CI** (format, tests on five platforms, clippy,
   release build, dry-run JSON smoke tests, headless snapshots of all seven tabs) and **CodeQL** are green.
   Squash-merge the PR (the repository only allows squash and rebase merges).
5. **Tag.** On the merged `main` commit create an annotated tag and push it:
   `git tag -a vX.Y.Z -m "Broom vX.Y.Z" && git push origin vX.Y.Z`.
6. **Release run.** Watch the Release workflow (`gh run watch`). It refuses tags that do not match `Cargo.toml`.
   After it finishes, verify on the release page that all assets are attached (two Windows zips, macOS DMG and tarball,
   Linux tarballs/.deb/.rpm, `SHA256SUMS.txt`), that the notes match the changelog, and that the release is marked
   *Latest* (needed by the `releases/latest/download/...` URLs in `scripts/install.sh` and `scripts/install.ps1`).
   Confirm the attestation step succeeded in the `publish` job log, then check one asset with
   `gh attestation verify <file> --repo philppplik/broom`.
   Update test: install the previous release on a test machine and run `broom update --yes`; it must report
   `SHA-256 verified` and `Build provenance attestation: verified` (with `gh` signed in) or `skipped` with a reason.
7. **Afterwards.** Confirm the CI run on `main` is green, check the CodeQL and Dependabot tabs for new findings, and
   keep the repository description and topics current.

Do not move or delete a published tag. If a release is broken, publish a new patch version.
