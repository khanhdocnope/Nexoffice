; Bộ cài đặt NSIS (Unicode, MUI2, per-user HKCU — không cần quyền Admin) cho NexOffice.
; Chạy từ thư mục gốc repo:
;   makensis /DVERSION=0.1.0 /DSTAGE_DIR=target\release packaging\windows\nexoffice.nsi

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.0"
!endif

!ifndef STAGE_DIR
  !define STAGE_DIR "..\..\target\release"
!endif

!ifndef OUT_FILE
  !define OUT_FILE "..\..\target\release\NexOffice-Setup-windows-x64.exe"
!endif

!define APP_NAME "NexOffice"
!define APP_EXE "nexoffice.exe"
!define CLI_EXE "nexoffice-cli.exe"
!define PUBLISHER "NexOffice Contributors"
!define URL_HOME "https://github.com/khanhdocnope/Nexoffice"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexOffice"
!define APP_REG_KEY "Software\Classes\Applications\nexoffice.exe"
!define ICON_FILE "..\..\assets\app-icon\nexoffice.ico"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
ShowInstDetails show
ShowUnInstDetails show

; --- Modern UI 2 ---
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(LaunchAppText)"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"

; --- Chuỗi giao diện song ngữ ---
LangString SecCoreName ${LANG_ENGLISH} "NexOffice (required)"
LangString SecCoreName ${LANG_VIETNAMESE} "NexOffice (bắt buộc)"
LangString SecCoreDesc ${LANG_ENGLISH} "Installs nexoffice.exe, nexoffice-cli.exe and license notices."
LangString SecCoreDesc ${LANG_VIETNAMESE} "Cài đặt nexoffice.exe, nexoffice-cli.exe và thông tin giấy phép."

LangString SecStartMenuName ${LANG_ENGLISH} "Start Menu shortcut"
LangString SecStartMenuName ${LANG_VIETNAMESE} "Lối tắt Start Menu"
LangString SecStartMenuDesc ${LANG_ENGLISH} "Adds NexOffice to the Windows Start Menu."
LangString SecStartMenuDesc ${LANG_VIETNAMESE} "Tạo lối tắt NexOffice trong Start Menu."

LangString SecDesktopName ${LANG_ENGLISH} "Desktop shortcut"
LangString SecDesktopName ${LANG_VIETNAMESE} "Lối tắt màn hình chính (Desktop)"
LangString SecDesktopDesc ${LANG_ENGLISH} "Creates a NexOffice shortcut on your Desktop."
LangString SecDesktopDesc ${LANG_VIETNAMESE} "Tạo biểu tượng NexOffice trên Desktop."

LangString SecOpenWithName ${LANG_ENGLISH} "Register 'Open with' in File Explorer"
LangString SecOpenWithName ${LANG_VIETNAMESE} "Đăng ký menu 'Mở bằng / Open with' (File Explorer)"
LangString SecOpenWithDesc ${LANG_ENGLISH} "Adds NexOffice to the right-click Open with menu for Word, Excel, PowerPoint and PDF files (HKCU, no Admin needed)."
LangString SecOpenWithDesc ${LANG_VIETNAMESE} "Hiện NexOffice khi chuột phải tệp Word, Excel, PowerPoint, PDF › Open with (HKCU, không cần quyền Admin)."

LangString LaunchAppText ${LANG_ENGLISH} "Launch NexOffice now"
LangString LaunchAppText ${LANG_VIETNAMESE} "Mở NexOffice ngay"

; --- Macro đăng ký / gỡ đăng ký Open with (HKCU) ---
!macro RegisterExt EXT
  WriteRegStr HKCU "${APP_REG_KEY}\SupportedTypes" "${EXT}" ""
  WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithList\${APP_EXE}" "" ""
!macroend

!macro UnregisterExt EXT
  DeleteRegKey HKCU "Software\Classes\${EXT}\OpenWithList\${APP_EXE}"
!macroend

; --- Cho phép người dùng chọn ngôn ngữ bộ cài khi khởi chạy ---
Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "$(SecCoreName)" SecCore
  SectionIn RO
  SetOutPath "$INSTDIR"

  File "${STAGE_DIR}\${APP_EXE}"
  File "${STAGE_DIR}\${CLI_EXE}"
  File "..\..\LICENSE-MIT"
  File "..\..\LICENSE-APACHE"
  File "..\..\NOTICE"
  File "${ICON_FILE}"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${URL_HOME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Section "$(SecStartMenuName)" SecStartMenu
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\nexoffice.ico" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0
SectionEnd

Section "$(SecDesktopName)" SecDesktop
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\nexoffice.ico" 0
SectionEnd

Section "$(SecOpenWithName)" SecOpenWith
  WriteRegStr HKCU "${APP_REG_KEY}" "FriendlyAppName" "${APP_NAME}"
  WriteRegStr HKCU "${APP_REG_KEY}\DefaultIcon" "" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "${APP_REG_KEY}\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  !insertmacro RegisterExt ".docx"
  !insertmacro RegisterExt ".doc"
  !insertmacro RegisterExt ".rtf"
  !insertmacro RegisterExt ".odt"
  !insertmacro RegisterExt ".md"
  !insertmacro RegisterExt ".xlsx"
  !insertmacro RegisterExt ".xlsm"
  !insertmacro RegisterExt ".xls"
  !insertmacro RegisterExt ".ods"
  !insertmacro RegisterExt ".csv"
  !insertmacro RegisterExt ".pptx"
  !insertmacro RegisterExt ".ppt"
  !insertmacro RegisterExt ".odp"
  !insertmacro RegisterExt ".pdf"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "$(SecCoreDesc)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartMenu} "$(SecStartMenuDesc)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "$(SecDesktopDesc)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecOpenWith} "$(SecOpenWithDesc)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  !insertmacro UnregisterExt ".docx"
  !insertmacro UnregisterExt ".doc"
  !insertmacro UnregisterExt ".rtf"
  !insertmacro UnregisterExt ".odt"
  !insertmacro UnregisterExt ".md"
  !insertmacro UnregisterExt ".xlsx"
  !insertmacro UnregisterExt ".xlsm"
  !insertmacro UnregisterExt ".xls"
  !insertmacro UnregisterExt ".ods"
  !insertmacro UnregisterExt ".csv"
  !insertmacro UnregisterExt ".pptx"
  !insertmacro UnregisterExt ".ppt"
  !insertmacro UnregisterExt ".odp"
  !insertmacro UnregisterExt ".pdf"
  DeleteRegKey HKCU "${APP_REG_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${CLI_EXE}"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\nexoffice.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ; Không xóa %LOCALAPPDATA%\NexOffice để bảo toàn dữ liệu, lịch sử và cài đặt người dùng.
SectionEnd
