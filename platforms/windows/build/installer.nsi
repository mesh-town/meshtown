; Mesh Town installer for Windows x64 (NSIS 3, Unicode, MUI2).
; Build: makensis -DVERSION=<x.y.z> -DEXE=<path to the gui exe> -DWINDOW=<path to meshtown-window.exe> -DWINTUN=<path to wintun.dll> -DOUTFILE=<path to the installer> installer.nsi
; (platforms/windows/build/installer.sh passes all five).
; The installer puts the exe, meshtown-window.exe (the native window), wintun.dll (the TUN mode loads it from the exe directory), the icon and the uninstaller under Program Files, adds shortcuts, an
; Uninstall entry and a firewall rule; it also removes the Block rules that Windows added for the exe. It does not install the tunnel service (MeshTownTunnel) and does not enable
; autostart: the program does both itself, the service with one administrator prompt when the VPN is first
; turned on. The installer only stops the service around the replacement of the files, starts it again if it was
; there, and removes it on uninstall. User data (%APPDATA%\meshtown) is never touched.

!ifndef VERSION
  !error "define VERSION: makensis -DVERSION=<x.y.z> ..."
!endif
!ifndef EXE
  !error "define EXE: makensis -DEXE=<path to the gui exe> ..."
!endif
!ifndef WINDOW
  !error "define WINDOW: makensis -DWINDOW=<path to meshtown-window.exe> ..."
!endif
!ifndef WINTUN
  !error "define WINTUN: makensis -DWINTUN=<path to wintun.dll> ..."
!endif
!ifndef OUTFILE
  !error "define OUTFILE: makensis -DOUTFILE=<path to the installer> ..."
!endif

!define APP "Mesh Town"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MeshTown"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
!define HOME_URL "https://github.com/mesh-town/meshtown"

; The system programs by their full path: nsExec looks for a short name next to the installer first, and any
; file can be there (the Downloads folder). The installer runs as administrator.
!define POWERSHELL '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe"'
!define NETSH '"$SYSDIR\netsh.exe"'
!define SC '"$SYSDIR\sc.exe"'

Unicode true
Name "${APP}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "CompanyName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "AGPL-3.0-only"

!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "meshtown.ico"
!define MUI_UNICON "meshtown.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Run ${APP}"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp

; No page to choose the folder: the tunnel service runs the exe as SYSTEM only from Program Files, where an
; ordinary user cannot replace it, so a copy installed elsewhere could not use VPN mode.
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var WasRunning

; Stops every meshtown.exe and meshtown-window.exe whose path is inside $INSTDIR (copies elsewhere stay alive) and waits up to
; 10 s for each to exit. The exit code of powershell is 1 when something was running, 0 otherwise.
; The installer is a 32-bit process, so the powershell it starts is 32-bit too, and Get-Process there
; leaves Path empty for 64-bit processes; Win32_Process reports ExecutablePath for any bitness.
!macro StopApp un
Function ${un}StopApp
  nsExec::Exec `${POWERSHELL} -NoProfile -NonInteractive -Command "$$ids = @(Get-CimInstance Win32_Process | Where-Object { @('meshtown.exe','meshtown-window.exe') -contains $$_.Name -and $$_.ExecutablePath -and $$_.ExecutablePath.StartsWith('$INSTDIR\', [StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { $$_.ProcessId }); if ($$ids.Count -eq 0) { exit 0 }; Stop-Process -Id $$ids -Force -ErrorAction SilentlyContinue; Wait-Process -Id $$ids -Timeout 10 -ErrorAction SilentlyContinue; exit 1"`
  Pop $0
FunctionEnd
!macroend
!insertmacro StopApp ""
!insertmacro StopApp "un."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "${APP} needs 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  ReadRegStr $0 HKLM "${UNINST_KEY}" "InstallLocation"
  ${If} $0 != ""
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Function LaunchApp
  ; Already restarted after an update: do not start a second tray.
  ${If} $WasRunning != 1
    Exec '"$WINDIR\explorer.exe" "$INSTDIR\meshtown.exe"'
  ${EndIf}
FunctionEnd

