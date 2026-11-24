use tauri::{
    image::Image,
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindow,
};
use tauri_plugin_window_state::AppHandleExt;

use crate::geometry_flags;

pub fn main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)
}
pub fn reveal(app: &AppHandle) -> tauri::Result<()> {
    let w = main_window(app)?;
    w.show()?;
    w.unminimize()?;
    w.set_focus()
}

fn toggle(app: &AppHandle) -> tauri::Result<()> {
    let main = main_window(app)?;
    if main.is_visible()? && !main.is_minimized()? {
        main.hide()
    } else {
        reveal(app)
    }
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("show", "显示主窗口")
        .text("all", "全部邮件")
        .text("cloud", "主力邮局")
        .text("temp", "临时邮箱")
        .separator()
        .text("quit", "退出 MuxMail")
        .build()?;
    TrayIconBuilder::with_id("muxmail")
        .icon(Image::from_bytes(include_bytes!("../icons/32x32.png"))?)
        .tooltip("MuxMail")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Err(error) = toggle(tray.app_handle()) {
                    eprintln!("Tray toggle: {error}");
                }
            }
        })
        .on_menu_event(|app, event| {
            let result = match event.id().as_ref() {
                "show" => reveal(app),
                filter @ ("all" | "cloud" | "temp") => {
                    reveal(app).and_then(|_| app.emit("tray:filter", filter))
                }
                "quit" => {
                    if let Err(error) = app.save_window_state(geometry_flags()) {
                        eprintln!("Cannot save window geometry: {error}");
                    }
                    app.exit(0);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                eprintln!("Tray menu: {error}");
            }
        })
        .build(app)?;
    Ok(())
}
