use crate::{
    adapters::{cloud_mail, temp_mail, Source},
    config::*,
    download,
    http::{normalize_https_origin, Http},
    inbox::{self, Inbox},
    tray,
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use url::Url;

type Reply<T> = Result<T, String>;
const CHANGED: &str = "连接已变更，请重试";

#[tauri::command]
pub fn get_config_state(store: State<'_, Store>) -> PublicConfig {
    store.public()
}

#[tauri::command]
pub fn save_preferences(
    store: State<'_, Store>,
    theme: Theme,
    close_to_tray: bool,
    block_remote_images: bool,
    list_pane_width: u32,
) -> Reply<()> {
    store.update(|c| {
        c.prefs = Preferences {
            theme,
            close_to_tray,
            block_remote_images,
            list_pane_width: list_pane_width.clamp(260, 460),
        };
        Ok(())
    })
}

#[tauri::command]
pub async fn test_and_connect_cloud_mail(
    store: State<'_, Store>,
    http: State<'_, Http>,
    url: String,
    label: String,
    email: String,
    password: String,
) -> Reply<Vec<cloud_mail::Account>> {
    let epoch = store.read().cloud_epoch;
    let url = normalize_https_origin(&url)?.origin().ascii_serialization();
    let token = cloud_mail::login(&http, &url, email.trim(), &password).await?;
    let cloud = Cloud {
        info: CloudInfo {
            url,
            label,
            email: email.trim().into(),
        },
        token,
    };
    let accounts = cloud_mail::accounts(&http, &cloud).await?;
    store.update(|s| {
        if s.cloud_epoch != epoch {
            return Err(CHANGED.into());
        }
        s.cloud_mail = Some(cloud);
        s.cloud_epoch += 1;
        Ok(())
    })?;
    Ok(accounts)
}

#[tauri::command]
pub fn disconnect_cloud_mail(store: State<'_, Store>) -> Reply<()> {
    store.update(|s| {
        s.cloud_mail = None;
        s.cloud_epoch += 1;
        Ok(())
    })
}

#[tauri::command]
pub async fn test_and_connect_temp_mail(
    store: State<'_, Store>,
    http: State<'_, Http>,
    url: String,
    label: String,
    site_password: String,
) -> Reply<Capabilities> {
    let epoch = store.read().temp_epoch;
    let url = normalize_https_origin(&url)?.origin().ascii_serialization();
    let caps = temp_mail::probe(&http, &url, &site_password).await?;
    store.update(|s| {
        if s.temp_epoch != epoch {
            return Err(CHANGED.into());
        }
        let mailboxes = s
            .temp_mail
            .take()
            .filter(|t| t.url == url)
            .map(|t| t.mailboxes)
            .unwrap_or_default();
        s.temp_mail = Some(Temp {
            url,
            label,
            site_password,
            caps: caps.clone(),
            mailboxes,
        });
        s.temp_epoch += 1;
        Ok(())
    })?;
    Ok(caps)
}

#[tauri::command]
pub fn disconnect_temp_mail(store: State<'_, Store>) -> Reply<()> {
    store.update(|s| {
        s.temp_mail = None;
        s.temp_epoch += 1;
        Ok(())
    })
}

#[tauri::command]
pub fn clear_all_local_data(store: State<'_, Store>) -> Reply<()> {
    store.update(|s| {
        *s = AppConfig {
            cloud_epoch: s.cloud_epoch + 1,
            temp_epoch: s.temp_epoch + 1,
            ..Default::default()
        };
        Ok(())
    })
}

#[tauri::command]
pub async fn fetch_unified_inbox(
    store: State<'_, Store>,
    http: State<'_, Http>,
    cloud_account_id: Option<i64>,
    cloud_type: Option<u8>,
    cloud_cursor_id: Option<i64>,
    search_text: Option<String>,
) -> Reply<Inbox> {
    inbox::fetch(
        &store,
        &http,
        cloud_account_id,
        cloud_type.unwrap_or(0),
        cloud_cursor_id.unwrap_or(0),
        search_text.unwrap_or_default(),
    )
    .await
}

fn temp(c: &AppConfig) -> Reply<&Temp> {
    c.temp_mail
        .as_ref()
        .ok_or_else(|| "请先连接临时邮局".into())
}
fn cloud(c: &AppConfig) -> Reply<&Cloud> {
    c.cloud_mail
        .as_ref()
        .ok_or_else(|| "请先连接主力邮局".into())
}
fn vault(store: &Store, epoch: u64, b: Mailbox) -> Reply<BoxInfo> {
    store.update(|s| {
        if s.temp_epoch != epoch {
            return Err(CHANGED.into());
        }
        let boxes = &mut s.temp_mail.as_mut().ok_or(CHANGED)?.mailboxes;
        boxes.retain(|old| old.info.address != b.info.address);
        let info = b.info.clone();
        boxes.insert(0, b);
        Ok(info)
    })
}

#[tauri::command]
pub async fn create_temp_mailbox(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    name: Option<String>,
    domain: Option<String>,
    enable_random_subdomain: bool,
) -> Reply<BoxInfo> {
    let c = store.read();
    let b = temp_mail::create(
        &http,
        temp(&c)?,
        name.unwrap_or_default(),
        domain,
        enable_random_subdomain,
    )
    .await?;
    let info = vault(&store, c.temp_epoch, b)?;
    app.clipboard()
        .write_text(info.address.clone())
        .map_err(|_| "邮箱已创建并保存，但复制失败，请在抽屉复制地址")?;
    Ok(info)
}

#[tauri::command]
pub async fn import_temp_mailbox(
    store: State<'_, Store>,
    http: State<'_, Http>,
    jwt: String,
) -> Reply<BoxInfo> {
    let c = store.read();
    let b = temp_mail::import(&http, temp(&c)?, jwt.trim().into()).await?;
    vault(&store, c.temp_epoch, b)
}

#[tauri::command]
pub async fn delete_temp_mailbox(
    store: State<'_, Store>,
    http: State<'_, Http>,
    address: String,
) -> Reply<()> {
    let c = store.read();
    let t = temp(&c)?;
    let jwt = &t.mailbox(&address)?.jwt;
    temp_mail::destroy(&http, t, &address).await?;
    store.update(|s| {
        if s.temp_epoch != c.temp_epoch {
            return Err(CHANGED.into());
        }
        s.temp_mail
            .as_mut()
            .ok_or(CHANGED)?
            .mailboxes
            .retain(|b| b.info.address != address || &b.jwt != jwt);
        Ok(())
    })
}

#[tauri::command]
pub fn copy_temp_mailbox_jwt(
    app: AppHandle,
    store: State<'_, Store>,
    address: String,
) -> Reply<()> {
    let c = store.read();
    app.clipboard()
        .write_text(temp(&c)?.mailbox(&address)?.jwt.clone())
        .map_err(|_| "写入剪贴板失败".into())
}

async fn change(
    store: &Store,
    http: &Http,
    source: Source,
    id: i64,
    address: Option<String>,
    delete: bool,
) -> Reply<()> {
    if id <= 0 {
        return Err("无效邮件 ID".into());
    }
    let c = store.read();
    match source {
        Source::Cloud => cloud_mail::change(http, cloud(&c)?, id, delete).await,
        Source::Temp => {
            temp_mail::change(
                http,
                temp(&c)?,
                address.as_deref().ok_or("缺少临时地址")?,
                id,
                delete,
            )
            .await
        }
    }
}

#[tauri::command]
pub async fn mark_mail_read(
    store: State<'_, Store>,
    http: State<'_, Http>,
    source: Source,
    mail_id: i64,
    temp_address: Option<String>,
) -> Reply<()> {
    change(&store, &http, source, mail_id, temp_address, false).await
}
#[tauri::command]
pub async fn delete_mail(
    store: State<'_, Store>,
    http: State<'_, Http>,
    source: Source,
    mail_id: i64,
    temp_address: Option<String>,
) -> Reply<()> {
    change(&store, &http, source, mail_id, temp_address, true).await
}

#[tauri::command]
pub async fn download_cloud_attachment(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    key: String,
    filename: String,
) -> Reply<String> {
    let c = store.read();
    let response = cloud_mail::attachment(&http, cloud(&c)?, &key).await?;
    download::save(
        &app.path().download_dir().map_err(|e| e.to_string())?,
        &filename,
        response,
    )
    .await
}

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> Reply<()> {
    let url = url.trim();
    let u = Url::parse(url).map_err(|_| "无效链接")?;
    if url.contains('\\')
        || url.chars().any(char::is_control)
        || !u.username().is_empty()
        || u.password().is_some()
        || !((matches!(u.scheme(), "https" | "http") && u.has_host())
            || (u.scheme() == "mailto" && !u.path().is_empty()))
    {
        return Err("仅允许网页或邮件链接".into());
    }
    app.opener()
        .open_url(u.to_string(), None::<String>)
        .map_err(|_| "无法打开系统默认应用".into())
}
#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Reply<()> {
    app.clipboard()
        .write_text(text)
        .map_err(|_| "写入剪贴板失败".into())
}
#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Reply<()> {
    tray::main_window(&app)
        .and_then(|w| w.hide())
        .map_err(|e| e.to_string())
}
