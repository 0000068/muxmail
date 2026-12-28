mod adapters;
mod cache;
mod commands;
mod config;
mod download;
mod dpapi;
mod http;
mod inbox;
mod notification;
mod sync;
mod tray;
mod updater;

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

fn geometry_flags() -> StateFlags {
    // A hidden tray window must still open visibly on the next launch.
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

fn global_hotkey() -> Shortcut {
    Shortcut::new(Some(Modifiers::ALT), Code::KeyM)
}

pub fn apply_global_shortcut(
    app: &AppHandle,
    enabled: bool,
    sync: &sync::SyncHandle,
    dnd: bool,
) -> bool {
    let shortcut = global_hotkey();
    let manager = app.global_shortcut();
    let registered = if enabled {
        if manager.is_registered(shortcut) {
            true
        } else {
            manager.register(shortcut).is_ok()
        }
    } else {
        let _ = manager.unregister(shortcut);
        false
    };
    sync.set_shortcut_registered(app, registered, dnd);
    registered
}

pub fn run() {
    // rustls 0.23 requires an installed process-level CryptoProvider for tokio-tungstenite.
    // Keep `ring` to avoid native CMake/NASM build toolchain requirements from `aws-lc-rs` on Windows.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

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
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed
                        && shortcut.matches(Modifiers::ALT, Code::KeyM)
                    {
                        if let Err(error) = tray::toggle_global(app) {
                            eprintln!("Global shortcut toggle: {error}");
                        }
                    }
                })
                .build(),
        )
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
            let config_dir = app.path().app_config_dir()?;
            let store = config::Store::open_recovering(config_dir.clone());
            let prefs = store.read().prefs;
            app.manage(store);
            app.manage(cache::MailCache::open(config_dir));
            app.manage(http::Http::new()?);
            app.manage(notification::Notifier::default());

            let sync_handle = sync::SyncHandle::new(prefs.dnd);
            apply_global_shortcut(
                app.handle(),
                prefs.global_shortcut_enabled,
                &sync_handle,
                prefs.dnd,
            );
            app.manage(sync_handle);

            tray::install(app.handle(), prefs.dnd)?;
            sync::start(app.handle().clone());

            let started_by_autostart = std::env::args().any(|arg| arg == "--autostart");
            if !(started_by_autostart && prefs.close_to_tray) {
                tray::main_window(app.handle())?.show()?;
            }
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
            commands::send_cloud_email,
            commands::get_sync_status,
            commands::toggle_dnd,
            commands::get_cached_inbox,
            commands::clear_mail_cache,
            commands::check_for_update,
            commands::download_and_install_update,
            commands::download_cloud_attachment,
            commands::open_external_url,
            commands::copy_text,
            commands::hide_to_tray,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run MuxMail");
}
