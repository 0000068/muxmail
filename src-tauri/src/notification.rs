use std::{
    collections::{HashSet, VecDeque},
    sync::Mutex,
};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::{
    adapters::{Source, UnifiedMail},
    tray,
};

const MAX_SEEN: usize = 4096;

#[derive(Default)]
struct SeenRing {
    set: HashSet<(Source, Option<String>, i64)>,
    order: VecDeque<(Source, Option<String>, i64)>,
}

impl SeenRing {
    fn insert(&mut self, key: (Source, Option<String>, i64)) -> bool {
        if !self.set.insert(key.clone()) {
            return false;
        }
        self.order.push_back(key);
        while self.order.len() > MAX_SEEN {
            if let Some(oldest) = self.order.pop_front() {
                self.set.remove(&oldest);
            }
        }
        true
    }

    fn clear(&mut self) {
        self.set.clear();
        self.order.clear();
    }
}

#[derive(Default)]
pub struct Notifier {
    seen: Mutex<SeenRing>,
    unread_hint: Mutex<usize>,
}

fn mail_key(m: &UnifiedMail) -> (Source, Option<String>, i64) {
    (m.source, m.temp_address.clone(), m.id)
}

fn sender_name(m: &UnifiedMail) -> &str {
    if !m.sender.trim().is_empty() {
        m.sender.trim()
    } else if !m.sender_address.trim().is_empty() {
        m.sender_address.trim()
    } else {
        "新邮件"
    }
}

impl Notifier {
    pub fn clear(&self, app: &AppHandle) {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.unread_hint.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        tray::update_tooltip(app, 0);
    }

    /// Register existing mails without firing OS notifications (startup seed).
    pub fn seed(&self, app: &AppHandle, mails: &[UnifiedMail], update_unread: bool) {
        {
            let mut ring = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            for m in mails {
                ring.insert(mail_key(m));
            }
        }
        if update_unread {
            let unread = mails.iter().filter(|m| m.unread).count();
            *self.unread_hint.lock().unwrap_or_else(|e| e.into_inner()) = unread;
            tray::update_tooltip(app, unread);
        }
    }

    /// Filter out previously seen mails, update tray tooltip, and fire deduplicated OS Toast.
    pub fn dispatch(
        &self,
        app: &AppHandle,
        dnd: bool,
        show_details: bool,
        incoming: &[UnifiedMail],
    ) -> Vec<UnifiedMail> {
        let mut fresh = Vec::new();
        {
            let mut ring = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            for m in incoming {
                if ring.insert(mail_key(m)) {
                    fresh.push(m.clone());
                }
            }
        }
        if fresh.is_empty() {
            return fresh;
        }

        let unread = {
            let mut count = self.unread_hint.lock().unwrap_or_else(|e| e.into_inner());
            *count = count.saturating_add(fresh.iter().filter(|m| m.unread).count());
            *count
        };
        tray::update_tooltip(app, unread);

        if dnd || tray::is_focused_visible(app) {
            return fresh;
        }

        if !show_details {
            let has_cloud = fresh.iter().any(|m| m.source == Source::Cloud);
            let has_temp = fresh.iter().any(|m| m.source == Source::Temp);
            let scope = match (has_cloud, has_temp) {
                (true, true) => "主力与临时邮局",
                (true, false) => "主力邮局",
                (false, true) => "临时邮箱",
                _ => "邮箱",
            };
            let title = format!("MuxMail · {scope}");
            let body = format!("收到 {} 封新邮件，点击查看详情", fresh.len());
            let _ = app.notification().builder().title(title).body(body).show();
            return fresh;
        }

        if fresh.len() >= 3 {
            let title = format!("MuxMail · 收到 {} 封新邮件", fresh.len());
            let first = &fresh[0];
            let body = format!(
                "最新：{} — {}",
                sender_name(first),
                if first.subject.trim().is_empty() {
                    "无主题"
                } else {
                    first.subject.trim()
                }
            );
            let _ = app.notification().builder().title(title).body(body).show();
        } else {
            for m in &fresh {
                let tag = match m.source {
                    Source::Cloud => "主力邮局",
                    Source::Temp => "临时邮箱",
                };
                let title = format!("{} · {}", sender_name(m), tag);
                let subject = if m.subject.trim().is_empty() {
                    "无主题"
                } else {
                    m.subject.trim()
                };
                let body = if !m.code.trim().is_empty() {
                    format!("验证码：{} · {}", m.code.trim(), subject)
                } else {
                    subject.to_owned()
                };
                let _ = app.notification().builder().title(title).body(body).show();
            }
        }

        fresh
    }
}
