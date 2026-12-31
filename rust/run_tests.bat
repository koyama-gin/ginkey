@echo off
setlocal
title Ginkey Rust Tests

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
echo [ERROR] Missing link.exe or Rust GNU toolchain.
:done
pause
