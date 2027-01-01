@echo off
setlocal

cd /d "%~dp0.."
if errorlevel 1 (
    echo Failed to open the project directory.
    exit /b 1
)

echo Building the editor in release mode...
cargo build --release
if errorlevel 1 (
    echo Build failed. The existing editor executable was not replaced.
    exit /b 1
)

if not exist "target\release\editor.exe" (
    echo Build completed, but target\release\editor.exe was not found.
    exit /b 1
)

if not exist "dist" mkdir "dist"
if errorlevel 1 (
    echo Failed to create the dist directory.
    exit /b 1
)

copy /Y "target\release\editor.exe" "dist\Rusty Coder.new.exe" >nul
if errorlevel 1 (
    echo Failed to stage the new Rusty Coder executable.
    exit /b 1
)

move /Y "dist\Rusty Coder.new.exe" "dist\Rusty Coder.exe" >nul
if errorlevel 1 (
    echo Failed to replace dist\Rusty Coder.exe. Close Rusty Coder if it is running.
    del /Q "dist\Rusty Coder.new.exe" >nul 2>nul
    exit /b 1
)

if exist "dist\editor.exe" del /Q "dist\editor.exe" >nul 2>nul
echo Updated dist\Rusty Coder.exe.
echo Cleaning the project's Cargo build cache...
cargo clean
if errorlevel 1 (
    echo The editor was updated, but Cargo cache cleanup failed.
    exit /b 1
)

echo Build, replacement, and cache cleanup completed successfully.
exit /b 0
