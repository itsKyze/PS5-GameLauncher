use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=PS5_PAYLOAD_ZIP");
    println!("cargo:rerun-if-env-changed=PS5_VERSION");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=ui/style.css");
    println!("cargo:rerun-if-changed=ui/app.js");
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=../renderer/assets/icon.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let payload_dest = out_dir.join("payload.zip");

    // Copy real payload zip when provided by scripts/build-rust.js; otherwise write an empty placeholder
    // so `cargo check` / UI testing compiles cleanly.
    if let Ok(src) = env::var("PS5_PAYLOAD_ZIP") {
        let p = PathBuf::from(&src);
        if p.exists() {
            println!("cargo:rerun-if-changed={}", p.display());
            fs::copy(&p, &payload_dest).expect("failed to copy PS5_PAYLOAD_ZIP to OUT_DIR");
        } else {
            fs::write(&payload_dest, []).expect("failed to write empty payload placeholder");
        }
    } else {
        fs::write(&payload_dest, []).expect("failed to write empty payload placeholder");
    }

    // Embed Windows exe icon and version info
    if env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("../src-tauri/icons/icon.ico");
        res.set("ProductName", "PS5 Game Launcher");
        res.set("FileDescription", "PS5 Game Launcher Setup");
        res.set("CompanyName", "Kyze");
        if let Ok(ver) = env::var("PS5_VERSION") {
            res.set("FileVersion", &ver);
            res.set("ProductVersion", &ver);
        }
        let _ = res.compile();
    }
}
