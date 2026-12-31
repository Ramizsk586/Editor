@echo off
setlocal

if not exist "%~dp0..\dist\editor.exe" (
    echo dist\editor.exe was not found.
    echo Run bat\build.bat first to build the editor.
    exit /b 1
)

start "" "%~dp0..\dist\editor.exe" %*
exit /b 0
