use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, AppHandle, LogicalPosition, LogicalSize,
    Manager, Webview, WebviewUrl, Window, WindowEvent,
};

use crate::{
    config::Config,
    state::{Tab, Tabs},
};

pub const MAIN: &str = "main";
pub const SIDEBAR: &str = "sidebar";
const RAIL: f64 = 56.0;

fn logical_size(window: &Window) -> tauri::Result<LogicalSize<f64>> {
    Ok(window.inner_size()?.to_logical(window.scale_factor()?))
}

fn bounds(size: LogicalSize<f64>, sidebar: bool) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let (x, width) = if sidebar {
        (0.0, RAIL)
    } else {
        (RAIL, (size.width - RAIL).max(1.0))
    };
    (
        LogicalPosition::new(x, 0.0),
        LogicalSize::new(width, size.height.max(1.0)),
    )
}

fn layout_to(window: &Window, size: LogicalSize<f64>) -> tauri::Result<()> {
    // Ignore the transient 0x0 client area when Windows minimizes the parent.
    if size.width == 0.0 || size.height == 0.0 {
        return Ok(());
    }
    for view in window.webviews() {
        let (position, size) = bounds(size, view.label() == SIDEBAR);
        view.set_position(position)?;
        view.set_size(size)?;
    }
    Ok(())
}

pub fn create(app: &AppHandle, config: &Config) -> tauri::Result<Window> {
    let main = WindowBuilder::new(app, MAIN)
        .title("MuxMail")
        .inner_size(1200.0, 800.0)
        .min_inner_size(840.0, 560.0)
        .visible(false)
        .build()?;

    let size = logical_size(&main)?;
    let profiles = app.path().app_local_data_dir()?.join("profiles");
    let (position, content) = bounds(size, false);
    for (tab, url) in [(Tab::Mail, &config.mail_url), (Tab::Temp, &config.temp_url)] {
        let child = WebviewBuilder::new(tab.label(), WebviewUrl::External(url.clone()))
            .data_directory(profiles.join(tab.label()));
        let view = main.add_child(child, position, content)?;
        if tab == Tab::Temp {
            view.hide()?;
        }
    }
    let (position, rail) = bounds(size, true);
    main.add_child(
        WebviewBuilder::new(SIDEBAR, WebviewUrl::App("index.html".into())),
        position,
        rail,
    )?;
    let window = main.clone();
    let close_to_tray = config.close_to_tray;
    main.on_window_event(move |event| {
        let result = match event {
            WindowEvent::Resized(physical) => window
                .scale_factor()
                .and_then(|scale| layout_to(&window, physical.to_logical(scale))),
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                new_inner_size,
                ..
            } => layout_to(&window, new_inner_size.to_logical(*scale_factor)),
            WindowEvent::CloseRequested { api, .. } if close_to_tray => {
                api.prevent_close();
                window.hide()
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            eprintln!("Main window event: {error}");
        }
    });
    layout_to(&main, logical_size(&main)?)?;
    Ok(main)
}

pub fn main_window(app: &AppHandle) -> tauri::Result<Window> {
    app.get_window(MAIN).ok_or(tauri::Error::WindowNotFound)
}

pub fn reveal(app: &AppHandle) -> tauri::Result<()> {
    let window = main_window(app)?;
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}

fn view(app: &AppHandle, tab: Tab) -> tauri::Result<Webview> {
    app.get_webview(tab.label())
        .ok_or(tauri::Error::WebviewNotFound)
}

pub fn switch(app: &AppHandle, target: Tab) -> tauri::Result<()> {
    let tabs = app.state::<Tabs>();
    let active = tabs.active();
    if active != target {
        let current = view(app, active)?;
        let next = view(app, target)?;
        next.show()?;
        if let Err(error) = current.hide() {
            let _ = next.hide();
            return Err(error);
        }
        tabs.select(target)?;
    }
    Ok(())
}

pub fn reload(app: &AppHandle) -> tauri::Result<()> {
    view(app, app.state::<Tabs>().active())?.reload()
}
