@echo off
title PERFOMANCE - Start Agent
cd /d "%~dp0"

if not exist "perfomance.exe" (
  echo.
  echo  [ERROR] perfomance.exe tidak ditemukan di folder ini.
  echo  Pastikan semua file paket berada dalam satu folder yang sama.
  echo.
  pause
  exit /b 1
)

if not exist "silent_agent.vbs" (
  echo.
  echo  [ERROR] silent_agent.vbs tidak ditemukan di folder ini.
  echo.
  pause
  exit /b 1
)

wscript.exe "silent_agent.vbs"
timeout /t 2 /nobreak >nul

echo.
echo  ==============================================
echo   Agent PERFOMANCE berjalan di LATAR BELAKANG
echo  ==============================================
echo.
perfomance.exe agent --status
echo.
echo  - Jendela agent tersembunyi, tidak mengganggu pekerjaan.
echo  - Cek kapan saja : perfomance.exe agent --status
echo  - Laporan aksi   : perfomance.exe report
echo  - Hentikan       : klik STOP_AGENT.bat
echo.
echo  Supaya ikut jalan otomatis saat Windows menyala,
echo  jalankan sekali dari Command Prompt:
echo      perfomance.exe agent --install
echo.
pause
