@echo off
rem ECU Pocket OS shell for Windows - MECU Interactive
rem
rem Started by ECU.cmd as "cmd.exe /k shell\ecu-shell.cmd". It puts ecu on the
rem PATH of THIS window only, opens the dashboard, then leaves you at an ECU
rem prompt where ECU commands and normal Windows commands both work.
rem Nothing on the host is changed: closing the window undoes everything.
rem
rem No setlocal: the settings must stay in effect for the interactive prompt.
rem No parenthesised blocks around paths: folder names may contain ( ) or &.
pushd "%~dp0.."
set "ECU_ROOT=%CD%"
set "ECU_ARCH=x86_64"
if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ECU_ARCH=aarch64"
if /I "%PROCESSOR_ARCHITEW6432%"=="ARM64" set "ECU_ARCH=aarch64"
set "PATH=%ECU_ROOT%\bin\windows-%ECU_ARCH%;%PATH%"
title ECU Pocket OS
if not defined ECU_SHELL_NO_DASHBOARD ecu.exe dashboard
echo.
ecu.exe version
echo.
echo   ecu help      list ECU commands        ecu         reopen the dashboard
echo   ecu doctor    check this machine       exit        close this window
echo   Windows commands work here too: ipconfig, ping, ssh, git, powershell
echo.
if defined WT_SESSION prompt $E[38;2;61;255;138mECU$E[0m$S$P$G$S
if not defined WT_SESSION prompt ECU$S$P$G$S
