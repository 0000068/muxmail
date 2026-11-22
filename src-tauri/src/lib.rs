mod commands;
mod config;
mod state;
mod tray;
mod window;

use tauri::Manager;
use tauri_plugin_window_state::StateFlags;

fn geometry_flags() -> StateFlags {
    // A hidden tray window must still open visibly on the next launch.
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = window::reveal(app) {
                eprintln!("Cannot reveal main window: {error}");
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(geometry_flags())
                .build(),
        )
        .setup(|app| {
            let config = config::load(app.handle())?;
            app.manage(state::Tabs::default());
            let main = window::create(app.handle(), &config)?;
            tray::install(app.handle())?;
            main.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::connect_sidebar,
            commands::switch_tab,
            commands::reload_active_tab,
            commands::hide_to_tray,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run MuxMail");
}
