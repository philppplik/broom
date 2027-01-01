; Broom One (Windows) — uninstaller pages (dark theme, same look as the installer).
; Included from installer.nsi; uses the layout macros and colour defines from broom-ui.nsh.


!macro UPhRow y title meta stateVar
  !insertmacro BLabel 64 ${y} 500 20 "${title}" $R4
  !insertmacro BFont $R4 $FontBold
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}
  !insertmacro BLabel 64 ${y}+20 500 18 "${meta}" $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}
  !insertmacro BLabelR 560 ${y}+1 156 18 "queued" ${stateVar}
  !insertmacro BFont ${stateVar} $FontSmall
  SetCtlColors ${stateVar} ${CLR_DIM} ${CLR_BG}
!macroend

; ---------------------------------------------------------------- confirm page

Function un.PageUniConfirm
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  !insertmacro BPageStart

  !insertmacro _BSc 780 $R5
  !insertmacro _BSc 112 $R6
  IntOp $R5 $R5 - $R6
  IntOp $R5 $R5 / 2
  !insertmacro _BSc 26 $R8
  nsDialogs::CreateControl STATIC ${DEFAULT_STYLES}|${SS_BITMAP} 0 $R5 $R8 $R6 $R6 ""
  Pop $R9
  StrCpy $R0 "$PLUGINSDIR\hero-logo.bmp"
  System::Call 'user32::LoadImage(p 0, t r10, i ${IMAGE_BITMAP}, i $R6, i $R6, i ${LR_LOADFROMFILE}) p .r7'
  SendMessage $R9 ${STM_SETIMAGE} ${IMAGE_BITMAP} $7

  !insertmacro BLabel 64 140 652 18 "REMOVE BROOM" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabel 64 162 652 42 "Remove Broom from this PC" $R4
  !insertmacro BFont $R4 $FontH1
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  !insertmacro BLabel 64 210 652 48 "Broom removes the app and its shortcuts. Your rules, quarantine and settings are kept unless you turn that off." $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BLabel 64 270 320 150 "WILL BE REMOVED$\r$\n$\r$\n× Broom Desktop ${VERSION}$\r$\n× Start menu and desktop shortcuts$\r$\n× broom entry in PATH$\r$\n× Entry in Apps && features" $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_TEXT} ${CLR_BG}

  !insertmacro BLabel 400 270 320 150 "KEPT ON THIS PC$\r$\n$\r$\n- Your rules and protected paths$\r$\n- Quarantine sets and backups$\r$\n- Settings, history and profiles" $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_TEXT} ${CLR_BG}

  !insertmacro BCheck 64 430 652 26 "Keep my settings, rules and quarantine data in $DataDir" $CtrlChkKeep
  !insertmacro BFont $CtrlChkKeep $FontBody
  ${If} $DeleteAppDataCheckboxState = 0
    ${NSD_Check} $CtrlChkKeep
  ${EndIf}

  !insertmacro BLabel 64 466 652 46 "The default location for Broom's data is $DataDir. Tick the box above to keep it for a later reinstall." $R4
  !insertmacro BFont $R4 $FontSmall
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BtnVis 3 0
  !insertmacro BtnVis 1 1
  !insertmacro BtnEn 1 1
  !insertmacro BtnSet 1 "Remove Broom"
  !insertmacro BtnVis 2 1
  !insertmacro BtnSet 2 "Cancel"

  nsDialogs::Show
FunctionEnd

Function un.PageUniConfirmLeave
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ${NSD_GetState} $CtrlChkKeep $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $DeleteAppDataCheckboxState 0
  ${Else}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
  ; asks to close Broom when it is still running and stops when closing fails
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
FunctionEnd

; ---------------------------------------------------------------- progress page

Function un.ApplyUniPhase
  ${If} $PhaseIdx = 1
    StrCpy $R7 $PhState1
  ${ElseIf} $PhaseIdx = 2
    StrCpy $R7 $PhState2
  ${Else}
    StrCpy $R7 $PhState3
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

