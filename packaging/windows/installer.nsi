; T&S Solitaire Trio Windows installer (NSIS).
; Build: makensis /DVERSION=2.2.0 /DBIN=path\to\tstrio.exe /DOUT=path\to\setup.exe
;        [/DSOFTGL=folder with Mesa's opengl32.dll and libgallium_wgl.dll] installer.nsi

Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "2.2.0"
!endif
!define APPNAME "T&S Solitaire Trio"
!define EXE "tstrio.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\tstrio"
; installs before 2.2 used a different exe name and uninstall entry: replaced on upgrade
!define OLD_EXE "aurora-solitaire.exe"
!define OLD_UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AuroraSolitaire"

Name "${APPNAME}" "T&&S Solitaire Trio"
OutFile "${OUT}"
InstallDir "$PROGRAMFILES64\${APPNAME}"
InstallDirRegKey HKLM "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "${APPNAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APPNAME} installer"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "..\..\assets\icons\icon.ico"
!define MUI_UNICON "..\..\assets\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Play T&&S Solitaire Trio now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"
  ; close a running copy so the exe can be replaced
  nsExec::Exec 'taskkill /F /IM ${EXE}'
  nsExec::Exec 'taskkill /F /IM ${OLD_EXE}'
  Delete "$INSTDIR\${OLD_EXE}"
  Delete "$INSTDIR\softgl\${OLD_EXE}"
  DeleteRegKey HKLM "${OLD_UNINST_KEY}"
  File "/oname=${EXE}" "${BIN}"
  File "..\..\LICENSE"
  File "/oname=THIRD_PARTY.md" "..\..\THIRD_PARTY.md"
!ifdef SOFTGL
  ; software OpenGL (Mesa llvmpipe) for PCs without a 3D graphics driver;
  ; the game switches to this copy by itself only when it has to
  SetOutPath "$INSTDIR\softgl"
  File "/oname=${EXE}" "${BIN}"
  File "${SOFTGL}\opengl32.dll"
  File "${SOFTGL}\libgallium_wgl.dll"
  SetOutPath "$INSTDIR"
!endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APPNAME}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\${EXE}"

  WriteRegStr HKLM "Software\${APPNAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "techytj"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "https://github.com/techytj/T-S-Solitaire-Trio"
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "EstimatedSize" 75000
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /F /IM ${EXE}'
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY.md"
  Delete "$INSTDIR\softgl\${EXE}"
  Delete "$INSTDIR\softgl\opengl32.dll"
  Delete "$INSTDIR\softgl\libgallium_wgl.dll"
  RMDir "$INSTDIR\softgl"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APPNAME}.lnk"
  Delete "$DESKTOP\${APPNAME}.lnk"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\${APPNAME}"
  ; saved progress in %APPDATA%\tstrio (the save folder) is kept on purpose
SectionEnd
