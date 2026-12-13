Unicode True
ManifestDPIAware True
RequestExecutionLevel user

!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

!define APP "Agent Atrium"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentCommons"

Name "${APP}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Agent Commons"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "Agent Atrium Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Agent Atrium contributors"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\agent-commons-desktop.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
    ${IfNot} ${AtLeastWin10}
    ${OrIfNot} ${RunningX64}
        MessageBox MB_ICONSTOP "Agent Atrium requires 64-bit Windows 10 or newer."
        Abort
    ${EndIf}
FunctionEnd

!macro CheckClosed app
    IfFileExists "$INSTDIR\${app}" 0 ready_${app}
    ClearErrors
    FileOpen $0 "$INSTDIR\${app}" a
    IfErrors 0 close_${app}
    MessageBox MB_ICONEXCLAMATION "Close Agent Atrium before continuing." /SD IDOK
    SetErrorLevel 1
    Quit
    close_${app}:
    FileClose $0
    ready_${app}:
!macroend

Section "Agent Atrium"
    SectionIn RO
    !insertmacro CheckClosed agent-commons-desktop.exe
    !insertmacro CheckClosed agent-commons.exe
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File "${BIN_DIR}\agent-commons.exe"
    File "${BIN_DIR}\agent-commons-desktop.exe"
    File /oname=LICENSE.txt "${LICENSE_FILE}"
    File /oname=DM-Sans-OFL.txt "..\..\assets\ui\OFL.txt"
    File /oname=Audio-Credits.md "..\..\assets\audio\CREDITS.md"
    File /oname=AgentCommons.ico "${ICON}"
    SetOutPath "$INSTDIR\Third-party notices"
    File /r "${NOTICES}\*.*"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"

    Delete "$SMPROGRAMS\Agent Commons.lnk"
    CreateShortCut "$SMPROGRAMS\Agent Atrium.lnk" "$INSTDIR\agent-commons-desktop.exe" "" "$INSTDIR\AgentCommons.ico"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\AgentCommons.ico"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '$\"$INSTDIR\Uninstall.exe$\" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Claude Code status integration (recommended)"
    IfSilent status_done
    nsExec::ExecToStack '"$INSTDIR\agent-commons.exe" claude-setup'
    Pop $0
    Pop $1
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION "Agent Atrium installed, but the Claude Code settings could not be updated. Open the documentation or run agent-commons claude-setup to see the error." /SD IDOK
    ${EndIf}
    status_done:
SectionEnd

Section "Uninstall"
    !insertmacro CheckClosed agent-commons-desktop.exe
    !insertmacro CheckClosed agent-commons.exe
    SetShellVarContext current
    Delete "$SMPROGRAMS\Agent Atrium.lnk"
    Delete "$INSTDIR\agent-commons-desktop.exe"
    Delete "$INSTDIR\agent-commons.exe"
    Delete "$INSTDIR\LICENSE.txt"
    Delete "$INSTDIR\DM-Sans-OFL.txt"
    Delete "$INSTDIR\Audio-Credits.md"
    Delete "$INSTDIR\AgentCommons.ico"
    RMDir /r "$INSTDIR\Third-party notices"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
