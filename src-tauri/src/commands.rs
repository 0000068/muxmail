use crate::{
    adapters::{cloud_mail, temp_mail, Source, UnifiedMail},
    cache::{CachedInbox, MailCache},
    config::*,
    download,
    http::{normalize_https_origin, Http, RateSlot},
    inbox::{self, Inbox},
    notification::Notifier,
    sync::{SyncHandle, SyncStatus},
    tray,
    updater::{self, UpdateInfo},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use url::Url;

type Reply<T> = Result<T, String>;
const CHANGED: &str = "连接已变更，请重试";

#[tauri::command]
pub fn get_config_state(store: State<'_, Store>) -> PublicConfig {
    store.public()
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn save_preferences(
    app: AppHandle,
    store: State<'_, Store>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
    theme: Theme,
    close_to_tray: bool,
    block_remote_images: bool,
    list_pane_width: u32,
    dnd: bool,
    global_shortcut_enabled: bool,
    autostart: bool,
    temp_poll_seconds: u32,
    show_notification_details: bool,
    temp_session_only_cache: bool,
) -> Reply<()> {
    let prev = store.read().prefs;
    let poll = normalize_poll_seconds(temp_poll_seconds);

    if autostart != prev.autostart {
        let manager = app.autolaunch();
        let res = if autostart {
            manager.enable()
        } else {
            manager.disable()
        };
        res.map_err(|_| "无法更新系统开机自启动设置".to_string())?;
    }

    let update_res = store.update(|c| {
        let turning_on_session_only =
            temp_session_only_cache && !c.prefs.temp_session_only_cache;
        c.prefs = Preferences {
            theme,
            close_to_tray,
            block_remote_images,
            list_pane_width: list_pane_width.clamp(260, 460),
            dnd,
            global_shortcut_enabled,
            autostart,
            temp_poll_seconds: poll,
            show_notification_details,
            temp_session_only_cache,
        };
        if turning_on_session_only {
            cache.prune_source(Source::Temp)?;
        }
        Ok(())
    });
    if let Err(err) = update_res {
        if autostart != prev.autostart {
            let manager = app.autolaunch();
            let _ = if prev.autostart {
                manager.enable()
            } else {
                manager.disable()
            };
        }
        return Err(err);
    }

    if global_shortcut_enabled != prev.global_shortcut_enabled {
        crate::apply_global_shortcut(&app, global_shortcut_enabled, &sync, dnd);
    }
    tray::set_dnd_checked(&app, dnd);
    let _ = app.emit("app:dnd", dnd);
    sync.emit_status(&app, dnd);
    if poll != prev.temp_poll_seconds {
        sync.wake();
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn test_and_connect_cloud_mail(
    store: State<'_, Store>,
    http: State<'_, Http>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
    url: String,
    label: String,
    email: String,
    password: String,
) -> Reply<Vec<cloud_mail::Account>> {
    let epoch = store.read().cloud_epoch;
    let url = normalize_https_origin(&url)?.origin().ascii_serialization();
    http.clear_backoff(RateSlot::Cloud);
    let token = cloud_mail::login(&http, &url, email.trim(), &password).await?;
    let cloud = Cloud {
        info: CloudInfo {
            url,
            label,
            email: email.trim().into(),
        },
        token_field: SecretField::from_plain(token),
    };
    let accounts = cloud_mail::accounts(&http, &cloud).await?;
    store.update(|s| {
        if s.cloud_epoch != epoch {
            return Err(CHANGED.into());
        }
        let prev_owner = s.cloud_owner();
        s.cloud_mail = Some(cloud);
        s.cloud_epoch += 1;
        if prev_owner != s.cloud_owner() {
            cache.prune_source(Source::Cloud)?;
        }
        Ok(())
    })?;
    sync.wake();
    Ok(accounts)
}

#[tauri::command]
pub fn disconnect_cloud_mail(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
) -> Reply<()> {
    store.update(|s| {
        cache.prune_source(Source::Cloud)?;
        s.cloud_mail = None;
        s.cloud_epoch += 1;
        Ok(())
    })?;
    http.clear_backoff(RateSlot::Cloud);
    notifier.clear_source(&app, Source::Cloud);
    sync.wake();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn test_and_connect_temp_mail(
    store: State<'_, Store>,
    http: State<'_, Http>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
    url: String,
    label: String,
    site_password: String,
) -> Reply<Capabilities> {
    let epoch = store.read().temp_epoch;
    let url = normalize_https_origin(&url)?.origin().ascii_serialization();
    http.clear_backoff(RateSlot::Temp);
    let caps = temp_mail::probe(&http, &url, &site_password).await?;
    store.update(|s| {
        if s.temp_epoch != epoch {
            return Err(CHANGED.into());
        }
        let prev_owner = s.temp_owner();
        let mut mailboxes = s
            .temp_mail
            .take()
            .filter(|t| t.url == url)
            .map(|t| t.mailboxes)
            .unwrap_or_default();
        // When updating a rotated site password on the same origin, clear stale invalid flags
        // so retained mailboxes with readable JWTs are re-verified cleanly.
        for b in &mut mailboxes {
            if !b.jwt_field.has_decrypt_error() {
                b.info.invalid = false;
            }
        }
        s.temp_mail = Some(Temp {
            url,
            label,
            site_password_field: SecretField::from_plain(site_password),
            caps: caps.clone(),
            mailboxes,
        });
        s.temp_epoch += 1;
        if prev_owner != s.temp_owner() {
            cache.prune_source(Source::Temp)?;
        }
        Ok(())
    })?;
    sync.clear_temp_ready();
    sync.wake();
    Ok(caps)
}

#[tauri::command]
pub fn disconnect_temp_mail(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
) -> Reply<()> {
    store.update(|s| {
        cache.prune_source(Source::Temp)?;
        s.temp_mail = None;
        s.temp_epoch += 1;
        Ok(())
    })?;
    http.clear_backoff(RateSlot::Temp);
    notifier.clear_source(&app, Source::Temp);
    sync.clear_temp_ready();
    sync.wake();
    Ok(())
}

#[tauri::command]
pub fn clear_all_local_data(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
) -> Reply<()> {
    store.reset_all(|s| {
        cache.clear()?;
        *s = AppConfig {
            cloud_epoch: s.cloud_epoch + 1,
            temp_epoch: s.temp_epoch + 1,
            ..Default::default()
        };
        Ok(())
    })?;
    let _ = app.autolaunch().disable();
    http.clear_backoff(RateSlot::Cloud);
    http.clear_backoff(RateSlot::Temp);
    tray::set_dnd_checked(&app, false);
    crate::apply_global_shortcut(&app, true, &sync, false);
    let _ = app.emit("app:dnd", false);
    notifier.clear(&app);
    sync.clear_temp_ready();
    sync.wake();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn fetch_unified_inbox(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
    cloud_account_id: Option<i64>,
    cloud_type: Option<u8>,
    cloud_cursor_id: Option<i64>,
    search_text: Option<String>,
    scope: Option<String>,
    temp_address: Option<String>,
) -> Reply<Inbox> {
    let search = search_text.unwrap_or_default();
    let scope_ref = scope.as_deref();
    let is_primary_inbox = cloud_cursor_id.unwrap_or(0) == 0
        && cloud_type.unwrap_or(0) == 0
        && search.trim().is_empty()
        && cloud_account_id.is_none()
        && temp_address.is_none();

    let fetched = inbox::fetch(
        &store,
        &http,
        cloud_account_id,
        cloud_type.unwrap_or(0),
        cloud_cursor_id.unwrap_or(0),
        search,
        scope_ref,
        temp_address.as_deref(),
    )
    .await?;

    let mut out = fetched.inbox;
    let cloud_err = out
        .errors
        .iter()
        .find(|e| e.source == Source::Cloud)
        .map(|e| e.message.clone());
    let temp_err = out
        .errors
        .iter()
        .find(|e| e.source == Source::Temp)
        .map(|e| e.message.clone());

    // Atomically verify connection epochs under Store's lock before committing cache,
    // notifier state, or sync readiness, preventing an in-flight response from contaminating
    // a newly switched/disconnected account's cache, tray unread badge, or readiness map.
    let (dnd, still_current, cache_warning, tooltip_unread) = store.with_lock(|cur| {
        let cloud_same = cur.cloud_epoch == fetched.cloud_epoch;
        let temp_same = cur.temp_epoch == fetched.temp_epoch;
        if !cloud_same || !temp_same {
            return (cur.prefs.dnd, false, None, None);
        }
        inbox::filter_live_temp_mails(&mut out.mails, cur, &fetched.polled_temp_jwts);
        let mut warn = None;
        if is_primary_inbox {
            let keep_existing_cloud = !fetched.cloud_fetched || cloud_err.is_some();
            let keep_existing_temp = !fetched.temp_fetched || temp_err.is_some();
            if let Err(err) = cache.replace_primary(
                &out.mails,
                &out.cloud_accounts,
                keep_existing_cloud,
                keep_existing_temp,
                fetched.cloud_owner.as_deref(),
                fetched.temp_owner.as_deref(),
                !cur.prefs.temp_session_only_cache,
            ) {
                warn = Some(err);
            }
        }

        let mut unread_update: Option<usize> = None;
        if fetched.cloud_fetched {
            if let Some(n) = notifier.seed_source_state(
                Source::Cloud,
                &out.mails,
                is_primary_inbox && cloud_err.is_none(),
            ) {
                unread_update = Some(n);
            }
            if is_primary_inbox && cloud_err.is_none() {
                let primary_acc = out
                    .cloud_accounts
                    .first()
                    .map(|a| a.account_id)
                    .unwrap_or(0);
                let max_id = out
                    .mails
                    .iter()
                    .filter(|m| m.source == Source::Cloud)
                    .map(|m| m.id)
                    .max()
                    .unwrap_or(0);
                sync.record_cloud_seed(fetched.cloud_epoch, primary_acc, max_id);
            }
        } else if cur.cloud_mail.is_none() {
            unread_update = Some(notifier.clear_source_state(Source::Cloud));
        }

        if fetched.temp_fetched {
            if let Some(n) = notifier.seed_source_state(
                Source::Temp,
                &out.mails,
                is_primary_inbox && temp_err.is_none(),
            ) {
                unread_update = Some(n);
            }
            let has_site_temp_err = out
                .errors
                .iter()
                .any(|e| e.source == Source::Temp && e.address.is_none());
            if !has_site_temp_err {
                let ok_temp_addrs: Vec<String> = fetched
                    .polled_temp_jwts
                    .keys()
                    .filter(|addr| {
                        temp_address
                            .as_deref()
                            .is_none_or(|only| only == addr.as_str())
                            && out
                                .temp_mailboxes
                                .iter()
                                .any(|b| &b.address == *addr && !b.invalid)
                            && !out.errors.iter().any(|e| {
                                e.source == Source::Temp
                                    && e.address.as_deref() == Some(addr.as_str())
                            })
                    })
                    .cloned()
                    .collect();
                if !ok_temp_addrs.is_empty() {
                    sync.mark_temp_addresses_ready(fetched.temp_epoch, ok_temp_addrs);
                }
            }
        } else if cur.temp_mail.is_none() {
            unread_update = Some(notifier.clear_source_state(Source::Temp));
        }

        (cur.prefs.dnd, true, warn, unread_update)
    });

    if !still_current {
        return Err(CHANGED.into());
    }

    if let Some(unread) = tooltip_unread {
        tray::update_tooltip(&app, unread);
    }

    if let Some(ref err) = cache_warning {
        let _ = app.emit("cache:warning", err.clone());
    }
    out.cache_warning = cache_warning;

    sync.record_foreground_result(
        &app,
        dnd,
        if fetched.cloud_fetched {
            Some(match cloud_err.clone() {
                Some(e) => Err(e),
                None => Ok(()),
            })
        } else {
            None
        },
        if fetched.temp_fetched {
            Some(match temp_err.clone() {
                Some(e) => Err(e),
                None => Ok(()),
            })
        } else {
            None
        },
    );

    Ok(out)
}

#[tauri::command]
pub fn get_cached_inbox(
    store: State<'_, Store>,
    cache: State<'_, MailCache>,
    include_mails: bool,
) -> CachedInbox {
    let cfg = store.read();
    cache.snapshot_for(
        cfg.cloud_owner().as_deref(),
        cfg.temp_owner().as_deref(),
        !cfg.prefs.temp_session_only_cache,
        include_mails,
    )
}

#[tauri::command]
pub fn clear_mail_cache(cache: State<'_, MailCache>) -> Reply<()> {
    cache.clear()
}

#[tauri::command]
pub async fn check_for_update() -> Reply<UpdateInfo> {
    updater::check().await
}

#[tauri::command]
pub async fn download_and_install_update(app: AppHandle) -> Reply<()> {
    updater::download_and_install(&app).await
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
    sync: State<'_, SyncHandle>,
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
    // Newly created mailboxes start empty; mark ready immediately so their very first
    // incoming OTP email is dispatched right away rather than swallowed as a seed baseline.
    sync.mark_temp_address_ready(c.temp_epoch, &info.address);
    sync.wake();
    app.clipboard()
        .write_text(info.address.clone())
        .map_err(|_| "邮箱已创建并保存，但复制失败，请在左侧导航复制地址")?;
    Ok(info)
}

#[tauri::command]
pub async fn import_temp_mailbox(
    store: State<'_, Store>,
    http: State<'_, Http>,
    sync: State<'_, SyncHandle>,
    jwt: String,
) -> Reply<BoxInfo> {
    let c = store.read();
    let b = temp_mail::import(&http, temp(&c)?, jwt.trim().into()).await?;
    let info = vault(&store, c.temp_epoch, b)?;
    // Imported mailboxes may already contain historical mails; keep unseeded until first baseline sync.
    sync.forget_temp_address(&info.address);
    sync.wake();
    Ok(info)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn delete_temp_mailbox(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    sync: State<'_, SyncHandle>,
    cache: State<'_, MailCache>,
    address: String,
    local_only: bool,
    expected_owner: Option<String>,
    expected_epoch: Option<u64>,
) -> Reply<()> {
    let c = store.read();
    c.verify_source(Source::Temp, expected_owner.as_deref(), expected_epoch)?;
    let t = temp(&c)?;
    let jwt = t.mailbox(&address)?.jwt().to_owned();
    if !local_only {
        temp_mail::destroy(&http, t, &address).await?;
    }
    store.update(|s| {
        s.verify_source(Source::Temp, expected_owner.as_deref(), expected_epoch)?;
        if s.temp_epoch != c.temp_epoch {
            return Err(CHANGED.into());
        }
        s.temp_mail
            .as_mut()
            .ok_or(CHANGED)?
            .mailboxes
            .retain(|b| b.info.address != address || b.jwt() != jwt);
        cache.prune_temp_address(&address)?;
        Ok(())
    })?;
    notifier.forget_temp_address(&app, &address);
    sync.forget_temp_address(&address);
    sync.wake();
    Ok(())
}

#[tauri::command]
pub fn copy_temp_mailbox_jwt(
    app: AppHandle,
    store: State<'_, Store>,
    address: String,
) -> Reply<()> {
    let c = store.read();
    let mb = temp(&c)?.mailbox(&address)?;
    if let Some(err) = mb.jwt_field.decrypt_error() {
        return Err(err.to_owned());
    }
    app.clipboard()
        .write_secret(mb.jwt().to_owned())
        .map_err(|_| "写入安全剪贴板失败".into())
}

async fn change_with_config(
    c: &AppConfig,
    http: &Http,
    source: Source,
    id: i64,
    address: Option<&str>,
    delete: bool,
) -> Reply<()> {
    if id <= 0 {
        return Err("无效邮件 ID".into());
    }
    match source {
        Source::Cloud => cloud_mail::change(http, cloud(c)?, id, delete).await,
        Source::Temp => {
            temp_mail::change(http, temp(c)?, address.ok_or("缺少临时地址")?, id, delete).await
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn mark_mail_read(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    cache: State<'_, MailCache>,
    source: Source,
    mail_id: i64,
    temp_address: Option<String>,
    expected_owner: Option<String>,
    expected_epoch: Option<u64>,
) -> Reply<()> {
    let c = store.read();
    c.verify_source(source, expected_owner.as_deref(), expected_epoch)?;
    change_with_config(&c, &http, source, mail_id, temp_address.as_deref(), false).await?;
    let expected_post_epoch = match source {
        Source::Cloud => c.cloud_epoch,
        Source::Temp => c.temp_epoch,
    };
    let cache_res = store.with_lock(|cur| {
        let still_same = match source {
            Source::Cloud => cur.cloud_epoch == expected_post_epoch,
            Source::Temp => cur.temp_epoch == expected_post_epoch,
        };
        if !still_same {
            return None;
        }
        Some(cache.mark_read(source, mail_id, temp_address.as_deref()))
    });
    match cache_res {
        Some(Ok(())) => notifier.mark_seen_read(&app, source, mail_id, temp_address.as_deref()),
        Some(Err(err)) => {
            notifier.mark_seen_read(&app, source, mail_id, temp_address.as_deref());
            let _ = app.emit("cache:warning", err);
        }
        None => {}
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn delete_mail(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    cache: State<'_, MailCache>,
    source: Source,
    mail_id: i64,
    temp_address: Option<String>,
    expected_owner: Option<String>,
    expected_epoch: Option<u64>,
) -> Reply<()> {
    let c = store.read();
    c.verify_source(source, expected_owner.as_deref(), expected_epoch)?;
    change_with_config(&c, &http, source, mail_id, temp_address.as_deref(), true).await?;
    let expected_post_epoch = match source {
        Source::Cloud => c.cloud_epoch,
        Source::Temp => c.temp_epoch,
    };
    let cache_res = store.with_lock(|cur| {
        let still_same = match source {
            Source::Cloud => cur.cloud_epoch == expected_post_epoch,
            Source::Temp => cur.temp_epoch == expected_post_epoch,
        };
        if !still_same {
            return None;
        }
        Some(cache.remove_mail(source, mail_id, temp_address.as_deref()))
    });
    match cache_res {
        Some(Ok(())) => notifier.mark_seen_read(&app, source, mail_id, temp_address.as_deref()),
        Some(Err(err)) => {
            notifier.mark_seen_read(&app, source, mail_id, temp_address.as_deref());
            let _ = app.emit("cache:warning", err);
        }
        None => {}
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn send_cloud_email(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    notifier: State<'_, Notifier>,
    account_id: i64,
    name: String,
    send_type: String,
    reply_email_id: Option<i64>,
    to: Vec<String>,
    cc: Vec<String>,
    bcc: Vec<String>,
    subject: String,
    text: String,
    attachments: Vec<cloud_mail::SendAttachment>,
    expected_owner: Option<String>,
    expected_epoch: Option<u64>,
) -> Reply<UnifiedMail> {
    let c = store.read();
    c.verify_source(Source::Cloud, expected_owner.as_deref(), expected_epoch)?;
    let sent = cloud_mail::send(
        &http,
        cloud(&c)?,
        cloud_mail::SendInput {
            account_id,
            name,
            send_type,
            reply_email_id,
            to,
            cc,
            bcc,
            subject,
            text,
            attachments,
        },
    )
    .await?;
    if sent.id > 0 && store.read().cloud_epoch == c.cloud_epoch {
        notifier.seed(&app, std::slice::from_ref(&sent), false);
    }
    Ok(sent)
}

#[tauri::command]
pub fn get_sync_status(
    store: State<'_, Store>,
    http: State<'_, Http>,
    sync: State<'_, SyncHandle>,
) -> SyncStatus {
    sync.snapshot(store.read().prefs.dnd, &http)
}

#[tauri::command]
pub fn toggle_dnd(
    app: AppHandle,
    store: State<'_, Store>,
    sync: State<'_, SyncHandle>,
    enabled: bool,
) -> Reply<bool> {
    store.update(|c| {
        c.prefs.dnd = enabled;
        Ok(())
    })?;
    tray::set_dnd_checked(&app, enabled);
    let _ = app.emit("app:dnd", enabled);
    sync.emit_status(&app, enabled);
    Ok(enabled)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn download_cloud_attachment(
    app: AppHandle,
    store: State<'_, Store>,
    http: State<'_, Http>,
    key: String,
    filename: String,
    expected_owner: Option<String>,
    expected_epoch: Option<u64>,
) -> Reply<String> {
    let c = store.read();
    c.verify_source(Source::Cloud, expected_owner.as_deref(), expected_epoch)?;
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
pub fn copy_text(app: AppHandle, text: String, secret: bool) -> Reply<()> {
    let res = if secret {
        app.clipboard().write_secret(text)
    } else {
        app.clipboard().write_text(text)
    };
    res.map_err(|_| "写入剪贴板失败".into())
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Reply<()> {
    tray::main_window(&app)
        .and_then(|w| w.hide())
        .map_err(|e| e.to_string())
}
