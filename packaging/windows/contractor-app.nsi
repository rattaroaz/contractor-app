; Contractor App Windows installer. Unsigned unless a certificate is provided.
!define APPNAME "Contractor App"
!define VERSION "1.1.0"
Name "${APPNAME}"
OutFile "contractor-app-${VERSION}-setup.exe"
InstallDir "$PROGRAMFILES64\Contractor App"
RequestExecutionLevel admin

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Install"
  SetOutPath "$INSTDIR"
  File "contractor-app.exe"
  File "ca-server.exe"
  CreateDirectory "$SMPROGRAMS\Contractor App"
  CreateShortCut "$SMPROGRAMS\Contractor App\Contractor App.lnk" "$INSTDIR\contractor-app.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ContractorApp" "DisplayName" "${APPNAME}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ContractorApp" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Optional desktop shortcut is offered by the UI; default install skips it.
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\contractor-app.exe"
  Delete "$INSTDIR\ca-server.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$SMPROGRAMS\Contractor App\Contractor App.lnk"
  RMDir "$SMPROGRAMS\Contractor App"
  RMDir "$INSTDIR"
  ; User data in %APPDATA%\contractor-app is preserved.
SectionEnd
