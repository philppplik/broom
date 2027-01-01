Target {{installer_target}}
Unicode {{unicode}}
ManifestDPIAware true
; Add in `dpiAwareness` `PerMonitorV2` to manifest for Windows 10 1607+ (note this should not affect lower versions since they should be able to ignore this and pick up `dpiAware` `true` set by `ManifestDPIAware true`)
; Currently undocumented on NSIS's website but is in the Docs folder of source tree, see
; https://github.com/kichik/nsis/blob/5fc0b87b819a9eec006df4967d08e522ddd651c9/Docs/src/attributes.but#L286-L300
; https://github.com/tauri-apps/tauri/pull/10106
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  ; Set the compression algorithm. We default to LZMA.
  SetCompressor /SOLID "{{compression}}"
!endif

; Keep above !include to stay ahead of any plugin command
; see https://github.com/tauri-apps/tauri/pull/15422#discussion_r3289239624
{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "FileAssociation.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "Win\RestartManager.nsh"
!include "StrFunc.nsh"
${StrCase}
${StrLoc}

; Broom One custom template: StrRep for PATH handling + variables normally
; declared by the stock NSIS includes/pages that this template replaces.
${Using:StrFunc} StrRep
${Using:StrFunc} UnStrRep
${Using:StrFunc} UnStrLoc
Var ExistingVersionKind
Var Webview2DownloadResult
Var Webview2InstallExitCode
Var DeleteAppDataCheckboxState

; The tauri directory, i.e. the one holding `tauri.conf.json`. Defined here
; rather than with the other defines below because the installer hooks are
; included on the next line and a hook can only use what is already defined,
; and pointing at a file kept next to the config is what a hook needs it for:
;   !define MUI_UNICON "${TAURIDIR}\nsis\uninstall.ico"
{{#if tauri_dir}}
!define TAURIDIR "{{tauri_dir}}"
{{/if}}

{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define LICENSE "{{license}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define UNINSTALLERHEADERIMAGE "{{uninstaller_header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define DISPLAYLANGUAGESELECTOR "{{display_language_selector}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define WINDOWSUNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define UNINSTKEY "${WINDOWSUNINSTKEY}\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"

# additional plugins
;
; Keep above the includes below, they use plugin commands
!addplugindir "${ADDITIONALPLUGINSPATH}"

; Command line arguments without the executable path
Var InstallerArgs

; Command line flags, set to 1 when the flag was passed to the installer
Var PassiveMode    ; /P
Var UpdateMode     ; /UPDATE
Var NoShortcutMode ; /NS

; Start menu folder picked in the start menu page,
; also used by the uninstaller to find the shortcut to delete
Var AppStartMenuFolder

; Uninstall registry key of a previous WiX installation,
; empty when we are not migrating away from WiX
Var WixUninstallKey

; Install directory of a previous installation, read from the registry
Var PreviousInstallDir

; Main binary name of a previous installation, read from the registry.
; We used to use the product name as main binary name,
; so this is not necessarily `${MAINBINARYNAME}.exe`
Var OldMainBinaryName

; Install directory passed with `/D=`, empty if there is none.
; Kept because `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
Var CmdLineInstallDir

; Version of a previous installation, empty if there is none
Var ExistingVersion

; How ${VERSION} compares to the version of a previous installation,
; 0 if equal, 1 if we are upgrading and -1 if we are downgrading
Var VersionCompareResult

; Macros and variables only, with no instructions and no dependency on installer
; state, so that they stay safe to include from anywhere in a template
!include "console.nsh"
!include "context.nsh"
!include "dpi.nsh"
!include "process.nsh"
!include "shell.nsh"

; Functions built on top of the macros above
!include "shortcuts.nsh"

; ---------------------------------------------------------------- Broom One custom UI
!include LogicLib.nsh
!define MUI_CUSTOMFUNCTION_GUIINIT BroomOnGuiInit
!define MUI_UNINSTALLER
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.BroomOnUnGuiInit
!include nsDialogs.nsh
!include WinMessages.nsh
!define BROOM_NSIS "${TAURIDIR}\nsis"
Icon "${BROOM_NSIS}\installer.ico"
UninstallIcon "${BROOM_NSIS}\installer.ico"
!include "${BROOM_NSIS}\broom-vars.nsh"
!include "${BROOM_NSIS}\broom-work.nsh"
!include "${BROOM_NSIS}\broom-ui.nsh"
!include "${BROOM_NSIS}\broom-unui.nsh"

Name "${PRODUCTNAME}"
BrandingText "${COPYRIGHT}"
OutFile "${OUTFILE}"

; We don't actually use this value as default install path,
; it's just for nsis to append the product name folder in the directory selector
; https://nsis.sourceforge.io/Reference/InstallDir
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

; Uninstaller signing command
!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

; Handle install mode, `perUser`, `perMachine` or `both`
!if "${INSTALLMODE}" == "perMachine"
  RequestExecutionLevel admin
!endif

!if "${INSTALLMODE}" == "currentUser"
  RequestExecutionLevel user
!endif

!if "${INSTALLMODE}" == "both"
  !define MULTIUSER_MUI
  !define MULTIUSER_INSTALLMODE_INSTDIR "${PRODUCTNAME}"
  !define MULTIUSER_INSTALLMODE_COMMANDLINE
  !if "${ARCH}" == "x64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !else if "${ARCH}" == "arm64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !endif
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTKEY}"
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "CurrentUser"
  !define MULTIUSER_INSTALLMODEPAGE_SHOWUSERNAME
  !define MULTIUSER_INSTALLMODE_FUNCTION SetMultiUserInstallLocation
  !define MULTIUSER_EXECUTIONLEVEL Highest
  !include MultiUser.nsh
!endif

; Installer icon, unless an installer hook already defined one
!if "${INSTALLERICON}" != ""
  !ifndef MUI_ICON
    !define MUI_ICON "${INSTALLERICON}"
  !endif
!endif

; Installer sidebar image
!if "${SIDEBARIMAGE}" != ""
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!endif

; Enable header images for installer and uninstaller pages when either image is configured.
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!else if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!endif

; Installer header image
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"
!endif

; Uninstaller header image
!if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_UNBITMAP "${UNINSTALLERHEADERIMAGE}"
!endif

; Uninstaller icon, unless an installer hook already defined one
!if "${UNINSTALLERICON}" != ""
  !ifndef MUI_UNICON
    !define MUI_UNICON "${UNINSTALLERICON}"
  !endif
!endif

; Define registry key to store installer language
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${MANUPRODUCTKEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

; ---------------------------------------------------------------- Broom One pages
; The stock MUI pages are replaced by the custom dark pages (broom-ui.nsh / broom-unui.nsh).
Page custom PageWelcome PageLeaveWelcome
Page custom PageOptions PageLeaveOptions
Page custom PageProgress PageLeaveProgress
Page custom PageFinish PageLeaveFinish
Page instfiles AbortIfGui

; Uninstaller pages
UninstPage custom un.PageUniConfirm un.PageUniConfirmLeave
UninstPage custom un.PageUniProgress un.PageUniProgressLeave
UninstPage custom un.PageUniFinish
UninstPage instfiles un.AbortIfGuiUn


;Languages
; PageReinstall reads the misspelled `choowHowToInstall` as a fallback, and makensis warns
; about a language string that is read but never set, so default it to an empty string for
; every language. This runs before the language files are included, so a custom language
; file that only defines the old spelling overrides the default and the fallback shows its
; text. `0` as the language id means the language inserted right above.
; TODO: remove the `choowHowToInstall` fallback in a future major version
{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
LangString choowHowToInstall 0 ""
{{/each}}
!insertmacro MUI_RESERVEFILE_LANGDLL
{{#each language_files}}
  !include "{{this}}"
{{/each}}

Function .onInit
  InitPluginsDir
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/NS" $NoShortcutMode
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  !if "${DISPLAYLANGUAGESELECTOR}" == "true"
    !insertmacro MUI_LANGDLL_DISPLAY
  !endif

  !insertmacro SetContext

  ${If} $INSTDIR != "${PLACEHOLDER_INSTALL_DIR}"
    ; Remember the install dir passed with `/D=`,
    ; `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
    StrCpy $CmdLineInstallDir $INSTDIR
  ${Else}
    ; Broom One installs per user by default: %LOCALAPPDATA%\Programs\Broom
    !if "${INSTALLMODE}" == "perMachine"
      ${If} ${RunningX64}
        !if "${ARCH}" == "x64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else if "${ARCH}" == "arm64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else
          StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
        !endif
      ${Else}
        StrCpy $INSTDIR "$PROGRAMFILES\${PRODUCTNAME}"
      ${EndIf}
    !else if "${INSTALLMODE}" == "currentUser"
      StrCpy $INSTDIR "$LOCALAPPDATA\Programs\${PRODUCTNAME}"
    !endif

    Call RestorePreviousInstallLocation
  ${EndIf}

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_INIT
  !endif

  ; ---- Broom One: hero bitmap and fonts
  File "/oname=$PLUGINSDIR\hero-logo.bmp" "${BROOM_NSIS}\hero-logo.bmp"
  CreateFont $FontKicker "Segoe UI" 12 700
  CreateFont $FontHero "Segoe UI" 34 700
  CreateFont $FontH1 "Segoe UI" 22 700
  CreateFont $FontBody "Segoe UI" 14 400
  CreateFont $FontBold "Segoe UI" 14 700
  CreateFont $FontSmall "Segoe UI" 12 400
  CreateFont $FontMono "Consolas" 12 400

  ; ---- Broom One: data folder (%ProgramData%\Broom = the CLI's data_dir on Windows)
  SetShellVarContext all
  StrCpy $DataDir "$APPDATA\Broom"
  !insertmacro SetContext

  ; ---- Broom One: previous installation -> update flow
  StrCpy $IsUpdate 0
  StrCpy $ExistingVer ""
  ReadRegStr $ExistingVer SHCTX "${UNINSTKEY}" "DisplayVersion"
  ${If} $ExistingVer != ""
    StrCpy $IsUpdate 1
  ${EndIf}
  ${If} $UpdateMode = 1
    StrCpy $IsUpdate 1
  ${EndIf}
  ${If} $IsUpdate = 1
    StrCpy $UpdateMode 1
  ${EndIf}

  ; ---- Broom One: option defaults (also used by silent and passive installs)
  StrCpy $OptPath 0
  StrCpy $OptStartMenu 1
  StrCpy $OptDesktop 1
  StrCpy $OptAutorun 0
  ${If} $IsUpdate = 0
  ${AndIf} $PassiveMode = 0
  ${AndIfNot} ${Silent}
    StrCpy $OptPath 1
  ${EndIf}
  ${If} $IsUpdate = 1
    ; updates keep what the previous installation had
    StrCpy $OptPath 0
    ReadRegStr $0 HKCU "Environment" "Path"
    ${If} $0 != ""
      ${StrLoc} $1 $0 "$INSTDIR" ">"
      ${If} $1 != ""
        StrCpy $OptPath 1
      ${EndIf}
    ${EndIf}
    StrCpy $OptStartMenu 0
    StrCpy $OptDesktop 0
    ${If} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      StrCpy $OptStartMenu 1
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
      StrCpy $OptDesktop 1
    ${EndIf}
    StrCpy $OptAutorun 0
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    ${If} $0 != ""
      StrCpy $OptAutorun 1
    ${EndIf}
  ${EndIf}

  ; ---- Broom One: copy for the welcome, progress and finish pages
  ${If} $IsUpdate = 1
    ${If} $ExistingVer == "${VERSION}"
      StrCpy $WelcomeKicker "REINSTALL"
      StrCpy $WelcomeTitle "Reinstall Broom ${VERSION}"
      StrCpy $WelcomeLead "Broom ${VERSION} is already installed. Running setup again replaces the program files in place and keeps your data."
    ${Else}
      StrCpy $WelcomeKicker "UPDATE AVAILABLE"
      StrCpy $WelcomeTitle "Broom ${VERSION} is ready to install"
      StrCpy $WelcomeLead "Broom $ExistingVer will be updated to ${VERSION} in place. Updating keeps your settings, rules, quarantine and history."
    ${EndIf}
    StrCpy $WelcomeBody "What's new in ${VERSION}:$\r$\n• Broom remembers your tab, tool, dry-run state and window size$\r$\n• Cleaner navigation without numbers and without one-sided lines$\r$\n• Windows: app-drawn titlebar with Broom's own window controls$\r$\n• Fixed installer pages and startup on every Windows build"
    StrCpy $ProgPhase1 "Preparing update"
    StrCpy $ProgPhase2 "Updating Broom Desktop"
    StrCpy $ProgPhase3 "Updating uninstaller entry"
    StrCpy $ProgPhase4 "Refreshing shortcuts"
    StrCpy $ProgMeta2 "broom-desktop.exe · resources"
    StrCpy $ProgMeta3 "Apps && features entry · broom command"
    StrCpy $ProgMeta4 "Start menu · desktop · autostart"
  ${Else}
    StrCpy $WelcomeKicker "BROOM DESKTOP · ${VERSION}"
    StrCpy $WelcomeTitle "Install Broom"
    StrCpy $WelcomeLead "Clean junk, free up RAM, uninstall apps and diagnose your PC — from one app. Version ${VERSION} for Windows."
    StrCpy $WelcomeBody "• Broom Desktop — dashboard, clean, uninstall, tweaks, tools$\r$\n• Broom CLI companion (optional) — the broom command$\r$\n• About 70 MB on disk · MIT licence$\r$\n• No telemetry · no account · uninstalls cleanly"
    StrCpy $ProgPhase1 "Preparing installation"
    StrCpy $ProgPhase2 "Extracting Broom Desktop"
    StrCpy $ProgPhase3 "Registering uninstaller"
    StrCpy $ProgPhase4 "Creating shortcuts"
    StrCpy $ProgMeta2 "broom-desktop.exe · WebView2Loader.dll"
    StrCpy $ProgMeta3 "Apps && features entry · broom command"
    StrCpy $ProgMeta4 "Start menu · desktop · autostart"
  ${EndIf}

  ; Abort downgrades if they are disabled, in the modes that skip the GUI pages
  !if "${ALLOWDOWNGRADES}" == "false"
  ${If} ${Silent}
  ${OrIf} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    nsis_tauri_utils::SemverCompare "${VERSION}" $0
    Pop $VersionCompareResult
    ${If} $VersionCompareResult = -1
      ${If} ${Silent}
        !insertmacro WriteErrorToConsole "$(silentDowngrades)"
      ${Else}
        MessageBox MB_ICONSTOP "$(silentDowngrades)"
      ${EndIf}
      Abort
    ${EndIf}
  ${EndIf}
  !endif
FunctionEnd

; Broom One resizes and centres the wizard window (780 x 620 at 96 DPI) and paints it dark.
Function BroomOnGuiInit
  StrCpy $Scale 100
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  ${If} $0 > 0
    IntOp $Scale $0 * 100
    IntOp $Scale $Scale / 96
  ${EndIf}
  IntOp $1 780 * $Scale
  IntOp $1 $1 / 100
  IntOp $2 620 * $Scale
  IntOp $2 $2 / 100
  System::Call 'user32::GetSystemMetrics(i 0) i .r3'
  System::Call 'user32::GetSystemMetrics(i 1) i .r4'
  IntOp $5 $3 - $1
  IntOp $5 $5 / 2
  ${If} $5 < 0
    StrCpy $5 0
  ${EndIf}
  IntOp $6 $4 - $2
  IntOp $6 $6 / 2
  ${If} $6 < 0
    StrCpy $6 0
  ${EndIf}
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $5, i $6, i $1, i $2, i 0x4)'
  SetCtlColors $HWNDPARENT ${CLR_TEXT} ${CLR_BG}
  !insertmacro BROOM_LAYOUT_CHROME
FunctionEnd

; ---------------------------------------------------------------- Broom One work routines
; The GUI progress page calls these functions from its timer (broom-ui.nsh).
; `Section Install` below calls the same functions for silent and passive installs.

; Size of the installation in KB and the amount of files and directories
; it contains, only the size is used but `${GetSize}` needs all three

; Phase 2: copy the app files, register associations/deep links, write the uninstaller,
; store the install location and remember the main binary name.
Function BroomDoFiles
  SetOutPath $INSTDIR

  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif

  ; Copy main executable and the Common-Controls 6 manifest fallback for GNU builds
  File "${MAINBINARYSRCPATH}"
  File /a "/oname=${MAINBINARYNAME}.exe.manifest" "${BROOM_NSIS}\\broom-desktop.exe.manifest"

  ; Copy resources
  {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}

  ; Copy external binaries
  {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
  {{/each}}

  ; Create file associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      {{#with (association-description association.description ext) as |description| ~}}
         !insertmacro APP_ASSOCIATE "{{ext}}" "{{or association.name ext}}" "{{description}}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0" "Open with ${PRODUCTNAME}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      {{/with}}
    {{/each}}
  {{/each}}

  ; Register deep links
  {{#each deep_link_protocols as |protocol| ~}}
    WriteRegStr SHCTX "Software\\Classes\\{{protocol}}" "URL Protocol" ""
    WriteRegStr SHCTX "Software\\Classes\\{{protocol}}" "" "URL:${BUNDLEID} protocol"
    WriteRegStr SHCTX "Software\\Classes\\{{protocol}}\\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
    WriteRegStr SHCTX "Software\\Classes\\{{protocol}}\\shell\\open\\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  {{/each}}

  ; Create uninstaller
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Save $INSTDIR in registry for future installations
  WriteRegStr SHCTX "${MANUPRODUCTKEY}" "" $INSTDIR

  !if "${INSTALLMODE}" == "both"
    ; Save install mode to be selected by default for the next installation such as updating
    ; or when uninstalling
    WriteRegStr SHCTX "${UNINSTKEY}" $MultiUser.InstallMode 1
  !endif

  ; Remove old main binary if it doesn't match new main binary name
  ReadRegStr $OldMainBinaryName SHCTX "${UNINSTKEY}" "MainBinaryName"
  ${If} $OldMainBinaryName != ""
  ${AndIf} $OldMainBinaryName != "${MAINBINARYNAME}.exe"
    Delete "$INSTDIR\$OldMainBinaryName"
  ${EndIf}

  ; Save current MAINBINARYNAME for future updates
  WriteRegStr SHCTX "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"
FunctionEnd

; Phase 3: Add/Remove Programs entry, PATH entry and the `broom` command shim.
Function BroomDoRegister
  ; Registry information for add/remove programs
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" "1"

  ${GetSize} "$INSTDIR" "/M=uninstall.exe /S=0K /G=0" $InstalledSize $InstalledFileCount $InstalledDirCount
  IntOp $InstalledSize $InstalledSize + ${ESTIMATEDSIZE}
  IntFmt $InstalledSize "0x%08X" $InstalledSize
  WriteRegDWORD SHCTX "${UNINSTKEY}" "EstimatedSize" "$InstalledSize"

  !if "${HOMEPAGE}" != ""
    WriteRegStr SHCTX "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
  !endif

  ; `broom` command + per-user PATH entry
  ${If} $OptPath = 1
    Call BroomWriteShim
    Call BroomPathAdd
  ${Else}
    Delete "$INSTDIR\broom.cmd"
  ${EndIf}
FunctionEnd

; Phase 4: shortcuts and the optional autostart entry.
Function BroomDoShortcuts
  Call BroomCreateShortcuts
  Call BroomApplyAutorun

  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif
FunctionEnd

; Silent and passive installs run the sections; the GUI installer uses the timer pages.
Section Install
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  Call BroomEnsureWebView2
  ${If} $Wv2Failed = 1
    Abort "$(webview2AbortError)"
  ${EndIf}

  Call BroomDoFiles
  Call BroomDoRegister
  Call BroomDoShortcuts

  ; Auto close this page for passive mode
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; Arguments passed with the `/ARGS` flag,
; forwarded to the app when it is started by the installer

Function .onInstSuccess
  ; Check for `/R` flag only in silent and passive installers because
  ; the GUI installer has a toggle for the user to (re)start the app
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetParameters} $InstallerArgs
    ${GetOptions} $InstallerArgs "/R" $LaunchArgs
    ${IfNot} ${Errors}
      ${GetOptions} $InstallerArgs "/ARGS" $LaunchArgs
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$LaunchArgs"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  InitPluginsDir
  !insertmacro SetContext

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_UNINIT
  !endif

  !insertmacro MUI_UNGETLANGUAGE

  ${un.GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  ; Delete app data only when asked to; Broom keeps data by default
  StrCpy $DeleteAppDataCheckboxState 0
  ${GetOptions} $InstallerArgs "/DELETEAPPDATA" $DeleteAppDataCheckboxState
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}

  ; ---- Broom One uninstaller assets, fonts and data folder
  File "/oname=$PLUGINSDIR\hero-logo.bmp" "${BROOM_NSIS}\hero-logo.bmp"
  CreateFont $FontKicker "Segoe UI" 12 700
  CreateFont $FontHero "Segoe UI" 34 700
  CreateFont $FontH1 "Segoe UI" 22 700
  CreateFont $FontBody "Segoe UI" 14 400
  CreateFont $FontBold "Segoe UI" 14 700
  CreateFont $FontSmall "Segoe UI" 12 400
  CreateFont $FontMono "Consolas" 12 400

  SetShellVarContext all
  StrCpy $DataDir "$APPDATA\Broom"
  !insertmacro SetContext

  StrCpy $Scale 100
FunctionEnd

; Broom One uninstaller: same window size, dark background.
Function un.BroomOnUnGuiInit
  StrCpy $Scale 100
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  ${If} $0 > 0
    IntOp $Scale $0 * 100
    IntOp $Scale $Scale / 96
  ${EndIf}
  IntOp $1 780 * $Scale
  IntOp $1 $1 / 100
  IntOp $2 620 * $Scale
  IntOp $2 $2 / 100
  System::Call 'user32::GetSystemMetrics(i 0) i .r3'
  System::Call 'user32::GetSystemMetrics(i 1) i .r4'
  IntOp $5 $3 - $1
  IntOp $5 $5 / 2
  ${If} $5 < 0
    StrCpy $5 0
  ${EndIf}
  IntOp $6 $4 - $2
  IntOp $6 $6 / 2
  ${If} $6 < 0
    StrCpy $6 0
  ${EndIf}
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $5, i $6, i $1, i $2, i 0x4)'
  SetCtlColors $HWNDPARENT ${CLR_TEXT} ${CLR_BG}
  !insertmacro BROOM_LAYOUT_CHROME
FunctionEnd

; ---------------------------------------------------------------- Broom One uninstaller work
; The GUI uninstall pages call these functions from their timer (broom-unui.nsh).
; `Section Uninstall` below calls them for silent and passive uninstalls.

{{#if deep_link_protocols}}
; Command a deep link protocol is registered to open,
; used to check whether the protocol belongs to this app
Var DeepLinkCommand
{{/if}}

; Step 1: delete the app files, uninstaller and shortcuts.
Function un.BroomDoFiles
  !ifmacrodef NSIS_HOOK_PREUNINSTALL
    !insertmacro NSIS_HOOK_PREUNINSTALL
  !endif

  ; Delete the app directory and its content from disk
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.manifest"

  ; Delete resources
  {{#each resources}}
    Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}

  ; Delete external binaries
  {{#each binaries}}
    Delete "$INSTDIR\\{{this}}"
  {{/each}}

  ; Delete app associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      !insertmacro APP_UNASSOCIATE "{{ext}}" "{{or association.name ext}}"
    {{/each}}
  {{/each}}

  ; Delete deep links
  {{#each deep_link_protocols as |protocol| ~}}
    ReadRegStr $DeepLinkCommand SHCTX "Software\\Classes\\{{protocol}}\\shell\\open\\command" ""
    ${If} $DeepLinkCommand == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      DeleteRegKey SHCTX "Software\\Classes\\{{protocol}}"
    ${EndIf}
  {{/each}}

  ; Delete the broom command shim and the uninstaller
  Delete "$INSTDIR\broom.cmd"
  Delete "$INSTDIR\uninstall.exe"
  {{#each resources_ancestors}}
  RMDir /REBOOTOK "$INSTDIR\\{{this}}"
  {{/each}}
  RMDir "$INSTDIR"

  ; Remove shortcuts if not updating
  ${If} $UpdateMode <> 1
    !insertmacro DeleteAppUserModelId
    Call un.BroomRemoveShortcuts
  ${EndIf}
FunctionEnd

; Step 2 (GUI) / second half of Section Uninstall: registry, PATH, autostart, optional data.
Function un.BroomDoCleanup
  ; Remove registry information for add/remove programs
  !if "${INSTALLMODE}" == "both"
    DeleteRegKey SHCTX "${UNINSTKEY}"
  !else if "${INSTALLMODE}" == "perMachine"
    DeleteRegKey HKLM "${UNINSTKEY}"
  !else
    DeleteRegKey HKCU "${UNINSTKEY}"
  !endif

  ; Autostart entry and PATH entry are removed when not updating
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    Call un.BroomPathRemove
  ${EndIf}

  ; Delete app data if the user unticked "Keep my settings, rules and quarantine data"
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; Clear the install location $INSTDIR from registry
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"

    ; Clear the install language from registry
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"

    ; Remove rules/quarantine/settings and the WebView2 profile
    Call un.BroomDeleteData
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTUNINSTALL
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  !endif
FunctionEnd

; Silent and passive uninstalls run this section; the GUI uninstaller uses the timer pages.
Section Uninstall
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  Call un.BroomDoFiles
  ${If} $UpdateMode <> 1
    Call un.BroomPathRemove
  ${EndIf}
  Call un.BroomDoCleanup

  ; Auto close if passive mode or updating
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

!if "${INSTALLMODE}" == "both"
Function SetMultiUserInstallLocation
  ; MultiUser defaults to the installer's Program Files folder. Use the app's
  ; architecture when a native x64 installer contains a 32-bit application.
  !if "${ARCH}" == "x86"
    ${If} $MultiUser.InstallMode == "AllUsers"
      StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
    ${EndIf}
  !endif

  Call RestorePreviousInstallLocation
FunctionEnd
!endif

Function RestorePreviousInstallLocation
  ; Install dir passed with `/D=` takes precedence
  ${If} $CmdLineInstallDir != ""
    StrCpy $INSTDIR $CmdLineInstallDir
    Return
  ${EndIf}

  Call GetPreviousInstallLocation
  StrCmp $PreviousInstallDir "" +2 0
    StrCpy $INSTDIR $PreviousInstallDir
FunctionEnd

Function GetPreviousInstallLocation
  ; The registered uninstaller path does not depend on the publisher, which may
  ; have changed since the previous installation. Strip its surrounding quotes.
  ReadRegStr $PreviousInstallDir SHCTX "${UNINSTKEY}" "UninstallString"
  StrCpy $PreviousInstallDir $PreviousInstallDir -1 1
  ${GetParent} $PreviousInstallDir $PreviousInstallDir
FunctionEnd

Function Skip
  Abort
FunctionEnd

Function SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd
Function un.SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd
