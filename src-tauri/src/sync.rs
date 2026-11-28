use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::{
    sync::watch,
    time::{Instant, MissedTickBehavior},
};
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest,
    http::HeaderValue,
    Message,
};

use crate::{
    adapters::{cloud_mail, Source, UnifiedMail},
    cache::MailCache,
    config::{normalize_poll_seconds, Cloud, Store},
    http::{self, Http},
    inbox,
    notification::Notifier,
};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub cloud_mode: String,
    pub cloud_detail: String,
    pub temp_mode: String,
    pub shortcut_registered: bool,
    pub dnd: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMailsEvent {
    pub source: Source,
    pub mails: Vec<UnifiedMail>,
}

pub struct SyncHandle {
    tx: watch::Sender<u64>,
    status: Mutex<SyncStatus>,
    shortcut_registered: AtomicBool,
}

impl SyncHandle {
    pub fn new(dnd: bool) -> Self {
        let (tx, _rx) = watch::channel(0u64);
        Self {
            tx,
            status: Mutex::new(SyncStatus {
                cloud_mode: "idle".into(),
                cloud_detail: String::new(),
                temp_mode: "idle".into(),
                shortcut_registered: false,
                dnd,
            }),
            shortcut_registered: AtomicBool::new(false),
        }
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.tx.subscribe()
    }