!macro UMARK id st
  StrCpy $PhaseIdx ${id}
  StrCpy $PhaseState ${st}
  Call un.ApplyUniPhase
!macroend

Function un.PageUniProgress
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
  StrCpy $UniPhase1 "Removing Broom Desktop"
  StrCpy $UniPhase2 "Removing shortcuts and PATH entry"
  StrCpy $UniPhase3 "Cleaning registry entries"
  StrCpy $UniMeta1 "broom-desktop.exe · resources"
  StrCpy $UniMeta2 "Start menu · desktop · broom command"
  StrCpy $UniMeta3 "Apps && features · autostart"

  !insertmacro BLabel 64 34 652 18 "UNINSTALLING" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabel 64 56 652 42 "Removing Broom" $R4
  !insertmacro BFont $R4 $FontH1
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  !insertmacro BLabel 64 104 652 28 "Broom removes the app files and its shortcuts. This takes a few seconds." $R4
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro UPhRow 158 "$UniPhase1" "$UniMeta1" $PhState1
  !insertmacro UPhRow 208 "$UniPhase2" "$UniMeta2" $PhState2
  !insertmacro UPhRow 258 "$UniPhase3" "$UniMeta3" $PhState3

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

  !insertmacro BLabel 130 388 340 18 "$UniMeta1" $LblStepText
  !insertmacro BFont $LblStepText $FontSmall
  SetCtlColors $LblStepText ${CLR_DIM} ${CLR_BG}
  !insertmacro BLabelR 480 388 170 18 "0%" $LblPct
  !insertmacro BFont $LblPct $FontSmall
  SetCtlColors $LblPct ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabel 64 344 652 30 "" $ErrTitle
  !insertmacro BFont $ErrTitle $FontH1
  SetCtlColors $ErrTitle ${CLR_BAD} ${CLR_BG}
  ShowWindow $ErrTitle ${SW_HIDE}
  !insertmacro BLabel 64 380 652 60 "" $ErrBody
  !insertmacro BFont $ErrBody $FontBody
  SetCtlColors $ErrBody ${CLR_TEXT} ${CLR_BG}
  ShowWindow $ErrBody ${SW_HIDE}
  !insertmacro BLabel 64 446 652 44 "" $ErrHint
  !insertmacro BFont $ErrHint $FontSmall
  SetCtlColors $ErrHint ${CLR_DIM} ${CLR_BG}
  ShowWindow $ErrHint ${SW_HIDE}

  !insertmacro BtnVis 1 0
  !insertmacro BtnEn 1 0
  !insertmacro BtnVis 3 0
  !insertmacro BtnEn 2 0
  !insertmacro BtnSet 2 "Cancel"

  ${NSD_CreateTimer} un.OnUninstallTick 90
  nsDialogs::Show
FunctionEnd

Function un.PageUniProgressLeave
  ${If} $PassiveMode = 1
    Return
  ${EndIf}
  ${If} $ProgDone <> 1
  ${AndIf} $ErrorActive = 0
    Abort
  ${EndIf}
FunctionEnd

Function un.UpdateUniBar
  IntOp $R0 $BarW * $ShownPct
  IntOp $R0 $R0 / 100
  ${If} $R0 < 1
    StrCpy $R0 0
  ${EndIf}
  System::Call 'user32::SetWindowPos(p $BarFill, p 0, i 0, i 0, i $R0, i 0, i 0x16)'
  ${NSD_SetText} $LblPct "$ShownPct%"
FunctionEnd

