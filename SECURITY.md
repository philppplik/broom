# Security Policy

Broom runs with administrator rights, so security reports are taken seriously.

## Supported versions

| Version | Supported |
|---|---|
| 3.0.x (latest release) | Yes |
| 2.3.x and older | No |

Only the latest release receives fixes.

## Reporting a vulnerability

**Please don't open a public issue.** Use GitHub's private reporting instead:
**[Report a vulnerability](https://github.com/philppplik/broom/security/advisories/new)**

Useful details:

- Broom version, OS and version (Windows build, macOS, Linux distro), architecture (x64 / ARM64)
- What was deleted or changed that shouldn't have been, or how the behavior could be abused
- The relevant lines from the log folder (`C:\ProgramData\Broom\Logs`, `~/Library/Application Support/Broom/Logs` on macOS, `~/.local/share/broom/Logs` on Linux)

You'll get a reply within 7 days. Fixes for confirmed issues are released as soon as possible and credited unless you prefer otherwise.

## Verifying a download or update

- Every release publishes `SHA256SUMS.txt` and a GitHub build provenance attestation for all files.
  Check with `sha256sum -c SHA256SUMS.txt` and `gh attestation verify <file> --repo philppplik/broom`.
- `broom update --yes` performs both checks before extracting or replacing anything: SHA-256 is
  mandatory, the attestation is verified when the GitHub CLI is installed and signed in to
  github.com (otherwise the update reports it as skipped). The attestation is pinned to the release
  workflow (`--signer-workflow philppplik/broom/.github/workflows/release.yml`). A failed check
  aborts the update, removes the temp download and leaves the installed binary untouched. On
  Windows the locked running `.exe` is swapped by a hidden helper right after Broom exits.
- `broom report` prints only to stdout or a file you name, and removes your home folder, data
  folder path, user name and computer name (also inside log lines). Review it before posting.
- `broom settings` only controls TUI effects and mouse capture in `data_dir/settings.json`; it does
  not change system settings, never enables network use, and dry run blocks changes.
- `broom install` reads only the embedded catalogue (winutil `applications.json`, MIT) offline. The
  network is used only after a confirmed dialog or `--yes`, the exact command is shown first, and
  Broom never requests administrator rights for an install: winget, Homebrew and flatpak run as the
  current user; `sudo apt-get` is executed visibly in the terminal. The Doctor security status is
  read-only (queries only) and never changes security settings or downloads definitions.
- Uninstall never force-closes an uninstaller process: on timeout Broom stops waiting and reports
  that the uninstaller may still be open. The vendor wizard fallback only starts a registered
  uninstall string after the user confirms it.
- Tools: Disk tree, Duplicates, File locks, Boot, Network and Disk trend only read data. Manifest
  restore, update radar commands and session rollback show the exact action and require a
  confirmation in the TUI or `--yes` in the CLI; dry run blocks them. Quarantine from Disk tree and
  Duplicates is link-safe, and restoring an explicit pick still rejects protected roots, paths
  outside the quarantine folder and tampered manifests. Session rollback restores backups and
  never deletes a backup set.

## What counts

- Deleting user data or system files outside the documented items
- Following junctions/symlinks during deletion
- Registry changes without a backup
- Anything that lets a non-admin user influence what Broom deletes as admin
- Memory cleaning that ignores dry run, trims the foreground app or system processes, or terminates processes
- Command injection in helper calls (e.g. uninstall strings, `osascript`, elevated relaunch)
- Update path manipulation: accepting a wrong asset/checksum, writing outside the target folder, replacing a binary without a verified checksum, continuing after a failed attestation, or accepting provenance from a workflow other than the release workflow
- Personal data (user name, host name, home path, data folder path) left in `broom report` output
- Network access or administrator elevation before a confirmed install, or an installer command
  that differs from the one shown in the preview
- Force-closing an uninstaller process, or a wizard fallback that starts without confirmation
- Doctor security status that changes settings or downloads signatures instead of only reading state

"It cleaned something I wanted to keep" is usually a regular bug or feature request, unless the item is documented as doing exactly that.
