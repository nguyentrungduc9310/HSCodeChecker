@echo off
REM ============================================================
REM  Double-click de build bo cai Windows cho HS Code Checker.
REM  Yeu cau: Windows 10/11 64-bit + internet (chi luc build).
REM  Chi tiet: docs\BUILD_WINDOWS.md
REM ============================================================
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-windows.ps1"
echo.
echo Nhan phim bat ky de dong...
pause >nul
