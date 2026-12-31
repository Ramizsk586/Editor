@echo off
setlocal

cd /d "%~dp0.."
if errorlevel 1 (
    echo Failed to open the project directory.
    exit /b 1
)

if not exist "dist\editor.exe" (
    echo dist\editor.exe was not found.
    echo Run bat\build.bat first to build the editor.
    exit /b 1
)

start "" "dist\editor.exe" %*
exit /b 0
