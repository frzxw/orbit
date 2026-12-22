!include "WordFunc.nsh"
Var WelcomeTitle
Var WelcomeCopy

Function DetectUpdate
  StrCpy $WelcomeTitle "Install Orbit"
  StrCpy $WelcomeCopy "Install Orbit for your Windows account. Review the terms and choose whether to add a desktop shortcut."
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $0 == ""
    Return
  ${EndIf}
  ${If} $0 != "$INSTDIR"
    MessageBox MB_ICONSTOP "Another installation is registered. Run setup without a custom folder to update it." /SD IDOK
    Abort
  ${EndIf}
  ReadRegStr $1 HKCU "${KEY}" "DisplayVersion"
  ${VersionCompare} "$1" "${VERSION}" $2
  ${If} $2 == 1
    MessageBox MB_ICONSTOP "A newer version of Orbit is installed. Download the latest setup." /SD IDOK
    Abort
  ${EndIf}
  StrCpy $WelcomeTitle "Update Orbit"
  StrCpy $WelcomeCopy "Update Orbit $1 to ${VERSION}. Your accounts, subscriptions, settings and shortcut choice stay in place.$\r$\n$\r$\nSave open forms before continuing. Setup will ask Orbit to exit and let you reopen it when the update is complete."
FunctionEnd

; Only request a graceful exit from the installed copy. Never terminate a
; provider terminal, demo, portable copy or an editor with unsaved changes.
Function RequestExit
  FindWindow $0 "Orbit.Primary.Window"
  StrCmp $0 0 done
  System::Call 'user32::GetWindowThreadProcessId(p r0,*i .r1)'
  System::Call 'kernel32::OpenProcess(i 0x1000,i 0,i r1)p.r2'
  StrCmp $2 0 done
  StrCpy $3 ${NSIS_MAX_STRLEN}
  System::Call 'kernel32::QueryFullProcessImageNameW(p r2,i 0,w .r4,*i r3)i.r5'
  System::Call 'kernel32::CloseHandle(p r2)'
  StrCmp $5 0 done
  StrCmp $4 "$INSTDIR\orbit.exe" 0 done
  ; The app consumes queued messages on the UI thread.
  System::Call 'user32::PostMessageW(p r0,i 32773,p 0,p 0)'
  StrCpy $1 20
  wait_exit:
    Sleep 100
    IsWindow $0 0 done
    IntOp $1 $1 - 1
    IntCmp $1 0 done done wait_exit
  done:
FunctionEnd
