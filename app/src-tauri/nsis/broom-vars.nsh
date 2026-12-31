; Broom One (Windows) — all script variables used by broom-work.nsh, broom-ui.nsh
; and broom-unui.nsh. Included first so every function can see them.

; work routines
Var Wv2Result
Var Wv2Failed
Var Wv2Path
Var DataDir

; layout + fonts
Var Scale
Var LayW
Var LayH
Var LayPageH
Var LayX
Var LayY
Var HwndUI
Var FontKicker
Var FontHero
Var FontH1
Var FontBody
Var FontBold
Var FontSmall
Var FontMono

; welcome / progress / finish copy
Var WelcomeKicker
Var WelcomeTitle
Var WelcomeLead
Var WelcomeBody
Var ProgKicker
Var ProgTitle
Var ProgPhase1
Var ProgPhase2
Var ProgPhase3
Var ProgPhase4
Var ProgMeta1
Var ProgMeta2
Var ProgMeta3
Var ProgMeta4
Var PhState1
Var PhState2
Var PhState3
Var PhState4
Var TrackHwnd
Var BarFill
Var BarX
Var BarY
Var BarW
Var BarH
Var LblStepText
Var LblPct
Var ErrTitle
Var ErrBody
Var ErrCode
Var ErrHint

; progress state
Var Step
Var ShownPct
Var TargetPct
Var ProgDone
Var DoneTicks
Var ErrorActive
Var ErrorKind
Var ErrorTitle
Var ErrorBody
Var ErrorCode
Var ErrorHint
Var PhaseIdx
Var PhaseState

; options
Var IsUpdate
Var ExistingVer
Var OptPath
Var OptStartMenu
Var OptDesktop
Var OptAutorun
Var OptValid
Var WarnText
Var CtrlDir
Var CtrlChange
Var CtrlChkPath
Var CtrlChkStart
Var CtrlChkDesk
Var CtrlChkAuto
Var CtrlWarn
Var CtrlChkLaunch

; uninstaller
Var CtrlChkKeep
Var UniPhase1
Var UniPhase2
Var UniPhase3
Var UniMeta1
Var UniMeta2
Var UniMeta3
Var UniError
Var InstalledSize
Var InstalledFileCount
Var InstalledDirCount
Var LaunchArgs
