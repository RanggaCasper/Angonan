; The adb server outlives Angonan and keeps bin\adb.exe and AdbWinApi.dll locked.
; Only a server started from this installation is stopped; other adb servers keep running.
!macro ANGONAN_STOP_ADB
  ; A running Angonan would start the server again.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ; Passed through the environment, so no character of the path needs quoting.
  System::Call 'kernel32::SetEnvironmentVariable(t "ANGONAN_ADB", t "$INSTDIR\bin\adb.exe")'
  ; CIM, because this 32-bit installer starts the 32-bit PowerShell, which cannot see the path
  ; of a 64-bit process through Get-Process.
  nsExec::Exec `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "Get-CimInstance Win32_Process | Where-Object { $$_.ExecutablePath -eq $$env:ANGONAN_ADB } | ForEach-Object { Stop-Process -Id $$_.ProcessId -Force; Wait-Process -Id $$_.ProcessId -Timeout 5 -ErrorAction SilentlyContinue }"`
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ANGONAN_STOP_ADB
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ANGONAN_STOP_ADB
!macroend
