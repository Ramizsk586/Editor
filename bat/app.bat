@echo off
setlocal

if not exist "%~dp0..\dist\Rusty Coder.exe" (
    echo dist\Rusty Coder.exe was not found.
    echo Run bat\build.bat first to build Rusty Coder.
    exit /b 1
)

start "" "%~dp0..\dist\Rusty Coder.exe" %*
exit /b 0
