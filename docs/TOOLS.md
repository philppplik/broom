# Tools reference

Broom 3.0 adds a **Tools** tab (key `8`) with ten helpers. Each one is also a CLI subcommand with
`--json` for scripts. The left list in the tab picks the tool; the right pane shows its data. `Esc`
returns focus to the list; the footer shows the keys of the selected tool.

Unless noted, a tool only reads data. Anything that changes files, installs updates or rolls back a
session shows a confirmation first in the TUI and needs `--yes` in the CLI; `--dry-run` (`F2`)
turns every action into a preview.

| # | Tool | CLI | Data file (in `data_dir`) |
|---|---|---|---|
| 1 | Disk tree | `broom tree [PATH] [--top N] [--json]` | — |
| 2 | Duplicates | `broom dupes [PATHS...] [--min-mb N] [--json]` | — |
| 3 | File locks | `broom locks PATH... [--json]` | — |
| 4 | Manifest | `broom manifest export [--out FILE] [--json]` · `list [--json]` · `restore [FILE] [--yes] [--json]` | `manifest.json` |
| 5 | Update radar | `broom outdated [APP] [--yes] [--json]` | — |
| 6 | Boot time | `broom boot [--json]` | — |
| 7 | History | `broom history [--record] [--json]` | `History/doctor-<unix>.json` |
| 8 | Network | `broom net [--save-baseline] [--json]` | `network-baseline.json` |
| 9 | Sessions | `broom sessions list [--json]` · `show ID [--json]` · `rollback ID [--yes] [--json]` | `Sessions/<id>.json` |
| 10 | Disk trend | `broom smart [--record] [--json]` | `smart-history.json` |

## 1. Disk tree

- Measures folder sizes and the largest files below a path (default: your home folder) without
  following junctions, symlinks or cloud placeholders. Folders are measured from real file sizes.
- TUI: `Enter` opens the selected folder, `Backspace` goes up, `q` moves the selected file or folder
  to quarantine after confirmation. Disk tree quarantine entries are marked as explicit user picks.
- Limits: measuring a large home folder takes time; results show the count so far.

## 2. Duplicates

- Groups files by size first, then compares a streaming SHA-256 (pure Rust, FIPS vectors tested).
  Default minimum size is 1 MiB; default roots are the home folder's user folders.
- TUI: `Space` marks a group, `a` marks all extra copies, `n` clears, `q` moves the marked extras to
  quarantine after confirmation. The first copy of a group is never marked automatically.
- Limits: only equal-size files are hashed; cloud placeholders and links are skipped.

## 3. File locks

- Shows which processes keep a path open and gives a short hint (for example a running Explorer or
  indexer).
- Windows uses the native Restart Manager (`RmStartSession`, `RmRegisterResources`, `RmGetList`);
  Linux and macOS parse `lsof` and fall back to `fuser`. The parsers are unit tested.
- Limits: Restart Manager reports user-mode holders; kernel locks are not listed. On Unix the tools
  must be installed.

## 4. Manifest

- `export` matches installed apps against the embedded install catalogue and writes
  `data_dir/manifest.json` (`kind: broom-manifest`, `format: 1`, platform, apps with key, name,
  installed_as). `--out FILE` writes somewhere else.
- `restore` checks each app on this PC: `already installed`, `installable` (with the exact plan) or
  `unavailable`. Without `--yes` it only prints the preview. With `--yes` (or confirmed in the TUI)
  Broom runs the same install plans as `broom install`.
- Limits: a manifest covers catalog apps only; apps that are not in the catalogue are not listed.

## 5. Update radar

- `outdated` asks the local package manager: `winget upgrade` (Windows), `brew outdated`
  (macOS), `flatpak remote-latest` and `apt list --upgradable` (Linux). Parsers are pure and tested.
- `outdated APP` previews the exact update command for that app (id or name match).
  `outdated APP --yes` runs it. The TUI confirms first and respects dry run.
- Limits: needs the package manager and its package lists; updates are not downloaded silently.

## 6. Boot time

- Windows reads the last eight boot events (Diagnostics-Performance event 100, boot, main path and
  post-boot time). Linux reads `systemd-analyze time` and `systemd-analyze blame`. macOS reports
  the last boot time only because macOS keeps no boot duration history.
- Shows the autostart load (enabled vs. total startup entries from the startup manager) and notes
  when no samples exist. Manage startup apps in Uninstall → Startup.

## 7. History

- `broom history --record` runs a doctor scan and saves score, counts, disk free space and the
  finding list under `data_dir/History/doctor-<unix>.json`. `broom history` lists snapshots and the
  trend (score, free space, new and resolved warnings).
- The TUI tool shows the latest snapshots and the diff to the previous one. Read-only scans never
  write a snapshot.

## 8. Network

- Checks: default gateway, gateway ping, configured DNS servers, `example.com` lookup and a TCP
  connection to `1.1.1.1:443`. Lists listening and established connections per process
  (`Get-NetTCPConnection`/`Get-NetUDPEndpoint` on Windows, `ss -tulpn` on Linux, `lsof -nP -i` on
  macOS).
- `--save-baseline` stores the result in `data_dir/network-baseline.json`; later runs show the diff
  (new or missing open ports/connections) in `baseline_diff`.
- This is the only tool that sends network probes (ping, DNS, one TCP dial) when opened.

## 9. Sessions

- A session collects every recorded change: applied/undone tweaks, registry backup sets and
  quarantine sets. Hooks in the tweak engine, registry backup and quarantine create the session file
  lazily on the first change, so read-only runs leave nothing behind. TUI runs start a new session;
  CLI runs group their changes in one session.
- `sessions rollback ID` (preview without `--yes`) undoes tweaks newest first, re-imports registry
  `.reg` backups and restores quarantine sets. It never deletes a backup set - it restores it.
  The preview respects dry run and changes nothing.
- Limits: registry import and tweak restore are platform-specific; steps that fail are reported per
  step and the report is `ok: false`. Already undone tweaks are skipped.

## 10. Disk trend

- Reads SMART values: `smartctl -j -a` on Linux/macOS (NVMe `percentage_used`, temperature,
  power-on hours, media errors; ATA attributes 5 = reallocated and 9 = power-on hours) and
  `Get-StorageReliabilityCounter` (Windows: wear, temperature, power-on hours, read/write errors).
  When neither is available it falls back to the Doctor's disk facts (model, media, health, wear,
  temperature).
- `--record` appends a sample to `data_dir/smart-history.json`. Trends compare the oldest stored
  sample per model with the current values.
- Warnings: wear rose by at least 3 percentage points, reallocated sectors rose, media errors rose,
  temperature at or above 65 °C, health `Failed`, or health changed to a non-healthy value.
- Limits: values require `smartctl` and permissions on Linux/macOS; Windows counters depend on the
  storage driver and may return null fields (shown as `-`). No thresholds are enforced on drives
  without telemetry.

## Safety rules

- Quarantine always uses the link-safe move. Explicit user picks from Disk tree and Duplicates can
  be restored into personal folders (for example Documents or Desktop), but restore still rejects
  protected roots, paths outside the quarantine folder and tampered manifests.
- Manifest restore, update commands and session rollback never run without a confirmation or
  `--yes`; `--dry-run` blocks them.
- No tool deletes files permanently. Quarantine sets are purged only through `broom backups purge`
  or Backups → Quarantine after confirmation.
