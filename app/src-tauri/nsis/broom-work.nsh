; Broom One (Windows) — shared work routines for the NSIS installer and uninstaller.
;
; The same functions run in two situations:
;   * GUI  : called step by step from the timer of the custom progress page (broom-ui.nsh).
;   * silent/passive : called from `Section Install` / `Section Uninstall`.
;
; This file is NOT rendered by Tauri (no handlebars here); it is included from the
; custom template after every define it needs is in place.

!define BROOM_WV2GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"


; ---------------------------------------------------------------- WebView2 runtime

; Makes sure the WebView2 runtime is present. Sets `$Wv2Failed` (and `$Wv2Result`
; for the error text) when the runtime is missing and cannot be installed.
Function BroomEnsureWebView2
  StrCpy $Wv2Result ""
  StrCpy $Wv2Failed 0
  ${If} ${RunningX64}
    ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${BROOM_WV2GUID}" "pv"
  ${Else}
    ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${BROOM_WV2GUID}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${BROOM_WV2GUID}" "pv"
  ${EndIf}
  ${If} $0 != ""
    Return
  ${EndIf}

  ; Updates skip the runtime download, same as the stock Tauri installer
  ${If} $UpdateMode = 1
    Return
  ${EndIf}

  StrCpy $Wv2Path ""
  !if "${INSTALLWEBVIEW2MODE}" == "downloadBootstrapper"
    Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    NSISdl::download /TIMEOUT=30000 "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    Pop $Wv2Result
    ${If} $Wv2Result != "success"
      StrCpy $Wv2Failed 1
      Return
    ${EndIf}
    StrCpy $Wv2Path "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  !else if "${INSTALLWEBVIEW2MODE}" == "embedBootstrapper"
    Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    File "/oname=$TEMP\MicrosoftEdgeWebview2Setup.exe" "${WEBVIEW2BOOTSTRAPPERPATH}"
    StrCpy $Wv2Path "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  !else if "${INSTALLWEBVIEW2MODE}" == "offlineInstaller"
    Delete "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
    File "/oname=$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe" "${WEBVIEW2INSTALLERPATH}"
    StrCpy $Wv2Path "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
  !endif

  ${If} $Wv2Path == ""
    Return
  ${EndIf}
  ExecWait '"$Wv2Path" ${WEBVIEW2INSTALLERARGS} /install' $0
  ${If} $0 <> 0
    StrCpy $Wv2Failed 1
    StrCpy $Wv2Result "exit code $0"
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- PATH + shim

; Appends $INSTDIR to the per-user PATH once and notifies the shell.
Function BroomPathAdd
  ReadRegStr $0 HKCU "Environment" "Path"
  ${If} $0 == ""
    StrCpy $0 "$INSTDIR"
  ${Else}
    ${StrLoc} $1 $0 "$INSTDIR" ">"
    ${If} $1 == ""
      StrCpy $0 "$0;$INSTDIR"
    ${EndIf}
  ${EndIf}
  WriteRegExpandStr HKCU "Environment" "Path" "$0"
  System::Call 'user32::SendMessageTimeoutW(p 0xFFFF, i 0x001A, p 0, w "Environment", i 2, i 3000, p 0)'
FunctionEnd

; Writes `broom.cmd` next to the app so `broom` starts Broom Desktop.
Function BroomWriteShim
  FileOpen $0 "$INSTDIR\broom.cmd" w
  ${If} $0 == ""
    Return
  ${EndIf}
  FileWrite $0 "@echo off$\r$\n"
  FileWrite $0 '"%~dp0${MAINBINARYNAME}.exe" %*$\r$\n'
  FileClose $0
FunctionEnd

; Per-user autostart entry (HKCU\...\Run) on or off.
Function BroomApplyAutorun
  ${If} $OptAutorun = 1
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe"'
  ${Else}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}
FunctionEnd

; Start menu and desktop shortcuts according to the user's choices.
Function BroomCreateShortcuts
  ${If} $NoShortcutMode = 1
    StrCpy $OptStartMenu 0
    StrCpy $OptDesktop 0
  ${EndIf}
  ${If} $OptStartMenu = 1
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  ${If} $OptDesktop = 1
    CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
    !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- uninstaller helpers

; Removes the start menu and desktop shortcut when they point at Broom.
Function un.BroomRemoveShortcuts
  !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $ShortcutTargetMatches
  ${If} $ShortcutTargetMatches = 1
    !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $ShortcutTargetMatches
  ${If} $ShortcutTargetMatches = 1
    !insertmacro UnpinShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
    Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}
FunctionEnd

; Removes $INSTDIR from the per-user PATH (only the exact entry, never a prefix).
Function un.BroomPathRemove
  ReadRegStr $0 HKCU "Environment" "Path"
  ${If} $0 == ""
    Return
  ${EndIf}
  ${UnStrLoc} $1 $0 "$INSTDIR" ">"
  ${If} $1 == ""
    Return
  ${EndIf}
  ${If} $0 == "$INSTDIR"
    StrCpy $0 ""
  ${Else}
    ${UnStrRep} $0 $0 ";$INSTDIR" ""
    StrCpy $2 "$INSTDIR;"
    StrLen $3 $2
    StrCpy $4 $0 $3
    ${If} $4 == "$2"
      StrCpy $0 $0 "" $3
    ${EndIf}
  ${EndIf}
  WriteRegExpandStr HKCU "Environment" "Path" "$0"
  System::Call 'user32::SendMessageTimeoutW(p 0xFFFF, i 0x001A, p 0, w "Environment", i 2, i 3000, p 0)'
FunctionEnd

; Deletes Broom's own settings, rules and quarantine data.
; Rule data lives in ProgramData\Broom (overridable with BROOM_DATA_DIR), the
; WebView2 profile sits in %APPDATA%\com.broom.desktop and %LOCALAPPDATA%\com.broom.desktop.
Function un.BroomDeleteData
  SetShellVarContext all
  RmDir /r "$APPDATA\Broom"
  RmDir /r "$APPDATA\${BUNDLEID}"
  SetShellVarContext current
  RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
  RmDir /r "$APPDATA\${BUNDLEID}"
FunctionEnd
