@echo off
setlocal
title Build Ginkey Native Rust Release (.exe)

where link.exe >nul 2>&1
if %errorlevel%==0 (
    echo [MSVC] Found link.exe - building release...
    cargo build --release
    goto :check_result
)

for %%P in (
    "%ProgramFiles%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles%\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
    "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) do (
    if exist %%~P (
        echo [MSVC] Loading %%~P ...
        call %%~P >nul
        cargo build --release
        goto :check_result
    )
)

rustup toolchain list | findstr /i "x86_64-pc-windows-gnu" >nul 2>&1
if %errorlevel%==0 (
    echo [GNU] Building with stable-x86_64-pc-windows-gnu ^(no Visual Studio needed^)...
    cargo +stable-x86_64-pc-windows-gnu build --release
    goto :check_result
)

echo [ERROR] Missing link.exe or Rust GNU toolchain.
pause
exit /b 1

:check_result
if errorlevel 1 (
    echo [FAIL] Build failed.
    pause
    exit /b 1
)
echo.
echo [OK] Build succeeded! Output EXE: target\release\ginkey.exe
pause
