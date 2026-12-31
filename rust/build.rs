use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/trikey.rc");
    println!("cargo:rerun-if-changed=assets/trikey.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let out_obj = out_dir.join("trikey_res.o");
        let status = Command::new("windres")
            .args(["-I", "assets", "assets/trikey.rc", "-O", "coff", "-o"])
            .arg(&out_obj)
            .status()
            .expect("failed to execute windres");
        assert!(status.success(), "windres failed compiling assets/trikey.rc");
        println!("cargo:rustc-link-arg-bin=trikey-win11={}", out_obj.display());
    } else {
        let out_res = out_dir.join("trikey_res.res");
        let status = Command::new("rc.exe")
            .args(["/nologo", "/i", "assets", "/fo"])
            .arg(&out_res)
            .arg("assets/trikey.rc")
            .status()
            .expect("failed to execute rc.exe");
        assert!(status.success(), "rc.exe failed compiling assets/trikey.rc");
        println!("cargo:rustc-link-arg-bin=trikey-win11={}", out_res.display());
    }
}
