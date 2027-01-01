; Broom One (Windows) — installer pages, dark theme and the timer-driven progress screen.
; Included from installer.nsi after the Tauri defines and broom-work.nsh.
; NOT processed by handlebars.

; ---------------------------------------------------------------- palette (NSIS colours are 0xBBGGRR)
!define CLR_BG      0x150D0B
!define CLR_PANEL   0x331D16
!define CLR_BORDER  0x5E3A2C
!define CLR_TEXT    0xCDB2AA
!define CLR_BRIGHT  0xFFF6F3
!define CLR_DIM     0xAA887E
!define CLR_ACCENT  0xE8A87E
!define CLR_ACCENT2 0x78B2E0
!define CLR_OK      0x8CC896
!define CLR_WARN    0x78B8E2
!define CLR_BAD     0x8C82E8

!define /ifndef SS_RIGHT   0x00000002
!define /ifndef IMAGE_BITMAP 0
!define /ifndef LR_LOADFROMFILE 0x00000010
!define /ifndef EM_SETREADONLY 0x00CF

; ---------------------------------------------------------------- variables




; ---------------------------------------------------------------- layout helpers
; $Scale is 100 at 96 DPI, 125 at 120 DPI, 150 at 144 DPI ... (set in .onGUIInit)
!macro _BSc value out
  IntOp ${out} ${value} * $Scale
  IntOp ${out} ${out} / 100
!macroend

; Scaled label, left aligned. Returns the control HWND in ${out}.
!macro BLabel x y w h text out
  !insertmacro _BSc ${x} $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc ${w} $R2
  !insertmacro _BSc ${h} $R3
  ${NSD_CreateLabel} $R0 $R1 $R2 $R3 "${text}"
  Pop ${out}
  SetCtlColors ${out} ${CLR_TEXT} ${CLR_BG}
!macroend

; Scaled label, centred text.
!macro BLabelC x y w h text out
  !insertmacro _BSc ${x} $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc ${w} $R2
  !insertmacro _BSc ${h} $R3
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_CENTER} 0 $R0 $R1 $R2 $R3 "${text}"
  Pop ${out}
  SetCtlColors ${out} ${CLR_TEXT} ${CLR_BG}
!macroend

; Scaled label, right aligned text.
!macro BLabelR x y w h text out
  !insertmacro _BSc ${x} $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc ${w} $R2
  !insertmacro _BSc ${h} $R3
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_RIGHT} 0 $R0 $R1 $R2 $R3 "${text}"
  Pop ${out}
  SetCtlColors ${out} ${CLR_TEXT} ${CLR_BG}
!macroend

; Themed checkboxes ignore SetCtlColors on Windows 11, so the box itself has no
; caption and the caption is a normal coloured label next to it.
!macro BCheck x y w h text out
  !insertmacro _BSc ${x} $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc 26 $R2
  !insertmacro _BSc ${h} $R3
  ${NSD_CreateCheckbox} $R0 $R1 $R2 $R3 ""
  Pop ${out}
  !insertmacro _BSc ${x} $R5
  !insertmacro _BSc 28 $R9
  IntOp $R5 $R5 + $R9
  !insertmacro _BSc ${y} $R6
  IntOp $R6 $R6 + 2
  !insertmacro _BSc ${w} $R7
  IntOp $R7 $R7 - $R9
  !insertmacro _BSc ${h} $R8
  ${NSD_CreateLabel} $R5 $R6 $R7 $R8 "${text}"
  Pop $R4
  SetCtlColors $R4 ${CLR_TEXT} ${CLR_BG}
  !insertmacro BFont $R4 $FontBody
!macroend

!macro BFont ctrl font
  SendMessage ${ctrl} ${WM_SETFONT} ${font} 1
!macroend

; Native wizard button helpers. ID 1 = Next, 2 = Cancel, 3 = Back.
!macro BtnSet id text
  GetDlgItem $R8 $HWNDPARENT ${id}
  SendMessage $R8 ${WM_SETTEXT} 0 "STR:${text}"
!macroend

!macro BtnVis id show
  GetDlgItem $R8 $HWNDPARENT ${id}
  ${If} ${show} = 1
    ShowWindow $R8 ${SW_SHOW}
  ${Else}
    ShowWindow $R8 ${SW_HIDE}
  ${EndIf}
!macroend

!macro BtnEn id enabled
  GetDlgItem $R8 $HWNDPARENT ${id}
  EnableWindow $R8 ${enabled}
