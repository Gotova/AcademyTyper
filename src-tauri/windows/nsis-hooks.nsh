; Extra steps for the AcademyTyper installer (Tauri NSIS hooks).

!macro NSIS_HOOK_POSTUNINSTALL
  ; "Start with Windows" (see src/autostart.rs). The save in %APPDATA%\AcademyTyper is kept.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AcademyTyper"
!macroend
