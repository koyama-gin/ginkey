@echo off
setlocal
title TriKey Win11 Rust Tests (999 Hardest Edge Cases)

where link.exe >nul 2>&1
if %errorlevel%==0 (
    cargo test -- --nocapture
    goto :done
)
rustup toolchain list | findstr /i "x86_64-pc-windows-gnu" >nul 2>&1
if %errorlevel%==0 (
    cargo +stable-x86_64-pc-windows-gnu test -- --nocapture
    goto :done
)
echo [LOI] Chua co linker link.exe hoac Rust GNU toolchain. Hay xem huong dan trong build_release.bat.
:done
pause
