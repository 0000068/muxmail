mod adapters;
mod commands;
mod config;
mod download;
mod http;
mod inbox;
mod tray;

use tauri::Manager;
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

fn geometry_flags() -> StateFlags {
    // A hidden tray window must still open visibly on the next launch.
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = tray::reveal(app) {
                eprintln!("Cannot reveal main window: {error}");
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(geometry_flags())
                .build(),
        )
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_clipboard_manager::init())
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window
                    .try_state::<config::Store>()
                    .is_some_and(|s| s.read().prefs.close_to_tray)
                {
                    api.prevent_close();
                    if let Err(e) = window.hide() {
                        eprintln!("Hide window: {e}");
                    }
                } else if let Err(e) = window.app_handle().save_window_state(geometry_flags()) {
                    eprintln!("Save window geometry: {e}");
                }
            }
        })
        .setup(|app| {
            app.manage(config::Store::open(app.path().app_config_dir()?)?);
            app.manage(http::Http::new()?);
            tray::install(app.handle())?;
            tray::main_window(app.handle())?.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config_state,
            commands::save_preferences,
            commands::test_and_connect_cloud_mail,
            commands::disconnect_cloud_mail,
            commands::test_and_connect_temp_mail,
            commands::disconnect_temp_mail,
            commands::clear_all_local_data,
            commands::fetch_unified_inbox,
            commands::create_temp_mailbox,
            commands::import_temp_mailbox,
            commands::delete_temp_mailbox,
            commands::copy_temp_mailbox_jwt,
            commands::mark_mail_read,
            commands::delete_mail,
            commands::download_cloud_attachment,
            commands::open_external_url,
            commands::copy_text,
            commands::hide_to_tray,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run MuxMail");
}