!macroend

!macro BPageStart
  nsDialogs::Create 1018
  Pop $HwndUI
  ${If} $HwndUI == error
    Abort
  ${EndIf}
  SetCtlColors $HwndUI ${CLR_TEXT} ${CLR_BG}
!macroend

; ---------------------------------------------------------------- welcome page

Function PageWelcome
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro BPageStart

  ; hero logo (112 x 112 bitmap pre-composited on the page colour, scaled with DPI)
  !insertmacro _BSc 780 $R5
  !insertmacro _BSc 112 $R6
  IntOp $R5 $R5 - $R6
  IntOp $R5 $R5 / 2
  !insertmacro _BSc 30 $R8
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP} 0 $R5 $R8 $R6 $R6 ""
  Pop $R9
  StrCpy $R0 "$PLUGINSDIR\hero-logo.bmp"
  System::Call 'user32::LoadImage(p 0, t r10, i ${IMAGE_BITMAP}, i $R6, i $R6, i ${LR_LOADFROMFILE}) p .r7'
  SendMessage $R9 ${STM_SETIMAGE} ${IMAGE_BITMAP} $7

  !insertmacro BLabelC 40 154 700 20 "$WelcomeKicker" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabelC 30 176 720 54 "$WelcomeTitle" $R4
  !insertmacro BFont $R4 $FontHero
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  !insertmacro BLabelC 60 230 660 56 "$WelcomeLead" $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BLabelC 60 292 660 150 "$WelcomeBody" $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_TEXT} ${CLR_BG}

  !insertmacro BLabelC 60 452 660 20 "MIT licence · no telemetry · no account · clean uninstall" $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BtnVis 3 0
  !insertmacro BtnEn 1 1
  !insertmacro BtnVis 1 1
  ${If} $IsUpdate = 1
    !insertmacro BtnSet 1 "Install update"
    !insertmacro BtnSet 2 "Later"
  ${Else}
    !insertmacro BtnSet 1 "Install Broom"
    !insertmacro BtnSet 2 "Cancel"
  ${EndIf}

  nsDialogs::Show
FunctionEnd

Function PageLeaveWelcome
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ; asks to close Broom when it is running (update) and stops when closing fails
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
FunctionEnd

; ---------------------------------------------------------------- options page

Function OptionsValidate
  StrCpy $OptValid 1
  StrCpy $WarnText ""
  CreateDirectory "$INSTDIR"
  ClearErrors
  FileOpen $R0 "$INSTDIR\.broom-write-test" w
  ${If} ${Errors}
    StrCpy $OptValid 0
    StrCpy $WarnText "Broom cannot write to $INSTDIR. Choose another folder or check the permissions of that folder."
  ${Else}
    FileClose $R0
    Delete "$INSTDIR\.broom-write-test"
    ${DriveSpace} "$INSTDIR" "/D=F /S=M" $R0
    ${If} $R0 != ""
      ${If} $R0 < 120
        StrCpy $OptValid 0
        StrCpy $WarnText "Not enough space in $INSTDIR. Broom needs about 70 MB, but only $R0 MB are free. Choose another folder or free up space."
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ${If} $OptValid = 1
    ShowWindow $CtrlWarn ${SW_HIDE}
    !insertmacro BtnEn 1 1
  ${Else}
    ${NSD_SetText} $CtrlWarn "$WarnText"
    ShowWindow $CtrlWarn ${SW_SHOW}
    !insertmacro BtnEn 1 0
  ${EndIf}
FunctionEnd

Function OnChangeFolder
  nsDialogs::SelectFolderDialog "Pick a folder for Broom" "$INSTDIR"
  Pop $0
  ${If} $0 != error
    ${If} $0 != ""
      StrCpy $INSTDIR $0
      ${NSD_SetText} $CtrlDir "$INSTDIR"
      Call OptionsValidate
    ${EndIf}
  ${EndIf}
FunctionEnd

