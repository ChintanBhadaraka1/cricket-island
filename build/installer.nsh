; Setup keeps a full copy of itself for apps that update themselves. This one doesn't, so free the 122 MB.
!macro customInstall
  Delete "$LOCALAPPDATA\${APP_INSTALLER_STORE_FILE}"
  RMDir "$LOCALAPPDATA\${APP_INSTALLER_STORE_FILE}\.."
!macroend

; Added to the uninstaller: also remove "Start with Windows", and the file that says first-run setup is done.
; An update keeps both, so the person's choice stays.
!macro customUnInstall
  ${ifNot} ${isUpdated}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APP_ID}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${APP_ID}"
    Delete "$APPDATA\${APP_FILENAME}\installed"
  ${endIf}
!macroend
