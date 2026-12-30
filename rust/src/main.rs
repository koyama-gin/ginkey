#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use trikey_win11::core::config::TriKeyConfig;
use trikey_win11::core::engine::TriKeyEngine;
use trikey_win11::miniapps::MiniAppHost;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--miniapp" {
        #[cfg(windows)]
        match args[2].as_str() {
            "jp_vocab" => trikey_win11::miniapps::jp_vocab::run_jp_vocab_window(),
            "jp_vocab_manager" => trikey_win11::miniapps::jp_vocab::run_jp_vocab_manager_window(),
            "ai_coach" => trikey_win11::miniapps::ai_coach_overlay::run_ai_coach_window(),
            _ => {}
        }
        return;
    }

    let ai_cfg = trikey_win11::core::ai_coach::AiCoachConfig::load_or_create();
    let engine = Arc::new(Mutex::new(TriKeyEngine::new(TriKeyConfig::default())));
    let miniapps = Arc::new(Mutex::new(MiniAppHost::new()));

    #[cfg(windows)]
    {
        use trikey_win11::platform::tray_icon::win::start_tray_thread;
        use trikey_win11::platform::win32_backend::win::{run_global_hook, Win32Injector};
        {
            let mut host = miniapps.lock().unwrap();
            host.start("jp_vocab");
            if ai_cfg.enabled {
                host.start("ai_coach");
            }
        }
        start_tray_thread(engine.clone(), miniapps.clone());
        let injector = Arc::new(Win32Injector::new());
        run_global_hook(engine, injector);
        miniapps.lock().unwrap().stop_all();
    }

    #[cfg(not(windows))]
    {
        let _ = (ai_cfg, engine, miniapps);
        println!("TriKey Win11 (Rust) core ready. Build on Windows 11 with build_release.bat.");
    }
}
