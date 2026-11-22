use tauri::{ipc::Channel, Manager, Webview};

use crate::{
    state::{Tab, Tabs},
    window,
};

// Capability window/webview selectors are ORed in Tauri v2. Require BOTH native
// labels here, even if a mail child later navigates to a bundled local page.
fn require_sidebar(caller: &Webview) -> Result<(), String> {
    if caller.label() == window::SIDEBAR && caller.window().label() == window::MAIN {
        Ok(())
    } else {
        Err("Only the local sidebar may use this command".into())
    }
}

#[tauri::command]
pub fn connect_sidebar(caller: Webview, selection: Channel<Tab>) -> Result<(), String> {
    require_sidebar(&caller)?;
    caller
        .state::<Tabs>()
        .connect(selection)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn switch_tab(caller: Webview, tab: Tab) -> Result<(), String> {
    require_sidebar(&caller)?;
    window::switch(caller.app_handle(), tab).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reload_active_tab(caller: Webview) -> Result<(), String> {
    require_sidebar(&caller)?;
    window::reload(caller.app_handle()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn hide_to_tray(caller: Webview) -> Result<(), String> {
    require_sidebar(&caller)?;
    caller.window().hide().map_err(|e| e.to_string())
}
