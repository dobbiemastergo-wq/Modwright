; Packyard used to be called Modwright. Windows sees that as another app, so this
; takes the place of an installed Modwright. Packs and skins aren't touched: they
; stay in the user folder, and Packyard moves them to its own when it opens.

!define OLD_NAME "Modwright"
!define OLD_BINARY "modwright.exe"
!define OLD_IDENTIFIER "io.github.dobbiemastergo-wq.modwright"
!define OLD_UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_NAME}"

Var OldFolder ; Empty if there is no Modwright.
Var OldResult

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $OldFolder HKCU "${OLD_UNINSTALL_KEY}" "UninstallString"
  ${If} $OldFolder != ""
    StrCpy $OldFolder $OldFolder -1 1 ; It is in quotes.
    ${GetParent} $OldFolder $OldFolder
    !insertmacro CheckIfAppIsRunning "$OldFolder\${OLD_BINARY}" "${OLD_NAME}"
    ; An update keeps the shortcuts there are, but those are Modwright's.
    StrCpy $UpdateMode 0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldFolder != ""
    ; With _?= it runs from its own folder, so that this can wait for it. Then it
    ; can't delete itself.
    ExecWait '"$OldFolder\uninstall.exe" /S _?=$OldFolder' $OldResult
    ${If} $OldResult = 0
      Delete "$OldFolder\uninstall.exe"
      RMDir "$OldFolder"
      DeleteRegKey HKCU "Software\${MANUFACTURER}\${OLD_NAME}"
      ; What the window remembers. WebView2 can take a moment to let go of it.
      ${If} ${FileExists} "$LOCALAPPDATA\${OLD_IDENTIFIER}\*.*"
      ${AndIfNot} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\*.*"
        StrCpy $OldResult 0
        ${Do}
          ClearErrors
          Rename "$LOCALAPPDATA\${OLD_IDENTIFIER}" "$LOCALAPPDATA\${BUNDLEID}"
          ${IfNot} ${Errors}
          ${OrIf} $OldResult = 20
            ${ExitDo}
          ${EndIf}
          IntOp $OldResult $OldResult + 1
          Sleep 500
        ${Loop}
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; Shortcuts to packs, and opening pack files. An installer that first removes an
; older version runs this uninstaller from its own folder. Then they stay.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEDIR != $INSTDIR
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --clean-up'
  ${EndIf}
!macroend
