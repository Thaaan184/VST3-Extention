!include "MUI2.nsh"

Name "Thaaan Amp (VST3)"
OutFile "..\release\Thaaan-Amp-v1.1.1-x64-setup.exe"
Unicode True
RequestExecutionLevel admin
InstallDir "$PROGRAMFILES64\Common Files\VST3\ThaaanAmp.vst3"
InstallDirRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "InstallLocation"

!define MUI_ABORTWARNING
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Thaaan Amp VST3" SecMain
    SetRegView 64
    SetOutPath "$INSTDIR"
    File /r "..\target\bundled\ThaaanAmp.vst3\*.*"

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "DisplayName" "Thaaan Amp (VST3)"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "DisplayVersion" "1.1.1"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "Publisher" "Thaaan"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "DisplayIcon" "$INSTDIR\Uninstall.exe"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "NoModify" 1
    WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3" "NoRepair" 1
SectionEnd

Section "Uninstall"
    SetRegView 64
    RMDir /r "$INSTDIR"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ThaaanAmpVST3"
SectionEnd
