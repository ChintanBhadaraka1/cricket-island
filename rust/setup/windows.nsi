; The setup file for Windows. It installs for this person only, without an administrator password, and replaces
; version 1, which was made with Electron. Build: makensis -DAPP=<cricket-island.exe> -DLICENCES=<Licences.txt> -DVERSION=<2.0.0> -DOUT=<setup.exe> windows.nsi
Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include LogicLib.nsh
!include x64.nsh
!include MUI2.nsh

!define NAME "Cricket Island"
!define EXE "Cricket Island.exe"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CricketIsland"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
; The name that version 1 has in the registry
!define VERSION1 "e4e03304-754a-5526-9f93-1b3c58e3bae2"
!define RUN_NAME "local.cricket.island"
!define RUN_OK "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\cricket-island"
BrandingText "${NAME} ${VERSION}"
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow

!define MUI_ICON "..\..\icon.ico"
!define MUI_UNICON "..\..\icon.ico"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

VIProductVersion "2.0.0.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT licence"

; Asks a running island to save its settings and quit, and waits until its file is free.
!macro CloseIsland
  StrCpy $1 0
  ${Do}
    FindWindow $0 "CricketIslandWindow"
    ${If} $0 = 0
      ${ExitDo}
    ${EndIf}
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=1000
    Sleep 250
    IntOp $1 $1 + 1
  ${LoopUntil} $1 > 24
  Sleep 400
!macroend

Section
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Cricket Island needs 64-bit Windows 10 or 11." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  !insertmacro CloseIsland
  ; Version 1 is in the same folder. Its own uninstaller doesn't work from there, so this does the same: the settings and
  ; "Start with Windows" stay, and the icons are replaced below.
  ${If} ${FileExists} "$INSTDIR\resources\app.asar"
    ; Ask the island to quit, which saves its settings, and then make sure.
    ReadEnvStr $1 USERNAME
    nsExec::Exec 'taskkill /IM "${EXE}" /FI "USERNAME eq $1"'
    Pop $0
    Sleep 2000
    nsExec::Exec 'taskkill /F /T /IM "${EXE}" /FI "USERNAME eq $1"'
    Pop $0
    ; Moving the folder works completely or not at all, so a file in use never leaves half an app behind.
    RMDir /r "$INSTDIR.old"
    StrCpy $1 0
    ${Do}
      Sleep 500
      ClearErrors
      Rename "$INSTDIR" "$INSTDIR.old"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 + 1
    ${LoopUntil} $1 > 20
    ${If} ${FileExists} "$INSTDIR\resources\app.asar"
      MessageBox MB_ICONSTOP "The old version is still in use. Quit Cricket Island and open this file again." /SD IDOK
      SetErrorLevel 3
      Quit
    ${EndIf}
    RMDir /r "$INSTDIR.old"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${VERSION1}"
    DeleteRegKey HKCU "Software\${VERSION1}"
  ${EndIf}
  SetOutPath "$INSTDIR"
  ClearErrors
  File "/oname=${EXE}" "${APP}"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "The old version is still in use. Quit Cricket Island and open this file again." /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
  File "/oname=Licences.txt" "${LICENCES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0 SW_SHOWNORMAL "" "Live cricket score island"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0 SW_SHOWNORMAL "" "Live cricket score island"
  WriteRegStr HKCU "${ENTRY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${ENTRY}" "Publisher" "ChintanBhadaraka1"
  WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ENTRY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
  WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${ENTRY}" "EstimatedSize" $0
  ${IfNot} ${Silent}
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd

; The settings stay. They are in %APPDATA%\cricket-island.
Section Uninstall
  !insertmacro CloseIsland
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\Licences.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegValue HKCU "${RUN}" "${RUN_NAME}"
  DeleteRegValue HKCU "${RUN_OK}" "${RUN_NAME}"
  DeleteRegKey HKCU "${ENTRY}"
SectionEnd
