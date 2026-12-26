@echo off
rem Opens the desktop window. Running openrustygb.exe by itself runs the read-only probe.
setlocal
"%~dp0openrustygb.exe" --gui
if not "%ERRORLEVEL%"=="0" (
    echo.
    echo OpenRustyGB exited with code %ERRORLEVEL%.
    pause
)
