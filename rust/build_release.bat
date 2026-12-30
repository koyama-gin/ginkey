@echo off
setlocal
title Build TriKey Win11 Native Rust Release (.exe)

where link.exe >nul 2>&1
if %errorlevel%==0 (
    echo [MSVC] Found link.exe - building release...
    cargo build --release
    goto :check_result
)

:: Try auto-loading Visual Studio / Build Tools vcvars64.bat if installed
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

:: Fallback: check if Rust GNU toolchain (MinGW) is installed
rustup toolchain list | findstr /i "x86_64-pc-windows-gnu" >nul 2>&1
if %errorlevel%==0 (
    echo [GNU] Building with stable-x86_64-pc-windows-gnu ^(no Visual Studio needed^)...
    cargo +stable-x86_64-pc-windows-gnu build --release
    goto :check_result
)

echo.
echo ========================================================================
echo [LOI] Chua cai linker link.exe ^(Visual Studio C++ Build Tools^).
echo Chon 1 trong 2 cach sau ^(chay trong PowerShell/CMD roi chay lai file nay^):
echo.
echo   Cach 1 ^(NHANH NHAT - cai MSVC Build Tools qua WinGet^):
echo     winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
echo.
echo   Cach 2 ^(NHE HON - dung Rust GNU toolchain, khong can Visual Studio^):
echo     rustup toolchain install stable-x86_64-pc-windows-gnu
echo     rustup default stable-x86_64-pc-windows-gnu
echo ========================================================================
pause
exit /b 1

:check_result
if errorlevel 1 (
    echo.
    echo [FAIL] Build that bai! Xem thong bao loi o tren.
    pause
    exit /b 1
)
echo.
echo [OK] Build thanh cong! File EXE: target\release\trikey-win11.exe
pause
