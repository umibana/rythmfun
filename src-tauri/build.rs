fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/headphone-volume/src");
        println!("cargo:rerun-if-changed={}", source.display());
        let compiler = std::path::PathBuf::from(std::env::var_os("WINDIR").expect("WINDIR"))
            .join("Microsoft.NET/Framework64/v4.0.30319/csc.exe");
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("RythmFun.HeadphoneVolume.exe");
        let sources: Vec<_> = std::fs::read_dir(&source).unwrap().map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "cs")).collect();
        let result = std::process::Command::new(compiler).args(["/nologo", "/target:winexe", "/platform:x64", "/optimize+"])
            .arg(format!("/out:{}", output.display())).args(sources).output().expect("compile embedded audio helper");
        assert!(result.status.success(), "audio helper compilation: {} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    }
    // The desktop executable links the Rust library directly. MinGW must not
    // auto-export its implementation symbols from the scaffolding cdylib: a
    // debug build can otherwise exceed PE's 65,535-export limit. Explicit
    // exports remain controlled by rustc's definition file.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo:rustc-link-arg-cdylib=-Wl,--exclude-all-symbols");
    }
    println!("cargo:rerun-if-changed=windows.manifest");
    let attributes = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows.manifest")))
        .app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "controller_snapshot", "override_display_recovery", "load_games", "save_games", "load_cards", "save_cards",
            "load_prefs", "save_prefs", "load_wallpaper", "save_wallpaper", "launch",
            "pick_game_path", "majdata_inventory", "import_majdata",
            "maimai_open", "maimai_poll", "maimai_submit", "maimai_save",
        ]),
    );
    tauri_build::try_build(attributes).expect("failed to build launcher permissions")
}
