fn main() {
    // The desktop executable links the Rust library directly. MinGW must not
    // auto-export its implementation symbols from the scaffolding cdylib: a
    // debug build can otherwise exceed PE's 65,535-export limit. Explicit
    // exports remain controlled by rustc's definition file.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        println!("cargo:rustc-link-arg-cdylib=-Wl,--exclude-all-symbols");
    }
    let attributes = tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "controller_snapshot", "load_games", "save_games", "load_cards", "save_cards",
            "load_prefs", "save_prefs", "load_wallpaper", "save_wallpaper", "launch",
            "pick_game_path", "majdata_inventory", "import_majdata",
            "maimai_open", "maimai_poll", "maimai_submit", "maimai_save",
        ]),
    );
    tauri_build::try_build(attributes).expect("failed to build launcher permissions")
}
