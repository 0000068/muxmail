use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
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
    http::{self, Http, RateSlot},
    inbox,
    notification::Notifier,
};

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn parse_rate_limit_secs(err: &str) -> Option<u64> {
    let rest = err.strip_prefix("429:")?;
    let digits = rest.split(['：', ':', ' ']).next()?;
    digits.parse::<u64>().ok().map(|s| s.clamp(5, 300))
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub cloud_mode: String,
    pub cloud_detail: String,
    pub cloud_last_ok_ms: u64,
    pub cloud_ws_alive_ms: u64,
    pub cloud_last_error: String,
    pub cloud_next_retry_ms: u64,
    pub temp_mode: String,
    pub temp_last_ok_ms: u64,
    pub temp_last_error: String,
    pub temp_next_retry_ms: u64,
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
    ready_temp_addrs: Mutex<HashSet<(u64, String)>>,
    cloud_seed: Mutex<Option<(u64, i64, i64)>>,
}

impl SyncHandle {
    pub fn new(dnd: bool) -> Self {
        let (tx, _rx) = watch::channel(0u64);
        Self {
            tx,
            status: Mutex::new(SyncStatus {
                cloud_mode: "idle".into(),
                cloud_detail: String::new(),
                cloud_last_ok_ms: 0,
                cloud_ws_alive_ms: 0,
                cloud_last_error: String::new(),
                cloud_next_retry_ms: 0,
                temp_mode: "idle".into(),
                temp_last_ok_ms: 0,
                temp_last_error: String::new(),
                temp_next_retry_ms: 0,
                shortcut_registered: false,
                dnd,
            }),
            shortcut_registered: AtomicBool::new(false),
            ready_temp_addrs: Mutex::new(HashSet::new()),
            cloud_seed: Mutex::new(None),
        }
    }

    pub fn mark_temp_address_ready(&self, epoch: u64, address: &str) {
        let mut set = self
            .ready_temp_addrs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        set.retain(|(ep, _)| *ep == epoch);
        set.insert((epoch, address.to_owned()));
    }

    pub fn mark_temp_addresses_ready(
        &self,
        epoch: u64,
        addresses: impl IntoIterator<Item = String>,
    ) {
        let mut set = self
            .ready_temp_addrs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        set.retain(|(ep, _)| *ep == epoch);
        for addr in addresses {
            set.insert((epoch, addr));
        }
    }

