; Installer Patra Code Editor (NSIS 3, Modern UI).
; Pemasangan per pengguna: tanpa hak admin, tanpa layanan, tanpa autostart, tanpa unduhan.
; Build:  makensis -DVERSION=1.3.0 -DEXE=..\target\release\patra.exe patra.nsi
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
  !define VERSION "1.3.0"
!endif
!ifndef EXE
  !define EXE "..\target\release\patra.exe"
!endif
!ifndef OUT
  !define OUT "Patra-Setup-${VERSION}-x64.exe"
!endif

!define NAME "Patra Code Editor"
!define PUBLISHER "Patra Team"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Patra"

; Opsional: tanda tangani uninstaller saat build (lihat sign.ps1).
!ifdef SIGNCMD
  !uninstfinalize '${SIGNCMD} "%1"'
  !finalize '${SIGNCMD} "%1"'
!endif

Name "${NAME} ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Patra"
InstallDirRegKey HKCU "Software\Patra" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true

VIProductVersion "${VERSION}.0"
VIFileVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${NAME} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 ${PUBLISHER}. MIT License."

!define MUI_ICON "..\assets\icons\patra-icon.ico"
!define MUI_UNICON "..\assets\icons\patra-icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\patra.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Section "Patra Code Editor" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  ClearErrors
  File "/oname=patra.exe" "${EXE}"
  IfErrors 0 +3
    MessageBox MB_ICONSTOP "Gagal menyalin patra.exe. Tutup Patra lalu jalankan installer lagi."
    Abort
  File "/oname=LICENSE.txt" "..\LICENSE"
  File "..\assets\fonts\LICENSE-FONTS.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Patra.lnk" "$INSTDIR\patra.exe"

  WriteRegStr HKCU "Software\Patra" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\patra.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section /o "Pintasan di Desktop" SecDesktop
  CreateShortcut "$DESKTOP\Patra.lnk" "$INSTDIR\patra.exe"
SectionEnd

; Hanya berkas yang dipasang yang dihapus; pengaturan pengguna di %APPDATA%\Patra dibiarkan.
Section "Uninstall"
  Delete "$INSTDIR\patra.exe"
  IfFileExists "$INSTDIR\patra.exe" 0 +3
    MessageBox MB_ICONSTOP "Tutup Patra lalu jalankan uninstall lagi." /SD IDOK
    Abort
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\LICENSE-FONTS.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Patra.lnk"
  Delete "$DESKTOP\Patra.lnk"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\Patra"
SectionEnd
