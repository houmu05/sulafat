@echo off
setlocal
chcp 65001 >nul
set "PATH=%PATH:"=%"
if exist "%~dp0..\..\runtime\node.exe" (set "SULAFAT_NODE=%~dp0..\..\runtime\node.exe") else (set "SULAFAT_NODE=node")
"%SULAFAT_NODE%" "%~dp0..\src\cli.js" %*
exit /b %ERRORLEVEL%