    pub fn wake(&self) {
        self.tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn snapshot(&self, dnd: bool) -> SyncStatus {
        let mut s = self
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        s.shortcut_registered = self.shortcut_registered.load(Ordering::Relaxed);
        s.dnd = dnd;
        s
    }

    pub fn set_shortcut_registered(&self, app: &AppHandle, ok: bool, dnd: bool) {
        self.shortcut_registered.store(ok, Ordering::Relaxed);
        self.emit_status(app, dnd);
    }

    pub fn emit_status(&self, app: &AppHandle, dnd: bool) {
        let snap = self.snapshot(dnd);
        let _ = app.emit("sync:status", snap);
    }

    fn set_cloud_status(&self, app: &AppHandle, mode: &str, detail: impl Into<String>, dnd: bool) {
        let detail = detail.into();
        let changed = {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if s.cloud_mode != mode || s.cloud_detail != detail || s.dnd != dnd {
                s.cloud_mode = mode.into();
                s.cloud_detail = detail;
                s.dnd = dnd;
                true
            } else {
                false
            }
        };
        if changed {
            self.emit_status(app, dnd);
        }
    }

    fn set_temp_status(&self, app: &AppHandle, mode: &str, dnd: bool) {
        let changed = {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if s.temp_mode != mode || s.dnd != dnd {
                s.temp_mode = mode.into();
                s.dnd = dnd;
                true
            } else {
                false
            }
        };
        if changed {
            self.emit_status(app, dnd);
        }
    }
}

pub fn start(app: AppHandle) {
    let cloud_app = app.clone();
    tauri::async_runtime::spawn(async move {
        cloud_loop(cloud_app).await;
    });
    tauri::async_runtime::spawn(async move {
        temp_loop(app).await;
    });
}

enum PollOutcome {
    Ok,
    AuthExpired,
    Stale,
}

enum WsOutcome {
    Disconnected,
    AuthExpired,
    Stale,
}

async fn poll_cloud_latest(
    app: &AppHandle,
    http: &Http,
    store: &Store,
    notifier: &Notifier,
    cloud: &Cloud,
    epoch: u64,
    last_seen_id: &mut i64,
    primary_account_id: i64,
) -> PollOutcome {
    match cloud_mail::latest(http, cloud, *last_seen_id, primary_account_id).await {
        Ok(mut mails) => {
            let cfg = store.read();
            if cfg.cloud_epoch != epoch {
                return PollOutcome::Stale;
            }
            if mails.is_empty() {
                return PollOutcome::Ok;
            }
            for m in &mails {
                if m.id > *last_seen_id {
                    *last_seen_id = m.id;
                }
            }
            mails.sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
            let fresh = notifier.dispatch(app, cfg.prefs.dnd, &mails);
            if !fresh.is_empty() {
                app.state::<MailCache>().merge_incoming(&fresh);
                let _ = app.emit(
                    "sync:new-mails",
                    NewMailsEvent {
                        source: Source::Cloud,
                        mails: fresh,
                    },
                );
            }
            PollOutcome::Ok
        }
        Err(err) if err.starts_with("401") => PollOutcome::AuthExpired,
        Err(_) => PollOutcome::Ok,
    }
}

async fn run_ws_session(
    app: &AppHandle,
    http: &Http,
    store: &Store,
    notifier: &Notifier,
    sync: &SyncHandle,
    rx: &mut watch::Receiver<u64>,
    cloud: &Cloud,
    epoch: u64,
    last_seen_id: &mut i64,
    primary_account_id: i64,
) -> WsOutcome {
    let Ok((ws_url, origin)) = http::build_allowed_wss_url(&cloud.info.url, "/realtime") else {
        return WsOutcome::Disconnected;
    };
    let Ok(mut req) = ws_url.as_str().into_client_request() else {
        return WsOutcome::Disconnected;
    };
    let (Ok(origin_hdr), Ok(auth_hdr)) = (
        HeaderValue::from_str(&origin),
        HeaderValue::from_str(&cloud.token),
    ) else {
        return WsOutcome::Disconnected;
    };
    req.headers_mut().insert("Origin", origin_hdr);
    req.headers_mut().insert("Authorization", auth_hdr);

    let connected = tokio::time::timeout(
        Duration::from_secs(15),
        tokio_tungstenite::connect_async(req),
    )
    .await;

    let Ok(Ok((ws_stream, _))) = connected else {
        return WsOutcome::Disconnected;
    };

    if store.read().cloud_epoch != epoch {
        return WsOutcome::Stale;
    }

    sync.set_cloud_status(app, "ws", "实时推送已连接 (WSS)", store.read().prefs.dnd);

    // Catch up any emails that arrived while reconnecting.
    match poll_cloud_latest(
        app,
        http,
        store,
        notifier,
        cloud,
        epoch,
        last_seen_id,
        primary_account_id,
    )
    .await
    {
        PollOutcome::AuthExpired => return WsOutcome::AuthExpired,
        PollOutcome::Stale => return WsOutcome::Stale,
        PollOutcome::Ok => {}
    }

    let (mut write, mut read) = ws_stream.split();
    let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
    ping_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ping_interval.tick().await;

    loop {
        tokio::select! {
            _ = ping_interval.tick() => {
                if write.send(Message::text("ping")).await.is_err() {
                    return WsOutcome::Disconnected;
                }
            }
            changed = rx.changed() => {
                if changed.is_err() || store.read().cloud_epoch != epoch {
                    let _ = write.close().await;
                    return WsOutcome::Stale;
                }
            }
            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        let raw = text.as_str().trim();
                        if raw == "pong" || raw.is_empty() {
                            continue;
                        }
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
                            match val["type"].as_str().unwrap_or("") {
                                "new_message" => {
                                    match poll_cloud_latest(
                                        app,
                                        http,
                                        store,
                                        notifier,
                                        cloud,
                                        epoch,
                                        last_seen_id,
                                        primary_account_id,
                                    ).await {
                                        PollOutcome::AuthExpired => {
                                            let _ = write.close().await;
                                            return WsOutcome::AuthExpired;
                                        }
                                        PollOutcome::Stale => {
                                            let _ = write.close().await;
                                            return WsOutcome::Stale;
                                        }
                                        PollOutcome::Ok => {}
                                    }
                                }
                                "error" if val["code"].as_i64() == Some(401) => {
                                    let _ = write.close().await;
                                    return WsOutcome::AuthExpired;
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if write.send(Message::Pong(payload)).await.is_err() {
                            return WsOutcome::Disconnected;
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        if frame.is_some_and(|f| u16::from(f.code) == 4401) {
                            return WsOutcome::AuthExpired;
                        }
                        return WsOutcome::Disconnected;
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => {
                        return WsOutcome::Disconnected;
                    }
                }
            }
        }
    }
}

async fn wait_for_epoch_change(store: &Store, rx: &mut watch::Receiver<u64>, epoch: u64) -> bool {
    loop {
        if store.read().cloud_epoch != epoch {
            return true;
        }
        if rx.changed().await.is_err() {
            return false;
        }
    }
}

async fn cloud_loop(app: AppHandle) {
    let store = app.state::<Store>();
    let http = app.state::<Http>();
    let notifier = app.state::<Notifier>();
    let sync = app.state::<SyncHandle>();
    let mut rx = sync.subscribe();

    loop {
        let _ = rx.borrow_and_update();
        let cfg = store.read();
        let dnd = cfg.prefs.dnd;
        let Some(cloud) = cfg.cloud_mail else {
            sync.set_cloud_status(&app, "idle", "未连接主力邮局", dnd);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        };
        let epoch = cfg.cloud_epoch;
        sync.set_cloud_status(&app, "connecting", "正在连接主力邮局…", dnd);

        // Seed baseline emailId & primary accountId without firing OS notifications.
        let (primary_account_id, mut last_seen_id) =
            match cloud_mail::page(&http, &cloud, None, 0, 0, "").await {
                Ok(page) => {
                    if store.read().cloud_epoch != epoch {
                        continue;
                    }
                    notifier.seed(&app, &page.mails, false);
                    let account_id = page.accounts.first().map(|a| a.account_id).unwrap_or(0);
                    let max_id = page.mails.iter().map(|m| m.id).max().unwrap_or(0);
                    (account_id, max_id)
                }
                Err(err) if err.starts_with("401") => {
                    sync.set_cloud_status(
                        &app,
                        "auth_expired",
                        "主力邮局凭证已过期，请重新连接",
                        store.read().prefs.dnd,
                    );
                    if !wait_for_epoch_change(&store, &mut rx, epoch).await {
                        break;
                    }
                    continue;
                }
                Err(_) => {
                    sync.set_cloud_status(
                        &app,
                        "poll",
                        "网络波动，稍后重试连接",
                        store.read().prefs.dnd,
                    );
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(15)) => {}
                        res = rx.changed() => {
                            if res.is_err() {
                                break;
                            }
                        }
                    }
                    continue;
                }
            };

        let mut ws_backoff_secs = 15u64;

        while store.read().cloud_epoch == epoch {
            let started = Instant::now();
            match run_ws_session(
                &app,
                &http,
                &store,
                &notifier,
                &sync,
                &mut rx,
                &cloud,
                epoch,
                &mut last_seen_id,
                primary_account_id,
            )
            .await
            {
                WsOutcome::Stale => break,
                WsOutcome::AuthExpired => {
                    sync.set_cloud_status(
                        &app,
                        "auth_expired",
                        "主力邮局凭证已过期，请重新连接",
                        store.read().prefs.dnd,
                    );
                    if !wait_for_epoch_change(&store, &mut rx, epoch).await {
                        return;
                    }
                    break;
                }
                WsOutcome::Disconnected => {
                    if store.read().cloud_epoch != epoch {
                        break;
                    }
                    if started.elapsed() >= Duration::from_secs(60) {
                        ws_backoff_secs = 15;
                    }
                    // Proxy-resilient fallback: keep polling via reqwest while backing off WSS.
                    sync.set_cloud_status(
                        &app,
                        "poll",
                        "WS 不可用，已切换 20s 增量轮询",
                        store.read().prefs.dnd,
                    );
                    let retry_ws_at = Instant::now() + Duration::from_secs(ws_backoff_secs);
                    let mut auth_expired = false;
                    while Instant::now() < retry_ws_at {
                        if store.read().cloud_epoch != epoch {
                            break;
                        }
                        let remaining = retry_ws_at.saturating_duration_since(Instant::now());
                        let step = remaining.min(Duration::from_secs(20));
                        tokio::select! {
                            _ = tokio::time::sleep(step) => {}
                            res = rx.changed() => {
                                if res.is_err() {
                                    return;
                                }
                                if store.read().cloud_epoch != epoch {
                                    break;
                                }
                                continue;
                            }
                        }
                        match poll_cloud_latest(
                            &app,
                            &http,
                            &store,
                            &notifier,
                            &cloud,
                            epoch,
                            &mut last_seen_id,
                            primary_account_id,
                        )
                        .await
                        {
                            PollOutcome::AuthExpired => {
                                auth_expired = true;
                                break;
                            }
                            PollOutcome::Stale => break,
                            PollOutcome::Ok => {}
                        }
                    }
                    if auth_expired {
                        sync.set_cloud_status(
                            &app,
                            "auth_expired",
                            "主力邮局凭证已过期，请重新连接",
                            store.read().prefs.dnd,
                        );
                        if !wait_for_epoch_change(&store, &mut rx, epoch).await {
                            return;
                        }
                        break;
                    }
                    ws_backoff_secs = (ws_backoff_secs * 2).min(120);
                }
            }
        }
    }
}

