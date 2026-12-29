Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID zlib
!include "MUI2.nsh"
!include "x64.nsh"

Name "LiveR ${VERSION} (thử nghiệm nội bộ)"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\LiveR"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "LiveR"
VIAddVersionKey "FileDescription" "LiveR x64 (internal test)"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "LiveR"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LiveR"

!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Vietnamese"

!macro RequireClosed
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\LiveR"
  ${If} ${FileExists} "$INSTDIR\bin\liver.exe"
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\bin\liver.exe", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r0'
    ${If} $0 == -1
      MessageBox MB_ICONSTOP|MB_OK "Hãy thoát LiveR rồi thử lại." /SD IDOK
      SetErrorLevel 2
      Abort
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r0)'
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP|MB_OK "LiveR cần Windows x64." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro RequireClosed
FunctionEnd

Function un.onInit
  !insertmacro RequireClosed
FunctionEnd

Section "LiveR"
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\payload\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\LiveR.lnk" "$INSTDIR\bin\liver.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "LiveR (thử nghiệm nội bộ)"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\bin\liver.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ClearErrors
  !include "${STAGE}\remove.nsh"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP|MB_OK "Không thể xóa hết tệp của LiveR. Hãy đóng ứng dụng đang dùng tệp và gỡ lại." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  Delete "$SMPROGRAMS\LiveR.lnk"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR\bin"
  RMDir "$INSTDIR\lib\gstreamer-1.0"
  RMDir "$INSTDIR\lib"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
