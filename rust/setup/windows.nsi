; The setup file for Windows. It installs for this person only, without an administrator password, beside the Electron
; version. Build: makensis -DAPP=<cricket-island.exe> -DLICENCES=<Licences.txt> -DVERSION=<2.0.0-alpha.1> -DOUT=<setup.exe> windows.nsi
Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include LogicLib.nsh
!include x64.nsh
!include MUI2.nsh

!define NAME "Cricket Island (Rust)"
!define EXE "Cricket Island.exe"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CricketIslandRust"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define RUN_OK "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\cricket-island-rust"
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

; The settings stay, like with the Electron version. They are in %APPDATA%\cricket-island-rust.
Section Uninstall
  !insertmacro CloseIsland
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\Licences.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegValue HKCU "${RUN}" "CricketIslandRust"
  DeleteRegValue HKCU "${RUN_OK}" "CricketIslandRust"
  DeleteRegKey HKCU "${ENTRY}"
SectionEnd
