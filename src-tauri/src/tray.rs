use tauri::{
    image::Image,
    menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindow, Wry,
};
use tauri_plugin_window_state::AppHandleExt;

use crate::{config::Store, geometry_flags, sync::SyncHandle};

pub struct TrayState {
    dnd_item: CheckMenuItem<Wry>,
}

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

pub fn is_focused_visible(app: &AppHandle) -> bool {
    main_window(app)
        .ok()
        .is_some_and(|w| {
            w.is_visible().unwrap_or(false)
                && !w.is_minimized().unwrap_or(false)
                && w.is_focused().unwrap_or(false)
        })
}

fn toggle(app: &AppHandle) -> tauri::Result<()> {
    let main = main_window(app)?;
    if main.is_visible()? && !main.is_minimized()? {
        main.hide()
    } else {
        reveal(app)
    }
}

pub fn toggle_global(app: &AppHandle) -> tauri::Result<()> {
    let main = main_window(app)?;
    if main.is_visible()? && !main.is_minimized()? && main.is_focused()? {
        main.hide()
    } else {
        reveal(app)
    }
}

pub fn set_dnd_checked(app: &AppHandle, enabled: bool) {
    if let Some(state) = app.try_state::<TrayState>() {
        let _ = state.dnd_item.set_checked(enabled);
    }
}

pub fn update_tooltip(app: &AppHandle, unread: usize) {
    if let Some(tray) = app.tray_by_id("muxmail") {
        let tip = if unread > 0 {
            format!("MuxMail · {unread} 封未读")
        } else {
            "MuxMail".to_owned()
        };
        let _ = tray.set_tooltip(Some(&tip));
    }
}

pub fn install(app: &AppHandle, dnd_enabled: bool) -> tauri::Result<()> {
    let dnd_item = CheckMenuItemBuilder::with_id("dnd", "勿扰模式")
        .checked(dnd_enabled)
        .build(app)?;
    let menu = MenuBuilder::new(app)
        .text("show", "显示主窗口")
        .text("all", "全部邮件")
        .text("cloud", "主力邮局")
        .text("temp", "临时邮箱")
        .separator()
        .item(&dnd_item)
        .separator()
        .text("quit", "退出 MuxMail")
        .build()?;
    app.manage(TrayState { dnd_item });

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
                "dnd" => {
                    if let Some(store) = app.try_state::<Store>() {
                        let next = !store.read().prefs.dnd;
                        if store
                            .update(|c| {
                                c.prefs.dnd = next;
                                Ok(())
                            })
                            .is_ok()
                        {
                            set_dnd_checked(app, next);
                            let _ = app.emit("app:dnd", next);
                            if let Some(sync) = app.try_state::<SyncHandle>() {
                                sync.emit_status(app, next);
                            }
                        }
                    }
                    Ok(())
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
