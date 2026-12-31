//! Windows Startup (HKCU\...\Run) management using built-in reg.exe.

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "Ginkey";
#[cfg(windows)]
const LEGACY_VALUE_NAME: &str = "TriKeyWin11";

#[cfg(windows)]
pub fn is_startup_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let expected = exe.display().to_string().to_ascii_lowercase();
    let Ok(out) = Command::new("reg")
        .args(["query", RUN_KEY, "/v", VALUE_NAME])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
    stdout.contains(&expected)
}

#[cfg(windows)]
pub fn set_startup_enabled(enable: bool) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    if enable {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let _ = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", LEGACY_VALUE_NAME, "/f"])
            .creation_flags(0x08000000)
            .status();
        let exe_val = format!("\"{}\"", exe.display());
        Command::new("reg")
            .args([
                "add",
                RUN_KEY,
                "/v",
                VALUE_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &exe_val,
                "/f",
            ])
            .creation_flags(0x08000000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        let _ = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", LEGACY_VALUE_NAME, "/f"])
            .creation_flags(0x08000000)
            .status();
        Command::new("reg")
            .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
            .creation_flags(0x08000000)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

#[cfg(not(windows))]
pub fn is_startup_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_startup_enabled(_enable: bool) -> bool {
    false
}