; Shows the uninstall error panel when files could not be removed.
Function un.UniShowError
  ${NSD_KillTimer} un.OnUninstallTick
  StrCpy $ErrorActive 1
  ShowWindow $TrackHwnd ${SW_HIDE}
  ShowWindow $BarFill ${SW_HIDE}
  ShowWindow $LblStepText ${SW_HIDE}
  ShowWindow $LblPct ${SW_HIDE}
  ${NSD_SetText} $ErrTitle "Some files of Broom could not be removed"
  ${NSD_SetText} $ErrBody "Files in $INSTDIR are still in use. Close Broom and any Explorer window that shows the Broom folder, then click Retry."
  ${NSD_SetText} $ErrHint "The uninstaller can be started again from Apps && features. Your data was not touched."
  ShowWindow $ErrTitle ${SW_SHOW}
  ShowWindow $ErrBody ${SW_SHOW}
  ShowWindow $ErrHint ${SW_SHOW}
  !insertmacro BtnVis 1 0
  !insertmacro BtnEn 1 0
  !insertmacro BtnEn 2 1
  !insertmacro BtnSet 2 "Close"
FunctionEnd

Function un.OnUninstallTick
  ${If} $ErrorActive = 1
    Return
  ${EndIf}
  ${If} $ProgDone = 1
    IntOp $DoneTicks $DoneTicks + 1
    ${If} $DoneTicks >= 4
      ${NSD_KillTimer} un.OnUninstallTick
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
    Call un.UpdateUniBar
    Return
  ${EndIf}

  ${If} $Step = 0
    StrCpy $Step 1
    !insertmacro UMARK 1 1
    ${NSD_SetText} $LblStepText "$UniMeta1"
    Call un.BroomDoFiles
    ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      StrCpy $UniError 1
      Call un.UniShowError
      Return
    ${EndIf}
    !insertmacro UMARK 1 2
    !insertmacro UMARK 2 1
    StrCpy $TargetPct 45
  ${ElseIf} $Step = 1
    StrCpy $Step 2
    ${NSD_SetText} $LblStepText "$UniMeta2"
    ${If} $UpdateMode <> 1
      Call un.BroomPathRemove
    ${EndIf}
    !insertmacro UMARK 2 2
    !insertmacro UMARK 3 1
    StrCpy $TargetPct 74
  ${ElseIf} $Step = 2
    StrCpy $Step 3
    ${NSD_SetText} $LblStepText "$UniMeta3"
    Call un.BroomDoCleanup
    !insertmacro UMARK 3 2
    StrCpy $TargetPct 100
  ${ElseIf} $Step = 3
    StrCpy $Step 4
    StrCpy $ProgDone 1
    StrCpy $DoneTicks 0
    !insertmacro BtnEn 2 1
    !insertmacro BtnVis 1 1
    !insertmacro BtnEn 1 1
    !insertmacro BtnSet 1 "Finish"
    Return
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- finish page

Function un.PageUniFinish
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

  !insertmacro BLabelC 40 164 700 20 "REMOVED" $R4
  !insertmacro BFont $R4 $FontKicker
  SetCtlColors $R4 ${CLR_ACCENT} ${CLR_BG}

  !insertmacro BLabelC 30 186 720 54 "Broom was removed" $R4
  !insertmacro BFont $R4 $FontHero
  SetCtlColors $R4 ${CLR_BRIGHT} ${CLR_BG}

  ${If} $DeleteAppDataCheckboxState = 1
    !insertmacro BLabelC 60 244 660 60 "The app, its shortcuts and your Broom data were removed from this PC." $R4
  ${Else}
    !insertmacro BLabelC 60 244 660 60 "The app and its shortcuts are gone. Your rules, quarantine and settings stay in $DataDir for a later reinstall." $R4
  ${EndIf}
  !insertmacro BFont $R4 $FontBody
  SetCtlColors $R4 ${CLR_DIM} ${CLR_BG}

  !insertmacro BtnVis 3 0
  !insertmacro BtnVis 2 0
  !insertmacro BtnVis 1 1
  !insertmacro BtnEn 1 1
  !insertmacro BtnSet 1 "Done"

  nsDialogs::Show
FunctionEnd

; Native instfiles page only runs the uninstall section in passive mode.
Function un.AbortIfGuiUn
  ${If} $PassiveMode <> 1
    Abort
  ${EndIf}
FunctionEnd