Function PageOptions
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  ; updates keep their folder and options, the page is skipped
  ${If} $IsUpdate = 1
    Abort
  ${EndIf}
  !insertmacro BPageStart

  !insertmacro BLabel 64 34 652 18 "STEP 2 OF 4" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabel 64 56 652 42 "Where should Broom go?" $R4
  !insertmacro BFont $R4 $FontH1
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  !insertmacro BLabel 64 104 652 48 "Pick a folder and what Broom should add. You can change all of this later in Settings." $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BLabel 64 150 300 14 "Install location" $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro _BSc 64 $R0
  !insertmacro _BSc 168 $R1
  !insertmacro _BSc 486 $R2
  !insertmacro _BSc 28 $R3
  ${NSD_CreateText} $R0 $R1 $R2 $R3 "$INSTDIR"
  Pop $CtrlDir
  SetCtlColors $CtrlDir ${CLR_BRIGHT} ${CLR_PANEL}
  !insertmacro BFont $CtrlDir $FontBody
  SendMessage $CtrlDir ${EM_SETREADONLY} 1 0

  !insertmacro _BSc 560 $R0
  !insertmacro _BSc 168 $R1
  !insertmacro _BSc 156 $R2
  !insertmacro _BSc 28 $R3
  ${NSD_CreateButton} $R0 $R1 $R2 $R3 "Change…"
  Pop $CtrlChange
  !insertmacro BFont $CtrlChange $FontBody
  ${NSD_OnClick} $CtrlChange OnChangeFolder

  !insertmacro BCheck 64 218 652 24 "Add broom to PATH — run Broom from a terminal" $CtrlChkPath
  !insertmacro BFont $CtrlChkPath $FontBody
  ${If} $OptPath = 1
    ${NSD_Check} $CtrlChkPath
  ${EndIf}

  !insertmacro BCheck 64 254 652 24 "Create a Start menu shortcut" $CtrlChkStart
  !insertmacro BFont $CtrlChkStart $FontBody
  ${If} $OptStartMenu = 1
    ${NSD_Check} $CtrlChkStart
  ${EndIf}

  !insertmacro BCheck 64 290 652 24 "Create a desktop shortcut" $CtrlChkDesk
  !insertmacro BFont $CtrlChkDesk $FontBody
  ${If} $OptDesktop = 1
    ${NSD_Check} $CtrlChkDesk
  ${EndIf}

  !insertmacro BCheck 64 326 652 24 "Launch Broom when I sign in" $CtrlChkAuto
  !insertmacro BFont $CtrlChkAuto $FontBody
  ${If} $OptAutorun = 1
    ${NSD_Check} $CtrlChkAuto
  ${EndIf}

  !insertmacro BLabel 64 378 652 44 "Broom keeps your rules, quarantine and settings in $DataDir. Nothing leaves this PC." $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BLabel 64 428 652 64 "" $CtrlWarn
  !insertmacro BFont $CtrlWarn $FontSmall
  SetCtlColors $CtrlWarn ${CLR_WARN} ${CLR_BG}
  ShowWindow $CtrlWarn ${SW_HIDE}

  !insertmacro BtnVis 3 1
  !insertmacro BtnSet 3 "Back"
  !insertmacro BtnVis 1 1
  !insertmacro BtnSet 1 "Install Broom"
  !insertmacro BtnSet 2 "Cancel"

  Call OptionsValidate
  nsDialogs::Show
FunctionEnd

Function PageLeaveOptions
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ${NSD_GetState} $CtrlChkPath $OptPath
  ${NSD_GetState} $CtrlChkStart $OptStartMenu
  ${NSD_GetState} $CtrlChkDesk $OptDesktop
  ${NSD_GetState} $CtrlChkAuto $OptAutorun
  ${If} $OptPath <> 0
    StrCpy $OptPath 1
  ${EndIf}
  ${If} $OptStartMenu <> 0
    StrCpy $OptStartMenu 1
  ${EndIf}
  ${If} $OptDesktop <> 0
    StrCpy $OptDesktop 1
  ${EndIf}
  ${If} $OptAutorun <> 0
    StrCpy $OptAutorun 1
  ${EndIf}
  Call OptionsValidate
  ${If} $OptValid = 0
    Abort
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- progress page

; Updates the phase state label: PhaseIdx (1..4), PhaseState (0 queued, 1 working, 2 done)
Function MarkPhase
  ${If} $PhaseIdx = 1
    StrCpy $R7 $PhState1
  ${ElseIf} $PhaseIdx = 2
    StrCpy $R7 $PhState2
  ${ElseIf} $PhaseIdx = 3
    StrCpy $R7 $PhState3
  ${Else}
    StrCpy $R7 $PhState4
  ${EndIf}
  ${If} $PhaseState = 0
    ${NSD_SetText} $R7 "queued"
    SetCtlColors $R7 ${CLR_DIM} ${CLR_BG}
  ${ElseIf} $PhaseState = 1
    ${NSD_SetText} $R7 "working…"
    SetCtlColors $R7 ${CLR_ACCENT} ${CLR_BG}
  ${Else}
    ${NSD_SetText} $R7 "done"
    SetCtlColors $R7 ${CLR_OK} ${CLR_BG}
  ${EndIf}
