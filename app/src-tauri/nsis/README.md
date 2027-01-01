# Broom One — custom Windows installer (NSIS)

Custom Tauri v2 NSIS template that replaces the stock wizard with the **Broom One**
design (full-bleed dark hero, Broom palette, one primary action per screen). It is
used by Tauri when `bundle.windows.nsis.template` points at `nsis/installer.nsi`.

## Files

| File | Role |
| --- | --- |
| `installer.nsi` | Main template (Tauri Handlebars placeholders preserved 1:1 from the stock `installer.nsi` of `@tauri-apps/cli` 2.13.1). Defines, pages, `.onInit`, GUI init, install/uninstall work, silent sections. |
| `broom-vars.nsh` | All script variables (included first). |
| `broom-work.nsh` | WebView2 runtime check/download, `broom` command shim + per-user PATH add/remove, autostart, shortcuts, data folder delete. |
| `broom-ui.nsh` | Installer pages: Welcome/Update, Options, Progress (timer-driven), Error state, Finish, window chrome layout. |
| `broom-unui.nsh` | Uninstaller pages: Confirm (remove/keep lists + "Keep my data" checkbox), Progress, Finish. |
| `hero-logo.bmp` | 112 px hero logo pre-composited on the page colour (`#0B0D15`). |
| `installer.ico` | Window/installer icon (copy of `app/src-tauri/icons/icon.ico`). |
| `broom-desktop.exe.manifest` | Common-Controls 6 manifest fallback shipped next to the exe by the installer and the portable zip (GNU builds cannot embed it through the local `windres` shim). |

## Wiring (tauri.conf.json)

```json
"bundle": {
  "windows": {
    "nsis": {
      "template": "nsis/installer.nsi"
    }
  }
}
```

The template references its includes and assets through `${TAURIDIR}\nsis\...`
(`TAURIDIR` is the `src-tauri` folder that Tauri always provides to the template),
so it works from any build directory.

## Screens and states

- **Welcome** — hero logo, "Install Broom", feature list, one primary button.
  With an existing installation (registry `DisplayVersion`) the same page becomes
  **Update available / Reinstall** with the "What's new" list and `Later` / `Install update`.
- **Options** — install folder (`%LOCALAPPDATA%\Programs\Broom` by default) with
  `Change…` (folder picker), checkboxes: add `broom` to PATH, Start menu shortcut,
  desktop shortcut, launch at sign-in. Live validation: write test + free-space check
  with an inline warning; `Install Broom` is disabled while the folder is not usable.
- **Progress** — dark page with four phases, custom progress bar, step text and %.
  The work runs from an `nsDialogs` timer (`OnInstallTick`) in four steps:
  prepare (WebView2) → copy files + uninstaller → registry/PATH/shim → shortcuts/autostart.
- **Error** — inline dark error panel on the progress page:
  WebView2 download failure (`net`), extraction failure (`files`), generic. Actions:
  `Retry` (native Back, returns to Options/Welcome) and `Cancel`.
- **Finish** — "Broom is installed" / "Broom is up to date", `Launch Broom now` checkbox
  that switches the primary button between `Launch Broom` and `Done`.
- **Uninstall** — confirm page with "WILL BE REMOVED" / "KEPT ON THIS PC" lists and a
  **Keep my settings, rules and quarantine data** checkbox (default: keep), progress
  page with three phases, error panel if files stay locked, done page.
- **Silent / passive** — `/S` and `/P` skip the custom pages; `Page instfiles` (skipped in
  GUI mode) runs `Section Install` / `Section Uninstall`, which call the same work functions.
  Flags kept: `/P`, `/NS`, `/UPDATE`, `/D=`, `/DELETEAPPDATA`, `/R`, `/ARGS`.

Data folder: Broom's data dir on Windows is `%ProgramData%\Broom` (the CLI's `data_dir`).
Uninstalling without "Keep my data" removes it plus the WebView2 profile
(`%APPDATA%\com.broom.desktop`, `%LOCALAPPDATA%\com.broom.desktop`).

## Look

Window: 780 × 620 px at 96 DPI, scaled and centred by DPI, dark `#0B0D15`, text
`#CDB2AA`, bright `#F3F6FF`, accents `#7EA8E8` / `#E0B278`. Segoe UI via `CreateFont`,
native Back/Next/Cancel buttons re-labelled and positioned in a bottom strip.
The page dialog fills the client area minus that strip (`BROOM_LAYOUT_CHROME`).

## Building / checking

- Real build: `cd app && npx --yes @tauri-apps/cli@2 build --bundles nsis`
  (requires the parent config entry above).
- The template was compile-checked with the NSIS 3.13 copy Tauri downloads
  (`%LOCALAPPDATA%\tauri\NSIS-3.13\makensis.exe`): rendered with the stock values and
  compiled to a working setup exe with zero errors (only unused stock helper warnings).
- Verified on Windows 11 ARM64 (GNU-built 3.7.1 bundle): silent install to `%LOCALAPPDATA%\Programs\Broom`, update flow in the GUI (welcome, progress, finish), manifest installed beside `broom-desktop.exe`, and the installed app starts without the `TaskDialogIndirect` entry-point error. Uninstall removes the manifest again.
