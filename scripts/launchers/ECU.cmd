@echo off
rem ECU Pocket OS launcher for Windows - MECU Interactive
rem Runs only when you start it. Picks the binary matching this PC's CPU.
rem
rem Double-clicked (no arguments): opens ECU in its own Windows Terminal
rem window, sized for the dashboard, if Windows Terminal is installed.
rem Otherwise, or when run with arguments or from inside Windows Terminal,
rem ECU runs right here in the current console.
rem Set ECU_NO_WT=1 to always use the current console.
rem
rem No parenthesised blocks around paths: folder names may contain ( ) or &.
setlocal
set "ARCH=x86_64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ARCH=aarch64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "ARCH=aarch64"
set "ECU_BIN=%~dp0bin\windows-%ARCH%\ecu.exe"
if not exist "%ECU_BIN%" goto missing

if not "%~1"=="" goto inline
if defined WT_SESSION goto inline
if defined ECU_NO_WT goto inline
where wt.exe >nul 2>nul
if errorlevel 1 goto inline

rem Window options (-w, --size) must come before the new-tab subcommand and
rem its options (--title, --tabColor, -d); wt.exe rejects them afterwards.
rem "%~dp0." avoids a trailing backslash before the closing quote.
set WT_ARGS=-w new --size 120,36 new-tab --title "ECU Pocket OS" --tabColor "#3DFF8A" -d "%~dp0." "%ECU_BIN%"
if defined ECU_LAUNCHER_DRYRUN goto dryrun
wt.exe %WT_ARGS%
if errorlevel 1 goto inline
exit /b 0

:dryrun
echo wt.exe %WT_ARGS%
exit /b 0

:inline
"%ECU_BIN%" %*
exit /b %ERRORLEVEL%

:missing
echo ECU Pocket OS: no Windows %ARCH% build in this package.
echo The offline dashboard still works: open web\index.html in a browser.
pause
exit /b 1
