Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"
!include "shortcuts.nsh"

!define PRODUCT "Orbit"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrbitAI"
!define MUI_ICON "..\assets\brand\orbit.ico"
!define MUI_UNICON "..\assets\brand\orbit.ico"
Name "Orbit ${VERSION}"
OutFile "..\dist\Orbit-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Orbit"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "CompanyName" "Orbit contributors"
VIAddVersionKey "ProductName" "Orbit"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Orbit installer for Windows x64"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Orbit contributors"
BrandingText "Orbit ${VERSION}"
!define MUI_WELCOMEPAGE_TITLE "Install Orbit"
!define MUI_WELCOMEPAGE_TEXT "Install Orbit for your Windows account. Choose Quit Orbit from the tray before updating. Your subscriptions and account links stay on this PC.$\r$\n$\r$\nOrbit uses the MIT license. The next page explains how Orbit handles account access and billing information."
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_HEADER_TEXT "Terms of use and privacy"
!define MUI_PAGE_HEADER_SUBTEXT "How Orbit handles your accounts and subscription records."
!define MUI_LICENSEPAGE_TEXT_TOP "Review these usage notes before installing. The MIT license governs the software."
!define MUI_LICENSEPAGE_TEXT_BOTTOM "You can read the full license and terms in the application folder after installation."
!define MUI_LICENSEPAGE_BUTTON "Next"
!insertmacro MUI_PAGE_LICENSE "..\TERMS.md"
!define MUI_COMPONENTSPAGE_TEXT_TOP "Install Orbit and its command-line tools for this Windows account. Choose whether to add a desktop shortcut."
!define MUI_COMPONENTSPAGE_NODESC
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\orbit.exe"
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Remove Orbit, its CLI and shortcuts? Saved subscriptions, account links and CLI profiles will stay on this PC. Uninstalling does not cancel subscriptions or revoke provider access."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Orbit, CLI and Start Menu shortcut"
  SectionIn RO
SectionEnd

Section "Desktop shortcut" DesktopLink
SectionEnd

; Shell links store long paths even when /D uses an 8.3 directory alias.
!macro ExpandInstallPath
  System::Call 'kernel32::GetLongPathNameW(w "$INSTDIR", w .r0, i ${NSIS_MAX_STRLEN}) i.r1'
  ${If} $1 > 0
  ${AndIf} $1 < ${NSIS_MAX_STRLEN}
    StrCpy $INSTDIR $0
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Orbit requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  !insertmacro ExpandInstallPath
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} $0 != "$INSTDIR"
    MessageBox MB_ICONSTOP "Orbit is installed in another folder. Uninstall that copy first." /SD IDOK
    Abort
  ${EndIf}
  ReadRegDWORD $1 HKCU "${KEY}" "DesktopShortcut"
  ${If} $1 == "0"
    !insertmacro UnselectSection ${DesktopLink}
  ${EndIf}
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/NODESKTOP" $1
  ${IfNot} ${Errors}
    !insertmacro UnselectSection ${DesktopLink}
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/DESKTOP" $1
  ${IfNot} ${Errors}
    !insertmacro SelectSection ${DesktopLink}
  ${EndIf}
  ClearErrors
FunctionEnd

Section "-Install Orbit"
  SetShellVarContext current
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  StrCmp $0 "$INSTDIR" known
  IfFileExists "$INSTDIR\orbit.exe" conflict
  IfFileExists "$INSTDIR\orbit-cli.exe" conflict
  IfFileExists "$INSTDIR\orbit.previous" conflict
  IfFileExists "$INSTDIR\Uninstall.exe" conflict
  IfFileExists "$INSTDIR\LICENSE" conflict
  IfFileExists "$INSTDIR\TERMS.md" conflict
  IfFileExists "$INSTDIR\THIRD_PARTY_NOTICES.md" conflict
  IfFileExists "$INSTDIR\Inter-LICENSE.txt" conflict
  IfFileExists "$INSTDIR\Icons-LICENSE.txt" conflict
  known:
  SetOutPath "$INSTDIR"
  !insertmacro ExpandInstallPath
  IfFileExists "$INSTDIR\orbit.exe" 0 write
  IfFileExists "$INSTDIR\Uninstall.exe" upgrade
  conflict:
  MessageBox MB_ICONSTOP "Orbit would overwrite an existing file. Check the installation folder before continuing." /SD IDOK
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
  IfErrors failed
  !insertmacro InstallOrbitLink "$SMPROGRAMS\Orbit.lnk"
  ${If} ${SectionIsSelected} ${DesktopLink}
    !insertmacro InstallOrbitLink "$DESKTOP\Orbit.lnk"
    StrCpy $6 1
  ${Else}
    !insertmacro RemoveOrbitLink "$DESKTOP\Orbit.lnk"
    StrCpy $6 0
  ${EndIf}
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  ${GetTime} "" "L" $1 $2 $3 $4 $7 $8 $9
  ClearErrors
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  WriteRegStr HKCU "${KEY}" "InstallDate" "$3$2$1"
  WriteRegDWORD HKCU "${KEY}" "DesktopShortcut" $6
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "https://github.com/frzxw/orbit"
  WriteRegStr HKCU "${KEY}" "HelpLink" "https://github.com/frzxw/orbit/issues"
  WriteRegStr HKCU "${KEY}" "URLUpdateInfo" "https://github.com/frzxw/orbit/releases/latest"
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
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
  !insertmacro ExpandInstallPath
  SetShellVarContext current
  Delete "$INSTDIR\orbit.exe"
  IfFileExists "$INSTDIR\orbit.exe" 0 remove
  MessageBox MB_ICONSTOP "Close Orbit and try again." /SD IDOK
  Abort
  remove:
  Delete "$INSTDIR\orbit-cli.exe"
  IfFileExists "$INSTDIR\orbit-cli.exe" 0 +3
  MessageBox MB_ICONSTOP "Close Orbit CLI and try again." /SD IDOK
  Abort
  !insertmacro RemoveOrbitLink "$SMPROGRAMS\Orbit.lnk"
  !insertmacro RemoveOrbitLink "$DESKTOP\Orbit.lnk"
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $0 == "$INSTDIR"
    DeleteRegKey HKCU "${KEY}"
  ${EndIf}
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\TERMS.md"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\Inter-LICENSE.txt"
  Delete "$INSTDIR\Icons-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
