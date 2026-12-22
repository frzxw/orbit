Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"

!define PRODUCT "Orbit"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrbitAI"
!define MUI_ICON "..\assets\brand\orbit.ico"
!define MUI_UNICON "..\assets\brand\orbit.ico"
Name "Orbit ${VERSION}"
OutFile "..\dist\Orbit-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Orbit"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Orbit"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Orbit installer for Windows x64"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Orbit contributors"
BrandingText "Orbit ${VERSION}"
!define MUI_WELCOMEPAGE_TITLE "Install Orbit"
!define MUI_WELCOMEPAGE_TEXT "Install Orbit for your Windows account. Close Orbit before updating. Your subscriptions and account links stay on this PC.$\r$\n$\r$\nOrbit uses the MIT license. The next page explains how Orbit handles account access and billing information."
!insertmacro MUI_PAGE_WELCOME
!define MUI_LICENSEPAGE_TEXT_TOP "Review these usage notes before installing. The MIT license governs the software."
!define MUI_LICENSEPAGE_TEXT_BOTTOM "You can read the full license and terms in the application folder after installation."
!define MUI_LICENSEPAGE_BUTTON "Next"
!insertmacro MUI_PAGE_LICENSE "..\TERMS.md"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\orbit.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Orbit requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Orbit"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  IfFileExists "$INSTDIR\orbit.exe" 0 write
  IfFileExists "$INSTDIR\Uninstall.exe" upgrade
  MessageBox MB_ICONSTOP "A different copy of Orbit exists in this folder. Move it before installing." /SD IDOK
  Abort
  upgrade:
  Delete "$INSTDIR\orbit.previous"
  ClearErrors
  Rename "$INSTDIR\orbit.exe" "$INSTDIR\orbit.previous"
  IfErrors locked
  write:
  ClearErrors
  File /oname=orbit.exe "${EXE}"
  File /oname=orbit-cli.exe "${CLI}"
  File "..\LICENSE"
  File "..\TERMS.md"
  File "..\THIRD_PARTY_NOTICES.md"
  File /oname=Inter-LICENSE.txt "..\assets\fonts\LICENSE.txt"
  File /oname=Icons-LICENSE.txt "..\assets\icons\LICENSE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Orbit.lnk" "$INSTDIR\orbit.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Orbit"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\orbit.exe"
  WriteRegStr HKCU "${KEY}" "Publisher" "Orbit contributors"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  IfErrors failed
  Delete "$INSTDIR\orbit.previous"
  Goto done
  locked:
  MessageBox MB_ICONSTOP "Close Orbit, then run the installer again." /SD IDOK
  Abort
  failed:
  IfFileExists "$INSTDIR\orbit.previous" 0 report
  Delete "$INSTDIR\orbit.exe"
  Rename "$INSTDIR\orbit.previous" "$INSTDIR\orbit.exe"
  report:
  MessageBox MB_ICONSTOP "Installation did not finish. Check disk space and folder permissions." /SD IDOK
  Abort
  done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\orbit.exe"
  IfFileExists "$INSTDIR\orbit.exe" 0 remove
  MessageBox MB_ICONSTOP "Close Orbit and try again." /SD IDOK
  Abort
  remove:
  Delete "$SMPROGRAMS\Orbit.lnk"
  DeleteRegKey HKCU "${KEY}"
  Delete "$INSTDIR\orbit-cli.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\TERMS.md"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\Inter-LICENSE.txt"
  Delete "$INSTDIR\Icons-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
