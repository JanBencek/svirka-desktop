; Svirka 1.x (Electron) was installed in another folder: remove it first, so Start keeps one Svirka. The installer of
; 2.x runs when 1.x updates itself, or by hand. 1.x's login is not carried over: Svirka asks to sign in once.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$LOCALAPPDATA\Programs\svirka-desktop\Uninstall Svirka.exe" 0 +3
    ExecWait '"$LOCALAPPDATA\Programs\svirka-desktop\Uninstall Svirka.exe" /S _?=$LOCALAPPDATA\Programs\svirka-desktop'
    RMDir /r "$LOCALAPPDATA\Programs\svirka-desktop"
!macroend