FunctionEnd

; Sets a phase row's state by calling MarkPhase with PhaseIdx/PhaseState.
!macro MARK id st
  StrCpy $PhaseIdx ${id}
  StrCpy $PhaseState ${st}
  Call MarkPhase
!macroend

; Create one phase row: title, meta and a right-aligned state label.
!macro PhRow idx y title meta stateVar
  !insertmacro _BSc 64 $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc 500 $R2
  !insertmacro _BSc 21 $R3
  ${NSD_CreateLabel} $R0 $R1 $R2 $R3 "${title}"
  Pop $R4
  !insertmacro BFont $R4 $FontBold
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}
  !insertmacro _BSc 23 $R5
  IntOp $R1 $R1 + $R5
  !insertmacro _BSc 18 $R3
  ${NSD_CreateLabel} $R0 $R1 $R2 $R3 "${meta}"
  Pop $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}
  !insertmacro _BSc 560 $R0
  !insertmacro _BSc ${y} $R1
  !insertmacro _BSc 156 $R2
  !insertmacro _BSc 18 $R3
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_RIGHT} 0 $R0 $R1 $R2 $R3 "queued"
  Pop ${stateVar}
  !insertmacro BFont ${stateVar} $FontSmall
  SetCtlColors ${stateVar} ${CLR_DIM} ${CLR_BG}
!macroend

Function UpdateProgressBar
  IntOp $R0 $BarW * $ShownPct
  IntOp $R0 $R0 / 100
  ${If} $R0 < 1
    StrCpy $R0 0
  ${EndIf}
  System::Call 'user32::SetWindowPos(p $BarFill, p 0, i 0, i 0, i $R0, i 0, i 0x16)'
  ${NSD_SetText} $LblPct "$ShownPct%"
FunctionEnd

Function PageProgress
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro BPageStart

  StrCpy $Step 0
  StrCpy $ShownPct 0
  StrCpy $TargetPct 0
  StrCpy $ProgDone 0
  StrCpy $DoneTicks 0
  StrCpy $ErrorActive 0

  ${If} $IsUpdate = 1
    StrCpy $ProgKicker "UPDATING"
    StrCpy $ProgTitle "Updating Broom to ${VERSION}"
    StrCpy $ProgMeta1 "Checking WebView2 runtime and the running app"
  ${Else}
    StrCpy $ProgKicker "INSTALLING"
    StrCpy $ProgTitle "Installing Broom ${VERSION}"
    StrCpy $ProgMeta1 "Checking WebView2 runtime and free space"
  ${EndIf}

  !insertmacro BLabel 64 34 652 18 "$ProgKicker" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabel 64 56 652 42 "$ProgTitle" $R4
  !insertmacro BFont $R4 $FontH1
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  !insertmacro BLabel 64 104 652 28 "This takes about 20 seconds. You can keep using your PC." $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro PhRow 1 158 "$ProgPhase1" "$ProgMeta1" $PhState1
  !insertmacro PhRow 2 204 "$ProgPhase2" "$ProgMeta2" $PhState2
  !insertmacro PhRow 3 250 "$ProgPhase3" "$ProgMeta3" $PhState3
  !insertmacro PhRow 4 296 "$ProgPhase4" "$ProgMeta4" $PhState4

  ; progress bar (track + fill) drawn from two coloured static controls
  !insertmacro _BSc 130 $BarX
  !insertmacro _BSc 372 $BarY
  !insertmacro _BSc 520 $BarW
  !insertmacro _BSc 8 $BarH
  !insertmacro _BSc 130 $R0
  !insertmacro _BSc 372 $R1
  !insertmacro _BSc 520 $R2
  !insertmacro _BSc 8 $R3
  ${NSD_CreateLabel} $R0 $R1 $R2 $R3 " " $R4
  Pop $TrackHwnd
  SetCtlColors $TrackHwnd ${CLR_PANEL} ${CLR_PANEL}
  ${NSD_CreateLabel} $R0 $R1 0 $R3 " " $R4
  Pop $BarFill
  SetCtlColors $BarFill ${CLR_ACCENT} ${CLR_ACCENT}

  !insertmacro BLabel 130 388 340 18 "$ProgMeta1" $LblStepText
  !insertmacro BFont $LblStepText $FontSmall
  SetCtlColors $LblStepText ${CLR_DIM} ${CLR_BG}
  !insertmacro BLabelR 480 388 170 18 "0%" $LblPct
  !insertmacro BFont $LblPct $FontSmall
  SetCtlColors $LblPct ${CLR_ACCENT} ${CLR_BG}

  ; error panel, hidden until something goes wrong
  !insertmacro BLabel 64 344 652 30 "" $ErrTitle
  !insertmacro BFont $ErrTitle $FontH1
  SetCtlColors $ErrTitle ${CLR_BAD} ${CLR_BG}
  ShowWindow $ErrTitle ${SW_HIDE}
  !insertmacro BLabel 64 382 652 60 "" $ErrBody
  !insertmacro BFont $ErrBody $FontBody
  SetCtlColors $ErrBody ${CLR_TEXT} ${CLR_BG}
  ShowWindow $ErrBody ${SW_HIDE}
  !insertmacro BLabel 64 446 652 46 "" $ErrCode
  !insertmacro BFont $ErrCode $FontMono
  SetCtlColors $ErrCode ${CLR_DIM} ${CLR_BG}
  ShowWindow $ErrCode ${SW_HIDE}
  !insertmacro BLabel 64 498 652 44 "" $ErrHint
  !insertmacro BFont $ErrHint $FontSmall
  SetCtlColors $ErrHint ${CLR_DIM} ${CLR_BG}
  ShowWindow $ErrHint ${SW_HIDE}

  !insertmacro BtnVis 1 0
  !insertmacro BtnEn 1 0
  !insertmacro BtnVis 3 0
  !insertmacro BtnEn 2 0
  !insertmacro BtnSet 2 "Cancel"

  ${NSD_CreateTimer} OnInstallTick 90
  nsDialogs::Show
