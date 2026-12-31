pub mod ai_coach_overlay;
pub mod jp_vocab;

use std::collections::HashMap;
use std::process::{Child, Command};

pub struct MiniAppHost {
    procs: HashMap<String, Child>,
}

impl Default for MiniAppHost {
    fn default() -> Self {
        Self::new()
    }
}

impl MiniAppHost {
    pub fn new() -> Self {
        Self { procs: HashMap::new() }
    }

    pub fn is_running(&mut self, app_id: &str) -> bool {
        if let Some(child) = self.procs.get_mut(app_id) {
            match child.try_wait() {
                Ok(None) => return true,
                _ => {
                    self.procs.remove(app_id);
                }
            }
        }
        false
    }

    pub fn start(&mut self, app_id: &str) -> bool {
        if self.is_running(app_id) {
            return true;
        }
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = Command::new(exe);
            cmd.arg("--miniapp")
                .arg(app_id)
                .arg("--parent-pid")
                .arg(std::process::id().to_string());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            if let Ok(child) = cmd.spawn() {
                self.procs.insert(app_id.to_string(), child);
                return true;
            }
        }
        false
    }

    pub fn stop(&mut self, app_id: &str) {
        if let Some(mut child) = self.procs.remove(app_id) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn toggle(&mut self, app_id: &str) -> bool {
        if self.is_running(app_id) {
            self.stop(app_id);
            false
        } else {
            self.start(app_id)
        }
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.procs.keys().cloned().collect();
        for k in keys {
            self.stop(&k);
        }
    }
}

#[cfg(windows)]
pub fn is_parent_alive() -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};

    const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
    static PARENT_PID: OnceLock<Option<u32>> = OnceLock::new();

    let pid_opt = *PARENT_PID.get_or_init(|| {
        let mut args = std::env::args();
        while let Some(a) = args.next() {
            if a == "--parent-pid" {
                return args.next().and_then(|v| v.parse::<u32>().ok());
            }
        }
        None
    });

    let Some(pid) = pid_opt else { return true };
    unsafe {
        let h = OpenProcess(SYNCHRONIZE_ACCESS, 0, pid);
        if h.is_null() {
            return false;
        }
        let wait = WaitForSingleObject(h, 0);
        CloseHandle(h);
        wait != 0
    }
}
