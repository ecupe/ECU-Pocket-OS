@echo off
rem ECU Pocket OS launcher for Windows - MECU Interactive
rem Runs only when you start it. Picks the binary matching this PC's CPU.
setlocal
set "ECU_ROOT=%~dp0"
set "ARCH=x86_64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ARCH=aarch64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "ARCH=aarch64"
set "ECU_BIN=%ECU_ROOT%bin\windows-%ARCH%\ecu.exe"
if not exist "%ECU_BIN%" (
  echo ECU Pocket OS: no Windows %ARCH% build in this package.
  echo Expected: %ECU_BIN%
  echo The offline dashboard still works: open web\index.html in a browser.
  pause
  exit /b 1
)
"%ECU_BIN%" %*
endlocal
