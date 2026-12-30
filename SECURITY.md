# Security Policy

Broom runs with administrator rights, so security reports are taken seriously.

## Supported versions

| Version | Supported |
|---|---|
| 2.2.x (latest release) | ✅ |
| 2.1.x and older | ❌ |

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

## What counts

- Deleting user data or system files outside the documented items
- Following junctions/symlinks during deletion
- Registry changes without a backup
- Anything that lets a non-admin user influence what Broom deletes as admin
- Memory cleaning that ignores dry run, trims the foreground app or system processes, or terminates processes
- Command injection in helper calls (e.g. uninstall strings, `osascript`, elevated relaunch)
- Update path manipulation: accepting a wrong asset/checksum, writing outside the target folder, replacing a binary without a verified checksum, continuing after a failed attestation, or accepting provenance from a workflow other than the release workflow
- Personal data (user name, host name, home path, data folder path) left in `broom report` output

"It cleaned something I wanted to keep" is usually a regular bug or feature request, unless the item is documented as doing exactly that.