FunctionEnd

Function PageLeaveProgress
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ${If} $ErrorActive = 1
    Return
  ${EndIf}
  ${If} $ProgDone <> 1
    Abort
  ${EndIf}
FunctionEnd

; Runs the installation while the progress page is visible. One step per caught-up bar.
Function OnInstallTick
  ${If} $ErrorActive = 1
    Return
  ${EndIf}
  ${If} $ProgDone = 1
    IntOp $DoneTicks $DoneTicks + 1
    ${If} $DoneTicks >= 4
      ${NSD_KillTimer} OnInstallTick
      !insertmacro BtnEn 2 1
      !insertmacro BtnVis 1 1
      !insertmacro BtnEn 1 1
      !insertmacro BtnSet 1 "Finish"
    ${EndIf}
    Return
  ${EndIf}
  ${If} $ShownPct < $TargetPct
    IntOp $ShownPct $ShownPct + 4
    ${If} $ShownPct > $TargetPct
      StrCpy $ShownPct $TargetPct
    ${EndIf}
    Call UpdateProgressBar
    Return
  ${EndIf}

  ${If} $Step = 0
    ; ---- phase 1: prepare
    StrCpy $Step 1
    !insertmacro MARK 1 1
    ${NSD_SetText} $LblStepText "$ProgMeta1"
    Call BroomEnsureWebView2
    ${If} $Wv2Failed = 1
      StrCpy $ErrorKind "net"
      Call ShowInstallError
      Return
    ${EndIf}
    !insertmacro MARK 1 2
    !insertmacro MARK 2 1
    StrCpy $TargetPct 18
  ${ElseIf} $Step = 1
    ; ---- phase 2: extract files + uninstaller
    StrCpy $Step 2
    ${NSD_SetText} $LblStepText "$ProgMeta2"
    Call BroomDoFiles
    ${IfNot} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      StrCpy $ErrorKind "files"
      Call ShowInstallError
      Return
    ${EndIf}
    !insertmacro MARK 2 2
    !insertmacro MARK 3 1
    StrCpy $TargetPct 54
  ${ElseIf} $Step = 2
    ; ---- phase 3: registry, PATH, shim
    StrCpy $Step 3
    ${NSD_SetText} $LblStepText "$ProgMeta3"
    Call BroomDoRegister
    !insertmacro MARK 3 2
    !insertmacro MARK 4 1
    StrCpy $TargetPct 80
  ${ElseIf} $Step = 3
    ; ---- phase 4: shortcuts and autostart
    StrCpy $Step 4
    ${NSD_SetText} $LblStepText "$ProgMeta4"
    Call BroomDoShortcuts
    !insertmacro MARK 4 2
    StrCpy $TargetPct 100
  ${ElseIf} $Step = 4
    StrCpy $Step 5
    StrCpy $ProgDone 1
    StrCpy $DoneTicks 0
    !insertmacro BtnEn 2 1
    !insertmacro BtnVis 1 1
    !insertmacro BtnEn 1 1
    !insertmacro BtnSet 1 "Finish"
    Return
  ${EndIf}