Section "${APP}" SecMain
  SectionIn RO
  SetRegView 64
  SetShellVarContext all
  ; The service first: StopApp would kill its process, and the service manager would start it again in the
  ; middle of the copy (its failure action). A stopped service takes its tunnel down.
  nsExec::Exec `${POWERSHELL} -NoProfile -NonInteractive -Command "Stop-Service MeshTownTunnel -ErrorAction SilentlyContinue"`
  Pop $0
  Call StopApp
  StrCpy $WasRunning 0
  ${If} $0 == 1
    StrCpy $WasRunning 1
  ${EndIf}

  SetOutPath "$INSTDIR"
  File "/oname=meshtown.exe" "${EXE}"
  File "/oname=meshtown-window.exe" "${WINDOW}"
  File "/oname=wintun.dll" "${WINTUN}"
  File "meshtown.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; The files are in place: the service, if there was one, runs the new program.
  nsExec::Exec `${POWERSHELL} -NoProfile -NonInteractive -Command "Start-Service MeshTownTunnel -ErrorAction SilentlyContinue"`
  Pop $0

  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\meshtown.exe" "" "$INSTDIR\meshtown.ico"

  ; Windows adds two Block rules for an exe when it shows its firewall window, before the user answers.
  ; A Block rule wins over an Allow rule, so the installer removes the Block rules for its own exe.
  nsExec::Exec `${POWERSHELL} -NoProfile -NonInteractive -Command "$$p = '$INSTDIR\meshtown.exe'; Get-NetFirewallApplicationFilter | Where-Object { [Environment]::ExpandEnvironmentVariables($$_.Program) -ieq $$p } | Get-NetFirewallRule | Where-Object Action -eq Block | Remove-NetFirewallRule"`
  Pop $0
  ; Re-added on every install so an update never leaves duplicates.
  nsExec::Exec `${NETSH} advfirewall firewall delete rule name="${APP}"`
  Pop $0
  nsExec::Exec `${NETSH} advfirewall firewall add rule name="${APP}" dir=in action=allow program="$INSTDIR\meshtown.exe" enable=yes profile=any`
  Pop $0

  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${APP}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\meshtown.ico"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "${HOME_URL}"
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKLM "${UNINST_KEY}" "EstimatedSize" $0
SectionEnd

Section "Desktop shortcut" SecDesktop
  SetShellVarContext all
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\meshtown.exe" "" "$INSTDIR\meshtown.ico"
SectionEnd

Function .onInstSuccess
  ; The tray was running before the update: bring it back, not elevated, and without the window
  ; (a bare start opens the window). explorer.exe drops the elevation but passes no arguments,
  ; so it starts a temporary shortcut that carries the argument "tray".
  ${If} $WasRunning == 1
    CreateShortcut "$TEMP\meshtown-restart.lnk" "$INSTDIR\meshtown.exe" "tray"
    Exec '"$WINDIR\explorer.exe" "$TEMP\meshtown-restart.lnk"'
    Sleep 2000
    Delete "$TEMP\meshtown-restart.lnk"
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext all
  ; The service goes before its files: stopped, then deleted (a failed stop or a missing service is not an error).
  nsExec::Exec `${POWERSHELL} -NoProfile -NonInteractive -Command "Stop-Service MeshTownTunnel -ErrorAction SilentlyContinue"`
  Pop $0
  nsExec::Exec `${SC} delete MeshTownTunnel`
  Pop $0
  Call un.StopApp

  Delete "$INSTDIR\meshtown.exe"
  Delete "$INSTDIR\meshtown-window.exe"
  Delete "$INSTDIR\wintun.dll"
  Delete "$INSTDIR\meshtown.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"

  nsExec::Exec `${NETSH} advfirewall firewall delete rule name="${APP}"`
  Pop $0

  ; Autostart written by the program points at the removed exe: drop it only if it is ours.
  ReadRegStr $0 HKCU "${RUN_KEY}" "${APP}"
  ${If} $0 == '"$INSTDIR\meshtown.exe" tray'
    DeleteRegValue HKCU "${RUN_KEY}" "${APP}"
    DeleteRegValue HKCU "${APPROVED_KEY}" "${APP}"
  ${EndIf}

  DeleteRegKey HKLM "${UNINST_KEY}"
SectionEnd
