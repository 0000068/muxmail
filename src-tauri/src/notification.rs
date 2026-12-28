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

    fn retain(&mut self, mut keep: impl FnMut(&(Source, Option<String>, i64)) -> bool) {
        self.set.retain(|k| keep(k));
        self.order.retain(|k| self.set.contains(k));
    }

    fn clear(&mut self) {
        self.set.clear();
        self.order.clear();
    }
}

#[derive(Default)]
pub struct Notifier {
    seen: Mutex<SeenRing>,
    unread_keys: Mutex<HashSet<(Source, Option<String>, i64)>>,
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
        self.unread_keys
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        tray::update_tooltip(app, 0);
    }

    pub fn clear_source(&self, app: &AppHandle, source: Source) {
        let unread = self.clear_source_state(source);
        tray::update_tooltip(app, unread);
    }

    pub fn forget_temp_address(&self, app: &AppHandle, address: &str) {
        self.seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|k| !(k.0 == Source::Temp && k.1.as_deref() == Some(address)));
        let unread = {
            let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
            set.retain(|k| !(k.0 == Source::Temp && k.1.as_deref() == Some(address)));
            set.len()
        };
        tray::update_tooltip(app, unread);
    }

    pub fn mark_seen_read(
        &self,
        app: &AppHandle,
        source: Source,
        id: i64,
        temp_address: Option<&str>,
    ) {
        let key = (source, temp_address.map(str::to_owned), id);
        let unread = {
            let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
            set.remove(&key);
            set.len()
        };
        tray::update_tooltip(app, unread);
    }

    /// Lock-safe state half of `seed_source`: registers existing mails and optionally refreshes
    /// `unread_keys` without invoking OS tray APIs, returning the updated unread count when
    /// the tray tooltip should be refreshed outside `Store`'s mutex.
    pub fn seed_source_state(
        &self,
        source: Source,
        mails: &[UnifiedMail],
        replace_unread: bool,
    ) -> Option<usize> {
        {
            let mut ring = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            for m in mails.iter().filter(|m| m.source == source) {
                ring.insert(mail_key(m));
            }
        }
        if replace_unread {
            let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
            set.retain(|k| k.0 != source);
            for m in mails.iter().filter(|m| m.source == source && m.unread) {
                set.insert(mail_key(m));
            }
            Some(set.len())
        } else {
            None
        }
    }

    pub fn clear_source_state(&self, source: Source) -> usize {
        self.seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|k| k.0 != source);
        let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
        set.retain(|k| k.0 != source);
        set.len()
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
            let unread = {
                let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
                set.clear();
                for m in mails.iter().filter(|m| m.unread) {
                    set.insert(mail_key(m));
                }
                set.len()
            };
            tray::update_tooltip(app, unread);
        }
    }

    /// Deduplicates `incoming` against `SeenRing` and updates `unread_keys` without touching
    /// OS UI / tray APIs, safe to invoke while holding `Store`'s mutex for atomic epoch checks.
    pub fn record_fresh(&self, incoming: &[UnifiedMail]) -> (Vec<UnifiedMail>, usize) {
        let mut fresh = Vec::new();
        {
            let mut ring = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            for m in incoming {
                if ring.insert(mail_key(m)) {
                    fresh.push(m.clone());
                }
            }
        }
        let unread = {
            let mut set = self.unread_keys.lock().unwrap_or_else(|e| e.into_inner());
            for m in fresh.iter().filter(|m| m.unread) {
                set.insert(mail_key(m));
            }
            set.len()
        };
        (fresh, unread)
    }

    /// Updates tray tooltip and fires deduplicated OS Toast outside any `Store` lock.
    pub fn notify_fresh(
        &self,
        app: &AppHandle,
        dnd: bool,
        show_details: bool,
        fresh: &[UnifiedMail],
        unread: usize,
    ) {
        if fresh.is_empty() {
            return;
        }
        tray::update_tooltip(app, unread);

        if dnd || tray::is_focused_visible(app) {
            return;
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
            return;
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
            for m in fresh {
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
    }
}

#[cfg(test)]
mod tests {
    use super::SeenRing;
    use crate::adapters::Source;

    #[test]
    fn deduplicates_and_retains_by_source_and_temp_address() {
        let mut ring = SeenRing::default();
        assert!(ring.insert((Source::Cloud, None, 1)));
        assert!(!ring.insert((Source::Cloud, None, 1)));
        assert!(ring.insert((Source::Temp, Some("a@temp.test".into()), 10)));
        assert!(ring.insert((Source::Temp, Some("b@temp.test".into()), 11)));

        ring.retain(|k| !(k.0 == Source::Temp && k.1.as_deref() == Some("a@temp.test")));
        assert!(ring.insert((Source::Temp, Some("a@temp.test".into()), 10)));
        assert!(!ring.insert((Source::Temp, Some("b@temp.test".into()), 11)));

        ring.retain(|k| k.0 != Source::Cloud);
        assert!(ring.insert((Source::Cloud, None, 1)));
    }
}
