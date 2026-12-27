@echo off
title PERFOMANCE - Monitor Langsung
cd /d "%~dp0"

if not exist "perfomance.exe" (
  echo.
  echo  [ERROR] perfomance.exe tidak ditemukan di folder ini.
  echo  Pastikan semua file paket berada dalam satu folder yang sama.
  echo.
  pause
  exit /b 1
)

echo  Monitor langsung dimulai - tampilan diperbarui tiap 2 detik.
echo  Tekan Ctrl+C untuk berhenti.
echo.
perfomance.exe watch --interval 2000

echo.
echo  Monitor dihentikan.
echo.
pause