FunctionEnd

; Switches the progress page to its error state (dark panel + Retry/Back + Cancel).
Function ShowInstallError
  ${NSD_KillTimer} OnInstallTick
  StrCpy $ErrorActive 1
  ShowWindow $TrackHwnd ${SW_HIDE}
  ShowWindow $BarFill ${SW_HIDE}
  ShowWindow $LblStepText ${SW_HIDE}
  ShowWindow $LblPct ${SW_HIDE}

  ${If} $ErrorKind == "net"
    StrCpy $ErrorTitle "The WebView2 runtime could not be downloaded"
    StrCpy $ErrorBody "Broom Desktop runs on Microsoft Edge WebView2. The runtime is not installed on this PC and the download failed ($Wv2Result). Check your internet connection, then click Retry."
    StrCpy $ErrorCode "GET https://go.microsoft.com/fwlink/p/?LinkId=2124703 · $Wv2Result"
    StrCpy $ErrorHint "Nothing was installed yet. Retry goes back so you can try again; Cancel closes setup."
  ${ElseIf} $ErrorKind == "files"
    StrCpy $ErrorTitle "Broom could not be extracted to $INSTDIR"
    StrCpy $ErrorBody "Setup could not write the program files. The folder may be read-only, on a full drive, or blocked by security software."
    StrCpy $ErrorCode "extract failed · $INSTDIR · error 0x80070070 / access denied"
    StrCpy $ErrorHint "Retry goes back so you can pick another folder. Cancel closes setup."
  ${Else}
    StrCpy $ErrorTitle "Setup could not finish"
    StrCpy $ErrorBody "Something went wrong while installing Broom. Nothing is half-installed: run setup again to retry."
    StrCpy $ErrorCode "error 0x80004005 · $INSTDIR"
    StrCpy $ErrorHint "Retry goes back so you can try again; Cancel closes setup."
  ${EndIf}

  ${NSD_SetText} $ErrTitle "$ErrorTitle"
  ${NSD_SetText} $ErrBody "$ErrorBody"
  ${NSD_SetText} $ErrCode "$ErrorCode"
  ${NSD_SetText} $ErrHint "$ErrorHint"
  ShowWindow $ErrTitle ${SW_SHOW}
  ShowWindow $ErrBody ${SW_SHOW}
  ShowWindow $ErrCode ${SW_SHOW}
  ShowWindow $ErrHint ${SW_SHOW}

  !insertmacro BtnVis 1 0
  !insertmacro BtnVis 3 1
  !insertmacro BtnSet 3 "Retry"
  !insertmacro BtnEn 3 1
  !insertmacro BtnVis 2 1
  !insertmacro BtnEn 2 1
  !insertmacro BtnSet 2 "Cancel"
FunctionEnd

; ---------------------------------------------------------------- finish page

Function OnLaunchToggle
  ${NSD_GetState} $CtrlChkLaunch $0
  ${If} $0 == ${BST_CHECKED}
    !insertmacro BtnSet 1 "Launch Broom"
  ${Else}
    !insertmacro BtnSet 1 "Done"
  ${EndIf}
FunctionEnd

