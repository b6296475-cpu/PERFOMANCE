@echo off
title PERFOMANCE - Stop Agent
cd /d "%~dp0"
setlocal

set "LOCK=%APPDATA%\perfomance\agent.lock"
set "AGENPID="

if exist "%LOCK%" set /p AGENPID=<"%LOCK%"

if not defined AGENPID (
  echo.
  echo  Agent tidak sedang berjalan - tidak ada file kunci agent.
  echo.
  pause
  exit /b 0
)

taskkill /PID %AGENPID% /F >nul 2>&1

if errorlevel 1 (
  echo  Agent ternyata sudah tidak berjalan. File kunci dibersihkan.
) else (
  echo  Agent PERFOMANCE berhasil dihentikan - PID %AGENPID%.
)

del "%LOCK%" >nul 2>&1
echo.
echo  Selesai. Jalankan lagi kapan saja lewat START_AGENT.bat
echo.
pause