    pub fn forget_temp_address(&self, address: &str) {
        self.ready_temp_addrs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(_, a)| a != address);
    }

    pub fn clear_temp_ready(&self) {
        self.ready_temp_addrs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn is_temp_address_ready(&self, epoch: u64, address: &str) -> bool {
        self.ready_temp_addrs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&(epoch, address.to_owned()))
    }

    pub fn record_cloud_seed(&self, epoch: u64, primary_account_id: i64, max_seen_id: i64) {
        let mut slot = self.cloud_seed.lock().unwrap_or_else(|e| e.into_inner());
        *slot = match *slot {
            Some((ep, acc, id)) if ep == epoch => Some((
                ep,
                if primary_account_id > 0 {
                    primary_account_id
                } else {
                    acc
                },
                id.max(max_seen_id),
            )),
            _ => Some((epoch, primary_account_id, max_seen_id)),
        };
    }

    fn take_cloud_seed(&self, epoch: u64) -> Option<(i64, i64)> {
        let mut slot = self.cloud_seed.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ep, acc, id)) = *slot {
            if ep == epoch {
                *slot = None;
                return Some((acc, id));
            }
        }
        None
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.tx.subscribe()
    }

    pub fn wake(&self) {
        self.tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn snapshot(&self, dnd: bool, http: &Http) -> SyncStatus {
        let mut s = self
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        s.shortcut_registered = self.shortcut_registered.load(Ordering::Relaxed);
        s.dnd = dnd;
        s.cloud_next_retry_ms = http.next_retry_epoch_ms(RateSlot::Cloud);
        s.temp_next_retry_ms = http.next_retry_epoch_ms(RateSlot::Temp);
        s
    }

    pub fn set_shortcut_registered(&self, app: &AppHandle, ok: bool, dnd: bool) {
        self.shortcut_registered.store(ok, Ordering::Relaxed);
        self.emit_status(app, dnd);
    }

    pub fn emit_status(&self, app: &AppHandle, dnd: bool) {
        let http = app.state::<Http>();
        let snap = self.snapshot(dnd, &http);
        let _ = app.emit("sync:status", snap);
    }

    /// Records WebSocket transport heartbeat separately from REST mail fetch health,
    /// so receiving a plain `pong` NEVER masks a failing REST fetch error.
    pub fn record_ws_alive(&self, app: &AppHandle, dnd: bool) {
        {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            s.cloud_ws_alive_ms = now_ms();
        }
        self.emit_status(app, dnd);
    }

    pub fn record_foreground_result(
        &self,
        app: &AppHandle,
        dnd: bool,
        cloud_outcome: Option<Result<(), String>>,
        temp_outcome: Option<Result<(), String>>,
    ) {
        let mut changed = false;
        {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(res) = cloud_outcome {
                match res {
                    Ok(()) => {
                        s.cloud_last_ok_ms = now_ms();
                        s.cloud_last_error.clear();
                        changed = true;
                    }
                    Err(e) => {
                        if s.cloud_last_error != e {
                            s.cloud_last_error = e;
                            changed = true;
                        }
                    }
                }
            }
            if let Some(res) = temp_outcome {
                match res {
                    Ok(()) => {
                        s.temp_last_ok_ms = now_ms();
                        s.temp_last_error.clear();
                        changed = true;
                    }
                    Err(e) => {
                        if s.temp_last_error != e {
                            s.temp_last_error = e;
                            changed = true;
                        }
                    }
                }
            }
        }
        if changed {
            self.emit_status(app, dnd);
        }
    }

    fn set_cloud_status(
        &self,
        app: &AppHandle,
        mode: &str,
        detail: impl Into<String>,
        dnd: bool,
        ws_alive: bool,
        last_error: Option<String>,
    ) {
        let detail = detail.into();
        let changed = {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            let mut dirty = false;
            if s.cloud_mode != mode {
                s.cloud_mode = mode.into();
                dirty = true;
            }
            if s.cloud_detail != detail {
                s.cloud_detail = detail;
                dirty = true;
            }
            if s.dnd != dnd {
                s.dnd = dnd;
                dirty = true;
            }
            if ws_alive {
                s.cloud_ws_alive_ms = now_ms();
                dirty = true;
            }
            if let Some(err) = last_error {
                if s.cloud_last_error != err {
                    s.cloud_last_error = err;
                    dirty = true;
                }
            }
            if mode == "idle" {
                s.cloud_last_ok_ms = 0;
                s.cloud_ws_alive_ms = 0;
                s.cloud_last_error.clear();
            }
            dirty
        };
        if changed {
            self.emit_status(app, dnd);
        }
    }

    fn set_temp_status(
        &self,
        app: &AppHandle,
        mode: &str,
        dnd: bool,
        ok_now: bool,
        last_error: Option<String>,
    ) {
        let changed = {
            let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
            let mut dirty = false;
            if s.temp_mode != mode {
                s.temp_mode = mode.into();
                dirty = true;
            }
            if s.dnd != dnd {
                s.dnd = dnd;
                dirty = true;
            }
            if ok_now {
                s.temp_last_ok_ms = now_ms();
                if last_error.is_none() {
                    s.temp_last_error.clear();
                }
                dirty = true;
            }
            if let Some(err) = last_error {
                if s.temp_last_error != err {
                    s.temp_last_error = err;
                    dirty = true;
                }
            }
            if mode == "idle" {
                s.temp_last_ok_ms = 0;
                s.temp_last_error.clear();
            }
            dirty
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
    RateLimited(u64),
    Error,
    Stale,
}

enum WsOutcome {
    Disconnected,
    AuthExpired,
    Stale,
}

#[allow(clippy::too_many_arguments)]
async fn poll_cloud_latest(
    app: &AppHandle,
    http: &Http,
    store: &Store,
    notifier: &Notifier,
    sync: &SyncHandle,
    cloud: &Cloud,
    epoch: u64,
    last_seen_id: &mut i64,
    primary_account_id: i64,
) -> PollOutcome {
    match cloud_mail::latest(http, cloud, *last_seen_id, primary_account_id).await {
        Ok(mut mails) => {
            let mut max_id = *last_seen_id;
            for m in &mails {
                if m.id > max_id {
                    max_id = m.id;
                }
            }
            mails.sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
            let cache = app.state::<MailCache>();
            let outcome = store.with_lock(|cur| {
                if cur.cloud_epoch != epoch {
                    return None;
                }
                let dnd = cur.prefs.dnd;
                let show_details = cur.prefs.show_notification_details;
                if mails.is_empty() {
                    return Some((dnd, show_details, Vec::new(), 0usize, None));
                }
                let (fresh, unread) = notifier.record_fresh(&mails);
                let cache_warn = if !fresh.is_empty() {
                    cache
                        .merge_incoming(
                            &fresh,
                            cur.cloud_owner().as_deref(),
                            cur.temp_owner().as_deref(),
                            !cur.prefs.temp_session_only_cache,
                        )
                        .err()
                } else {
                    None
                };
                Some((dnd, show_details, fresh, unread, cache_warn))
            });
            let Some((dnd, show_details, fresh, unread, cache_warn)) = outcome else {
                return PollOutcome::Stale;
            };
            *last_seen_id = max_id;
            sync.record_foreground_result(app, dnd, Some(Ok(())), None);
            if let Some(err) = cache_warn {
                let _ = app.emit("cache:warning", err);
            }
            if !fresh.is_empty() {
                notifier.notify_fresh(app, dnd, show_details, &fresh, unread);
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
        Err(err) => {
            let dnd = store.read().prefs.dnd;
            sync.record_foreground_result(app, dnd, Some(Err(err.clone())), None);
            if let Some(secs) = parse_rate_limit_secs(&err) {
                PollOutcome::RateLimited(secs)
            } else {
                PollOutcome::Error
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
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
    if cloud.token_field.has_decrypt_error() {
        return WsOutcome::AuthExpired;
    }
    let Ok((ws_url, origin)) = http::build_allowed_wss_url(&cloud.info.url, "/realtime") else {
        return WsOutcome::Disconnected;
    };
    let Ok(mut req) = ws_url.as_str().into_client_request() else {
        return WsOutcome::Disconnected;
    };
    let (Ok(origin_hdr), Ok(auth_hdr)) = (
        HeaderValue::from_str(&origin),
        HeaderValue::from_str(cloud.token()),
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

    sync.set_cloud_status(
        app,
        "ws",
        "实时推送已连接 (WSS)",
        store.read().prefs.dnd,
        true,
        None,
    );

    let mut deferred_catchup: Option<Instant> = None;

    // Catch up any emails that arrived while reconnecting, respecting 429 rate-limit backoff.
    match poll_cloud_latest(
        app,
        http,
        store,
        notifier,
        sync,
        cloud,
        epoch,
        last_seen_id,
        primary_account_id,
    )
    .await
    {
        PollOutcome::AuthExpired => return WsOutcome::AuthExpired,
        PollOutcome::Stale => return WsOutcome::Stale,
        PollOutcome::RateLimited(secs) => {
            deferred_catchup = Some(Instant::now() + Duration::from_secs(secs));
        }
        PollOutcome::Ok | PollOutcome::Error => {}
    }

    let (mut write, mut read) = ws_stream.split();
    let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
    ping_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ping_interval.tick().await;
    // Independent 30-second deadline started on ping send and cleared ONLY on pong/frame receipt.
    let mut pong_deadline: Option<Instant> = None;

    loop {
        tokio::select! {
            _ = async {
                match pong_deadline {
                    Some(deadline) => tokio::time::sleep_until(deadline).await,
                    None => std::future::pending::<()>().await,
                }
            } => {
                // Half-open dead connection: no pong arrived within 30s of ping.
                let _ = write.close().await;
                return WsOutcome::Disconnected;
            }
            _ = async {
                match deferred_catchup {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending::<()>().await,
                }
            } => {
                deferred_catchup = None;
                match poll_cloud_latest(
                    app,
                    http,
                    store,
                    notifier,
                    sync,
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
                    PollOutcome::RateLimited(secs) => {
                        deferred_catchup = Some(Instant::now() + Duration::from_secs(secs));
                    }
                    PollOutcome::Ok | PollOutcome::Error => {}
                }
            }
            _ = ping_interval.tick() => {
                if pong_deadline.is_none() {
                    if write.send(Message::text("ping")).await.is_err() {
                        return WsOutcome::Disconnected;
                    }
                    pong_deadline = Some(Instant::now() + Duration::from_secs(30));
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
                            pong_deadline = None;
                            sync.record_ws_alive(app, store.read().prefs.dnd);
                            continue;
                        }
                        pong_deadline = None;
                        sync.record_ws_alive(app, store.read().prefs.dnd);
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
                            match val["type"].as_str().unwrap_or("") {
                                "new_message" => {
                                    if let Some(wait) = http.remaining_backoff_secs(RateSlot::Cloud) {
                                        deferred_catchup = Some(Instant::now() + Duration::from_secs(wait));
                                        continue;
                                    }
                                    match poll_cloud_latest(
                                        app,
                                        http,
                                        store,
                                        notifier,
                                        sync,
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
                                        PollOutcome::RateLimited(secs) => {
                                            deferred_catchup = Some(Instant::now() + Duration::from_secs(secs));
                                        }
                                        PollOutcome::Ok | PollOutcome::Error => {}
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
                        pong_deadline = None;
                        sync.record_ws_alive(app, store.read().prefs.dnd);
                        if write.send(Message::Pong(payload)).await.is_err() {
                            return WsOutcome::Disconnected;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {
                        pong_deadline = None;
                        sync.record_ws_alive(app, store.read().prefs.dnd);
                    }
                    Some(Ok(Message::Close(frame))) => {
                        if frame.is_some_and(|f| u16::from(f.code) == 4401) {
                            return WsOutcome::AuthExpired;
                        }
                        return WsOutcome::Disconnected;
                    }
                    Some(Ok(_)) => {
                        pong_deadline = None;
                    }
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
    let mut startup_grace = true;

    loop {
        let _ = rx.borrow_and_update();
        let cfg = store.read();
        let dnd = cfg.prefs.dnd;
        let Some(cloud) = cfg.cloud_mail else {
            startup_grace = false;
            sync.set_cloud_status(&app, "idle", "未连接主力邮局", dnd, false, None);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        };
        let epoch = cfg.cloud_epoch;
        if let Some(err) = cloud.token_field.decrypt_error() {
            startup_grace = false;
            sync.set_cloud_status(
                &app,
                "auth_expired",
                "主力邮局凭证解密失败，请重新连接",
                dnd,
                false,
                Some(err.to_owned()),
            );
            if !wait_for_epoch_change(&store, &mut rx, epoch).await {
                break;
            }
            continue;
        }
        sync.set_cloud_status(&app, "connecting", "正在连接主力邮局…", dnd, false, None);

        // Give the foreground initial inbox fetch a brief grace window to populate the baseline
        // seed so app launch doesn't double-fetch `/api/account/list` + `/api/email/list`.
        let seeded = if let Some(pair) = sync.take_cloud_seed(epoch) {
            startup_grace = false;
            Some(pair)
        } else if startup_grace {
            startup_grace = false;
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
                res = rx.changed() => {
                    if res.is_err() {
                        break;
                    }
                    continue;
                }
            }
            if store.read().cloud_epoch != epoch {
                continue;
            }
            sync.take_cloud_seed(epoch)
        } else {
            None
        };

        let (primary_account_id, mut last_seen_id) = match seeded {
            Some((account_id, max_id)) => (account_id, max_id),
            None => match cloud_mail::page(&http, &cloud, None, 0, 0, "").await {
                Ok(page) => {
                    if store.read().cloud_epoch != epoch {
                        continue;
                    }
                    sync.record_foreground_result(&app, store.read().prefs.dnd, Some(Ok(())), None);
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
                        false,
                        Some(err),
                    );
                    if !wait_for_epoch_change(&store, &mut rx, epoch).await {
                        break;
                    }
                    continue;
                }
                Err(err) => {
                    let wait = parse_rate_limit_secs(&err).unwrap_or(15);
                    sync.set_cloud_status(
                        &app,
                        "poll",
                        "主力连接失败，等待重试",
                        store.read().prefs.dnd,
                        false,
                        Some(err),
                    );
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
                        res = rx.changed() => {
                            if res.is_err() {
                                break;
                            }
                        }
                    }
                    continue;
                }
            },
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
                        false,
                        Some("401：凭证已过期，请重新连接".into()),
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
                    sync.set_cloud_status(
                        &app,
                        "poll",
                        "WS 不可用，已切换 20s 增量轮询",
                        store.read().prefs.dnd,
                        false,
                        None,
                    );
                    let retry_ws_at = Instant::now() + Duration::from_secs(ws_backoff_secs);
                    let mut auth_expired = false;
                    let mut extra_wait = 0u64;
                    while Instant::now() < retry_ws_at {
                        if store.read().cloud_epoch != epoch {
                            break;
                        }
                        let remaining = retry_ws_at.saturating_duration_since(Instant::now());
                        let step = if extra_wait > 0 {
                            let w = extra_wait;
                            extra_wait = 0;
                            Duration::from_secs(w)
                        } else if let Some(gate) = http.remaining_backoff_secs(RateSlot::Cloud) {
                            Duration::from_secs(gate)
                        } else {
                            remaining.min(Duration::from_secs(20))
                        };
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
                            &sync,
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
                            PollOutcome::RateLimited(secs) => {
                                extra_wait = secs;
                            }
                            PollOutcome::Error | PollOutcome::Ok => {}
                            PollOutcome::Stale => break,
                        }
                    }
                    if auth_expired {
                        sync.set_cloud_status(
                            &app,
                            "auth_expired",
                            "主力邮局凭证已过期，请重新连接",
                            store.read().prefs.dnd,
                            false,
                            Some("401：凭证已过期，请重新连接".into()),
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
    let mut next_backoff_secs = 0u64;
    let mut startup_grace = true;

    loop {
        let _ = rx.borrow_and_update();
        let cfg = store.read();
        let dnd = cfg.prefs.dnd;
        let poll_secs = normalize_poll_seconds(cfg.prefs.temp_poll_seconds);

        let Some(temp) = cfg.temp_mail else {
            startup_grace = false;
            next_backoff_secs = 0;
            sync.clear_temp_ready();
            sync.set_temp_status(&app, "idle", dnd, false, None);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        };
        if let Some(err) = temp.site_password_field.decrypt_error() {
            startup_grace = false;
            sync.set_temp_status(&app, "auth_expired", dnd, false, Some(err.to_owned()));
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        if poll_secs == 0 {
            startup_grace = false;
            sync.set_temp_status(&app, "disabled", dnd, false, None);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }
        if !temp.mailboxes.iter().any(|b| !b.info.invalid) {
            startup_grace = false;
            sync.set_temp_status(&app, "idle", dnd, false, None);
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        }

        if startup_grace {
            startup_grace = false;
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
                res = rx.changed() => {
                    if res.is_err() {
                        break;
                    }
                }
            }
            continue;
        }

        sync.set_temp_status(&app, "polling", dnd, false, None);

        // Seed only pre-existing / newly imported addresses that are not yet marked ready.
        // Freshly created mailboxes are pre-marked ready by `create_temp_mailbox` so their
        // very first incoming OTP email is NEVER swallowed into `SeenRing`.
        let unseeded: HashSet<String> = temp
            .mailboxes
            .iter()
            .filter(|b| {
                !b.info.invalid && !sync.is_temp_address_ready(cfg.temp_epoch, &b.info.address)
            })
            .map(|b| b.info.address.clone())
            .collect();

        if !unseeded.is_empty() {
            let polled_jwts = inbox::snapshot_temp_jwts_for(&temp);
            let (mut mails, invalid, errors) =
                inbox::temp_pages_for(&http, &temp, |addr| unseeded.contains(addr)).await;
            mark_temp_invalid(&store, cfg.temp_epoch, &invalid);
            let seeded_ok = store.with_lock(|cur| {
                if cur.temp_epoch != cfg.temp_epoch {
                    return None;
                }
                inbox::filter_live_temp_mails(&mut mails, cur, &polled_jwts);
                let has_site_err = errors.iter().any(|e| e.address.is_none());
                if !has_site_err {
                    let ok_addrs: Vec<String> = unseeded
                        .iter()
                        .filter(|addr| {
                            !errors
                                .iter()
                                .any(|e| e.address.as_deref() == Some(addr.as_str()))
                                && !invalid.iter().any(|(a, _)| a == *addr)
                        })
                        .cloned()
                        .collect();
                    sync.mark_temp_addresses_ready(cfg.temp_epoch, ok_addrs);
                }
                let _ = notifier.seed_source_state(Source::Temp, &mails, false);
                let any_ready = cur.temp_mail.as_ref().is_some_and(|t| {
                    t.mailboxes.iter().any(|b| {
                        !b.info.invalid
                            && sync.is_temp_address_ready(cur.temp_epoch, &b.info.address)
                    })
                });
                Some((cur.prefs.dnd, any_ready))
            });
            let Some((cur_dnd, any_ready)) = seeded_ok else {
                continue;
            };
            if errors.is_empty() {
                sync.set_temp_status(&app, "polling", cur_dnd, true, None);
            } else {
                let first = errors[0].message.clone();
                if let Some(secs) = parse_rate_limit_secs(&first) {
                    next_backoff_secs = secs;
                }
                sync.set_temp_status(&app, "polling", cur_dnd, !mails.is_empty(), Some(first));
            }
            // Only wait-and-retry early when NO ready mailboxes exist yet; if other mailboxes
            // are already ready, fall through to the normal polling cadence so a failing
            // unseeded address can never starve healthy ready mailboxes.
            if !any_ready {
                if !errors.is_empty() {
                    let wait_secs = if next_backoff_secs > 0 {
                        let w = next_backoff_secs;
                        next_backoff_secs = 0;
                        w
                    } else if let Some(gate) = http.remaining_backoff_secs(RateSlot::Temp) {
                        gate
                    } else {
                        poll_secs as u64
                    };
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(wait_secs)) => {}
                        res = rx.changed() => {
                            if res.is_err() {
                                break;
                            }
                        }
                    }
                }
                continue;
            }
        }

        let wait_secs = if next_backoff_secs > 0 {
            let w = next_backoff_secs;
            next_backoff_secs = 0;
            w
        } else if let Some(gate) = http.remaining_backoff_secs(RateSlot::Temp) {
            gate
        } else {
            poll_secs as u64
        };

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(wait_secs)) => {}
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
        let ready_addrs: HashSet<String> = current_temp
            .mailboxes
            .iter()
            .filter(|b| {
                !b.info.invalid && sync.is_temp_address_ready(current.temp_epoch, &b.info.address)
            })
            .map(|b| b.info.address.clone())
            .collect();
        if ready_addrs.is_empty() {
            continue;
        }
        let polled_jwts = inbox::snapshot_temp_jwts_for(&current_temp);

        let (mut mails, invalid, errors) =
            inbox::temp_pages_for(&http, &current_temp, |addr| ready_addrs.contains(addr)).await;
        mark_temp_invalid(&store, current.temp_epoch, &invalid);

        mails.sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
        let cache = app.state::<MailCache>();
        let outcome = store.with_lock(|cur| {
            if cur.temp_epoch != current.temp_epoch {
                return None;
            }
            inbox::filter_live_temp_mails(&mut mails, cur, &polled_jwts);
            let cur_dnd = cur.prefs.dnd;
            let show_details = cur.prefs.show_notification_details;
            if mails.is_empty() {
                return Some((cur_dnd, show_details, false, Vec::new(), 0usize, None));
            }
            let (fresh, unread) = notifier.record_fresh(&mails);
            let cache_warn = if !fresh.is_empty() {
                cache
                    .merge_incoming(
                        &fresh,
                        cur.cloud_owner().as_deref(),
                        cur.temp_owner().as_deref(),
                        !cur.prefs.temp_session_only_cache,
                    )
                    .err()
            } else {
                None
            };
            Some((cur_dnd, show_details, true, fresh, unread, cache_warn))
        });
        let Some((cur_dnd, show_details, had_mails, fresh, unread, cache_warn)) = outcome else {
            continue;
        };
        if errors.is_empty() {
            sync.set_temp_status(&app, "polling", cur_dnd, true, None);
        } else {
            let first = errors[0].message.clone();
            if let Some(secs) = parse_rate_limit_secs(&first) {
                next_backoff_secs = secs;
            }
            sync.set_temp_status(&app, "polling", cur_dnd, had_mails, Some(first));
        }
        if let Some(err) = cache_warn {
            let _ = app.emit("cache:warning", err);
        }
        if !fresh.is_empty() {
            notifier.notify_fresh(&app, cur_dnd, show_details, &fresh, unread);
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
                        .any(|(a, j)| a == &b.info.address && j == b.jwt())
                    {
                        b.info.invalid = true;
                    }
                }
            }
        }
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::{parse_rate_limit_secs, SyncHandle};

    #[test]
    fn tracks_temp_address_readiness_per_epoch_and_cloud_seed() {
        let h = SyncHandle::new(false);
        assert!(!h.is_temp_address_ready(1, "a@temp.test"));
        h.mark_temp_address_ready(1, "a@temp.test");
        assert!(h.is_temp_address_ready(1, "a@temp.test"));
        assert!(!h.is_temp_address_ready(2, "a@temp.test"));

        // Advancing epoch purges stale epoch entries.
        h.mark_temp_address_ready(2, "b@temp.test");
        assert!(!h.is_temp_address_ready(1, "a@temp.test"));
        assert!(h.is_temp_address_ready(2, "b@temp.test"));

        h.forget_temp_address("b@temp.test");
        assert!(!h.is_temp_address_ready(2, "b@temp.test"));

        h.record_cloud_seed(3, 7, 100);
        h.record_cloud_seed(3, 7, 120);
        assert_eq!(h.take_cloud_seed(2), None);
        assert_eq!(h.take_cloud_seed(3), Some((7, 120)));
        assert_eq!(h.take_cloud_seed(3), None);

        assert_eq!(parse_rate_limit_secs("429:45：限流"), Some(45));
        assert_eq!(parse_rate_limit_secs("429:2:slow"), Some(5));
        assert_eq!(parse_rate_limit_secs("500 error"), None);
    }
}
