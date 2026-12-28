; Instalador de Terminal GPUI. Lo compila packaging/windows/package.sh, que define VERSION, STAGE y OUT.
; Instala solo para este usuario, sin pedir administrador.
Unicode true
!include "MUI2.nsh"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\TerminalGPUI"
Name "Terminal GPUI"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Terminal GPUI"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "${STAGE}\terminal-gpui.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\terminal-gpui.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "English"

Section "Terminal GPUI"
  SetOutPath "$INSTDIR"
  File "${STAGE}\terminal-gpui.exe"
  File "${STAGE}\terminal-gpui.ico"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  ; La carpeta de trabajo del acceso directo es la del usuario.
  SetOutPath "$PROFILE"
  CreateShortcut "$SMPROGRAMS\Terminal GPUI.lnk" "$INSTDIR\terminal-gpui.exe" "" "$INSTDIR\terminal-gpui.ico"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Terminal GPUI"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\terminal-gpui.ico"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
SectionEnd

; La configuración, en %APPDATA%\terminal-gpui, se conserva.
Section "Uninstall"
  Delete "$SMPROGRAMS\Terminal GPUI.lnk"
  Delete "$INSTDIR\terminal-gpui.exe"
  Delete "$INSTDIR\terminal-gpui.ico"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
