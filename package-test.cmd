@echo off
setlocal
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\package-windows-test.ps1" %*
set "RC=%ERRORLEVEL%"
echo.
if not "%RC%"=="0" echo Build failed, exit code %RC%
if "%RC%"=="0" echo Build finished. Check artifacts\release.
pause
exit /b %RC%
