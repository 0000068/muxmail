fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "connect_sidebar",
        "switch_tab",
        "reload_active_tab",
        "hide_to_tray",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to build MuxMail resources and command permissions");
}
