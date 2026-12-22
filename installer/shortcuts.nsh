!include "Win\COM.nsh"

; Resolve only the stored target. Do not follow or launch the shortcut.
; $5 is 1 when this installation owns the shortcut, 0 otherwise.
!macro CheckOrbitLink link
  StrCpy $5 0
  ${If} ${FileExists} "${link}"
    !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
    ${If} $0 P<> 0
      ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
      ${If} $1 P<> 0
        ${IPersistFile::Load} $1 '("${link}",0).r2'
        ${If} $2 = 0
          ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,4).r2'
          ${If} $2 = 0
          ${AndIf} $3 == "$INSTDIR\orbit.exe"
            StrCpy $5 1
          ${EndIf}
        ${EndIf}
        ${IUnknown::Release} $1 ""
      ${EndIf}
      ${IUnknown::Release} $0 ""
    ${EndIf}
  ${EndIf}
!macroend

!macro RemoveOrbitLink link
  !insertmacro CheckOrbitLink "${link}"
  ${If} $5 = 1
    Delete "${link}"
  ${EndIf}
!macroend

!macro InstallOrbitLink link
  !insertmacro CheckOrbitLink "${link}"
  ${IfNot} ${FileExists} "${link}"
  ${OrIf} $5 = 1
    ClearErrors
    CreateShortcut "${link}" "$INSTDIR\orbit.exe" "" "$INSTDIR\orbit.exe" 0 SW_SHOWNORMAL "" "Manage AI subscriptions and account limits"
    IfErrors failed
  ${Else}
    DetailPrint "Kept existing shortcut: ${link}"
  ${EndIf}
!macroend