async fn temp_loop(app: AppHandle) {
    let store = app.state::<Store>();
    let http = app.state::<Http>();
    let notifier = app.state::<Notifier>();
    let sync = app.state::<SyncHandle>();
    let mut rx = sync.subscribe();
    let mut seeded_epoch: Option<u64> = None;

    loop {
        let _ = rx.borrow_and_update();
        let cfg = store.read();
        let dnd = cfg.prefs.dnd;
        let poll_secs = normalize_poll_seconds(cfg.prefs.temp_poll_seconds);

        let Some(temp) = cfg.temp_mail else {
            seeded_epoch = None;
            sync.set_temp_status(&app, "idle", dnd);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        };
        if poll_secs == 0 {
            sync.set_temp_status(&app, "disabled", dnd);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        if !temp.mailboxes.iter().any(|b| !b.info.invalid) {
            sync.set_temp_status(&app, "idle", dnd);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }

        sync.set_temp_status(&app, "polling", dnd);

        // Initial seed for this connection epoch so pre-existing mails never spam OS Toasts.
        if seeded_epoch != Some(cfg.temp_epoch) {
            let (mails, invalid, _) = inbox::temp_pages(&http, &temp).await;
            mark_temp_invalid(&store, cfg.temp_epoch, &invalid);
            if store.read().temp_epoch == cfg.temp_epoch {
                notifier.seed(&app, &mails, false);
                seeded_epoch = Some(cfg.temp_epoch);
            }
            continue;
        }

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(poll_secs as u64)) => {}
            res = rx.changed() => {
                if res.is_err() {
                    break;
                }
                continue;
            }
        }

        let current = store.read();
        if current.temp_epoch != cfg.temp_epoch
            || normalize_poll_seconds(current.prefs.temp_poll_seconds) == 0
        {
            continue;
        }
        let Some(current_temp) = current.temp_mail else {
            continue;
        };
        if !current_temp.mailboxes.iter().any(|b| !b.info.invalid) {
            continue;
        }

        let (mut mails, invalid, _) = inbox::temp_pages(&http, &current_temp).await;
        mark_temp_invalid(&store, current.temp_epoch, &invalid);

        let latest_cfg = store.read();
        if latest_cfg.temp_epoch != current.temp_epoch {
            continue;
        }
        if mails.is_empty() {
            continue;
        }
        mails.sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
        let fresh = notifier.dispatch(&app, latest_cfg.prefs.dnd, &mails);
        if !fresh.is_empty() {
            app.state::<MailCache>().merge_incoming(&fresh);
            let _ = app.emit(
                "sync:new-mails",
                NewMailsEvent {
                    source: Source::Temp,
                    mails: fresh,
                },
            );
        }
    }
}

fn mark_temp_invalid(store: &Store, epoch: u64, invalid: &[(String, String)]) {
    if invalid.is_empty() {
        return;
    }
    let _ = store.update(|current| {
        if current.temp_epoch == epoch {
            if let Some(t) = &mut current.temp_mail {
                for b in &mut t.mailboxes {
                    if invalid
                        .iter()
                        .any(|(a, j)| a == &b.info.address && j == &b.jwt)
                    {
                        b.info.invalid = true;
                    }
                }
            }
        }
        Ok(())
    });
}
