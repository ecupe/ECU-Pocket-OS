@echo off
rem ECU Pocket OS launcher for Windows - MECU Interactive
rem Runs only when you start it. Picks the binary matching this PC's CPU.
rem No parenthesised blocks around paths: folder names may contain ( ) or &.
setlocal
set "ARCH=x86_64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ARCH=aarch64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "ARCH=aarch64"
set "ECU_BIN=%~dp0bin\windows-%ARCH%\ecu.exe"
if not exist "%ECU_BIN%" goto missing
"%ECU_BIN%" %*
exit /b %ERRORLEVEL%

:missing
echo ECU Pocket OS: no Windows %ARCH% build in this package.
echo The offline dashboard still works: open web\index.html in a browser.
pause
exit /b 1
