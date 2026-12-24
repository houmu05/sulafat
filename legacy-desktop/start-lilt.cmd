@echo off
setlocal
chcp 65001 >nul
set "PATH=%PATH:"=%"
if exist "%~dp0runtime\node.exe" (set "SULAFAT_NODE=%~dp0runtime\node.exe") else (set "SULAFAT_NODE=node")
"%SULAFAT_NODE%" "%~dp0desktop\src\cli.js" open %*
exit /b %ERRORLEVEL%