Function PageFinish
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro BPageStart

  !insertmacro _BSc 780 $R5
  !insertmacro _BSc 112 $R6
  IntOp $R5 $R5 - $R6
  IntOp $R5 $R5 / 2
  !insertmacro _BSc 40 $R8
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP} 0 $R5 $R8 $R6 $R6 ""
  Pop $R9
  StrCpy $R0 "$PLUGINSDIR\hero-logo.bmp"
  System::Call 'user32::LoadImage(p 0, t r10, i ${IMAGE_BITMAP}, i $R6, i $R6, i ${LR_LOADFROMFILE}) p .r7'
  SendMessage $R9 ${STM_SETIMAGE} ${IMAGE_BITMAP} $7

  ${If} $IsUpdate = 1
    !insertmacro BLabelC 40 164 700 20 "UPDATED" $R4
  ${Else}
    !insertmacro BLabelC 40 164 700 20 "DONE" $R4
  ${EndIf}
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  ${If} $IsUpdate = 1
    !insertmacro BLabelC 30 186 720 54 "Broom is up to date" $R4
  ${Else}
    !insertmacro BLabelC 30 186 720 54 "Broom is installed" $R4
  ${EndIf}
  !insertmacro BFont $R4 $FontHero
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  ${If} $IsUpdate = 1
    !insertmacro BLabelC 60 244 660 58 "Version ${VERSION} is installed. Everything you had stays: settings, rules, quarantine and history." $R4
  ${Else}
    !insertmacro BLabelC 60 244 660 58 "Version ${VERSION} is ready. Broom is in your Start menu and installed for your Windows account." $R4
  ${EndIf}
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro _BSc 290 $R0
  !insertmacro _BSc 322 $R1
  !insertmacro _BSc 26 $R2
  !insertmacro _BSc 26 $R3
  ${NSD_CreateCheckbox} $R0 $R1 $R2 $R3 ""
  Pop $CtrlChkLaunch
  ${NSD_Check} $CtrlChkLaunch
  ${NSD_OnClick} $CtrlChkLaunch OnLaunchToggle
  !insertmacro BLabel 320 324 400 24 "Launch Broom now" $R4

  !insertmacro BLabelC 60 368 660 22 "You can start Broom any time from the Start menu. Uninstall it from Apps && features." $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BtnVis 3 0
  !insertmacro BtnVis 2 0
  !insertmacro BtnVis 1 1
  !insertmacro BtnEn 1 1
  !insertmacro BtnSet 1 "Launch Broom"

  nsDialogs::Show
FunctionEnd

Function PageLeaveFinish
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ${NSD_GetState} $CtrlChkLaunch $0
  ${If} $0 == ${BST_CHECKED}
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
FunctionEnd

; The native instfiles page only runs the sections in passive mode.
; In GUI mode the timer above did the work, so the page is skipped.
Function AbortIfGui
  ${If} $PassiveMode <> 1
    Abort
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- window chrome layout
; Broom One owns the whole window: the page dialog is stretched over the client area
; minus a bottom strip, and the native Back/Next/Cancel buttons sit in that strip,
; right-aligned. Must run after the window was resized (BroomOnGuiInit / un.BroomOnUnGuiInit).
!macro BroomMoveBtn id
  GetDlgItem $7 $HWNDPARENT ${id}
  ${If} $7 <> 0
    System::Call 'user32::GetWindowRect(p $7, @r0)'
    System::Call '*$0(i.r1, i.r2, i.r3, i.r4)'
    System::Free $0
    IntOp $8 $3 - $1
    IntOp $9 $4 - $2
    IntOp $LayX $LayX - $8
    !insertmacro _BSc 14 $6
    IntOp $LayY $LayH - $9
    IntOp $LayY $LayY - $6
    System::Call 'user32::SetWindowPos(p $7, p 0, i $LayX, i $LayY, i 0, i 0, i 0x15)'
    !insertmacro _BSc 8 $6
    IntOp $LayX $LayX - $6
  ${EndIf}
!macroend

!macro BROOM_LAYOUT_CHROME
  System::Call 'user32::GetClientRect(p $HWNDPARENT, @r0)'
  System::Call '*$0(i, i, i.r1, i.r2)'
  System::Free $0
  StrCpy $LayW $1
  StrCpy $LayH $2
  !insertmacro _BSc 56 $6
  IntOp $LayPageH $LayH - $6
  ${If} $LayPageH < 100
    StrCpy $LayPageH 100
  ${EndIf}
  GetDlgItem $7 $HWNDPARENT 1018
  ${If} $7 <> 0
    System::Call 'user32::MoveWindow(p $7, i 0, i 0, i $LayW, i $LayPageH, i 1)'
  ${EndIf}
  !insertmacro _BSc 14 $8
  IntOp $LayX $LayW - $8
  !insertmacro BroomMoveBtn 2
  !insertmacro BroomMoveBtn 1
  !insertmacro BroomMoveBtn 3
!macroend
