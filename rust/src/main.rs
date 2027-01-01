#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use ginkey::core::config::TriKeyConfig;
use ginkey::core::engine::TriKeyEngine;
use ginkey::miniapps::MiniAppHost;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--miniapp" {
        #[cfg(windows)]
        match args[2].as_str() {
            "jp_vocab" => ginkey::miniapps::jp_vocab::run_jp_vocab_window(),
            "jp_vocab_manager" => ginkey::miniapps::jp_vocab::run_jp_vocab_manager_window(),
            "ai_coach" => ginkey::miniapps::ai_coach_overlay::run_ai_coach_window(),
            _ => {}
        }
        return;
    }

    let ai_cfg = ginkey::core::ai_coach::AiCoachConfig::load_or_create();
    let tcfg = TriKeyConfig {
        jp_sentence_mode: ai_cfg.jp_sentence_mode,
        ..Default::default()
    };
    let engine = Arc::new(Mutex::new(TriKeyEngine::new(tcfg)));
    let miniapps = Arc::new(Mutex::new(MiniAppHost::new()));

    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::ptr::null;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};

        extern "system" {
            fn CreateMutexW(
                lp_mutex_attributes: *const c_void,
                b_initial_owner: i32,
                lp_name: *const u16,
            ) -> *mut c_void;
        }

        let mutex_name: Vec<u16> = "Local\\GinkeySingleInstance"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let h_mutex = unsafe { CreateMutexW(null(), 0, mutex_name.as_ptr()) };
        if !h_mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(h_mutex as _) };
            return;
        }

        use ginkey::platform::candidate_window::win::ensure_started as ensure_cand_started;
        use ginkey::platform::toast::win::ensure_started as ensure_toast_started;
        use ginkey::platform::tray_icon::win::start_tray_thread;
        use ginkey::platform::win32_backend::win::{run_global_hook, set_switch_hotkey, Win32Injector};
        set_switch_hotkey(&ai_cfg.switch_hotkey);
        ensure_toast_started();
        ensure_cand_started();
        {
            let mut host = miniapps.lock().unwrap();
            if ai_cfg.jp_vocab_enabled {
                host.start("jp_vocab");
            }
            if ai_cfg.enabled {
                host.start("ai_coach");
            }
        }
        start_tray_thread(engine.clone(), miniapps.clone());
        let injector = Arc::new(Win32Injector::new());
        run_global_hook(engine, injector);
        miniapps.lock().unwrap_or_else(|e| e.into_inner()).stop_all();
        if !h_mutex.is_null() {
            unsafe { CloseHandle(h_mutex as _) };
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (ai_cfg, engine, miniapps);
        println!("Ginkey (Rust) core ready. Build on Windows 11 with build_release.bat.");
    }
}
