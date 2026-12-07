@echo off
rem ECU Pocket OS launcher for Windows - MECU Interactive
rem Runs only when you start it. Picks the binary matching this PC's CPU.
rem
rem Double-clicked (no arguments): opens the ECU shell in its own Windows
rem Terminal window, sized for the dashboard: the dashboard first, then an
rem ECU prompt (ecu on PATH for that window only). Without Windows Terminal,
rem or with ECU_NO_WT=1, the ECU shell opens in this console instead.
rem
rem With arguments (ECU.cmd hash file.iso): runs that one command here.
rem From inside an existing Windows Terminal: opens the dashboard here.
rem
rem No parenthesised blocks around paths: folder names may contain ( ) or &.
rem cmd.exe is started by absolute path, never looked up on the drive.
setlocal DisableDelayedExpansion
set "ECU_CMD=%SystemRoot%\System32\cmd.exe"
set "ARCH=x86_64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ARCH=aarch64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "ARCH=aarch64"
set "ECU_BIN=%~dp0bin\windows-%ARCH%\ecu.exe"
if not exist "%ECU_BIN%" goto missing

if not "%~1"=="" goto inline
if defined WT_SESSION goto inline
if defined ECU_NO_WT goto shellhere
where wt.exe >nul 2>nul
if errorlevel 1 goto shellhere

rem Window options (-w, --size) must come before the new-tab subcommand and
rem its options (--title, --tabColor, -d); wt.exe rejects them afterwards.
rem "%~dp0." avoids a trailing backslash before the closing quote. The shell
rem script is given relative to -d, so odd folder names never need quoting.
set WT_ARGS=-w new --size 120,36 new-tab --title "ECU Pocket OS" --tabColor "#3DFF8A" -d "%~dp0." "%ECU_CMD%" /k shell\ecu-shell.cmd
if defined ECU_LAUNCHER_DRYRUN goto dryrun
wt.exe %WT_ARGS%
if errorlevel 1 goto shellhere
exit /b 0

:dryrun
echo wt.exe %WT_ARGS%
exit /b 0

:shellhere
cd /d "%~dp0"
"%ECU_CMD%" /k shell\ecu-shell.cmd
exit /b 0

:inline
"%ECU_BIN%" %*
exit /b %ERRORLEVEL%

:missing
echo ECU Pocket OS: no Windows %ARCH% build in this package.
echo The offline dashboard still works: open web\index.html in a browser.
pause
exit /b 1
