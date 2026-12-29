@echo off
start "" /wait "%~dp0luxury.exe" --restore
if errorlevel 1 (
  echo Something could not be put back yet. Wait a moment and open this again.
  pause
) else (
  echo Windows is back to normal.
  timeout /t 4 >nul
)
