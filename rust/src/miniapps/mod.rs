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
            cmd.arg("--miniapp").arg(app_id);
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
