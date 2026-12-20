@echo off
rem AetherDeploy launcher. The script asks for Administrator privileges itself.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0AetherDeploy.ps1"
if errorlevel 1 pause
