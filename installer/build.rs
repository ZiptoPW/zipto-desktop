use std::path::PathBuf;

use tauri_build::{AppManifest, Attributes};

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let app_exe = std::env::var("ZIPTO_APP_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target").join("release").join("zipto-desktop.exe"));
    println!("cargo:rerun-if-env-changed=ZIPTO_APP_EXE");
    println!("cargo:rerun-if-changed={}", app_exe.display());

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("app.bin");
    match std::fs::read(&app_exe) {
        Ok(bytes) => std::fs::write(&out, bytes).expect("write app.bin"),
        Err(_) => {
            println!("cargo:warning=Zipto app not found at {}, build it first with `cargo tauri build --no-bundle`", app_exe.display());
            std::fs::write(&out, []).expect("write app.bin");
        }
    }

    let conf = root.join("tauri.conf.json");
    println!("cargo:rerun-if-changed={}", conf.display());
    let version = std::fs::read_to_string(&conf)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|json| json["version"].as_str().map(String::from))
        .unwrap_or_else(|| "0.0.0".into());
    println!("cargo:rustc-env=ZIPTO_APP_VERSION={version}");

    tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&[
        "setup_info",
        "pick_folder",
        "start_install",
        "start_uninstall",
        "finish",
    ])))
    .expect("tauri build");
}
