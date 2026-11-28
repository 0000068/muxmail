fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_config_state",
        "save_preferences",
        "test_and_connect_cloud_mail",
        "disconnect_cloud_mail",
        "test_and_connect_temp_mail",
        "disconnect_temp_mail",
        "clear_all_local_data",
        "fetch_unified_inbox",
        "create_temp_mailbox",
        "import_temp_mailbox",
        "delete_temp_mailbox",
        "copy_temp_mailbox_jwt",
        "mark_mail_read",
        "delete_mail",
        "download_cloud_attachment",
        "open_external_url",
        "copy_text",
        "hide_to_tray",
        "send_cloud_email",
        "get_sync_status",
        "toggle_dnd",
        "get_cached_inbox",
        "clear_mail_cache",
        "check_for_update",
        "download_and_install_update",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to build MuxMail resources and command permissions");
}
