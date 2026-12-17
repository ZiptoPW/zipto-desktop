fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "set_page",
            "set_client_presence",
            "open_external",
            "toggle_fullscreen",
            "shell_info",
            "shell_home",
            "shell_update",
            "set_theme",
            "shell_history",
            "shell_settings_menu",
            "menu_state",
            "menu_action",
            "menu_close",
            "menu_size",
            "menu_stats",
        ]),
    ))
    .expect("failed to run tauri build");
}
