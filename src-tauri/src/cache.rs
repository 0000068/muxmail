use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::adapters::{cloud_mail, Source, UnifiedMail};

const CACHE_SCHEMA: u32 = 2;
const MAX_CACHED_MAILS: usize = 200;
const MAX_CACHED_HTML_BYTES: usize = 256 * 1024;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CachedInbox {
    pub schema_version: u32,
    pub updated_at_ms: u64,
    pub cloud_owner: Option<String>,
    pub temp_owner: Option<String>,
    pub mails: Vec<UnifiedMail>,
    pub cloud_accounts: Vec<cloud_mail::Account>,
    pub cache_bytes: u64,
    pub mail_count: usize,
}

pub struct MailCache {
    path: PathBuf,
    state: Mutex<CachedInbox>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn mail_key(m: &UnifiedMail) -> (Source, Option<String>, i64) {
    (m.source, m.temp_address.clone(), m.id)
}

fn trim_mail(mut m: UnifiedMail) -> UnifiedMail {
    if m.html.len() > MAX_CACHED_HTML_BYTES {
        m.html.clear();
    }
    m
}

fn persist(path: &Path, data: &CachedInbox) -> std::io::Result<u64> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    let bytes = serde_json::to_vec(data)?;
    let len = bytes.len() as u64;
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map(|()| len)
}

impl MailCache {
    pub fn open(dir: PathBuf) -> Self {
        let path = dir.join("inbox-cache.json");
        let mut data = match fs::read(&path) {
            Ok(bytes) => {
                let len = bytes.len() as u64;
                serde_json::from_slice::<CachedInbox>(&bytes)
                    .ok()
                    .filter(|c| c.schema_version == CACHE_SCHEMA)
                    .map(|mut c| {
                        c.cache_bytes = len;
                        c.mail_count = c.mails.len();
                        c
                    })
                    .unwrap_or_default()
            }
            Err(_) => CachedInbox::default(),
        };
        data.schema_version = CACHE_SCHEMA;
        Self {
            path,
            state: Mutex::new(data),
        }
    }

    pub fn snapshot_for(
        &self,
        cloud_owner: Option<&str>,
        temp_owner: Option<&str>,
        allow_temp_cache: bool,
        include_mails: bool,
    ) -> CachedInbox {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let cloud_match =
            cloud_owner.is_some() && guard.cloud_owner.as_deref() == cloud_owner;
        let temp_match = allow_temp_cache
            && temp_owner.is_some()
            && guard.temp_owner.as_deref() == temp_owner;

        let matched = |m: &&UnifiedMail| match m.source {
            Source::Cloud => cloud_match,
            Source::Temp => temp_match,
        };

        let (mails, mail_count) = if include_mails {
            let list: Vec<UnifiedMail> = guard.mails.iter().filter(matched).cloned().collect();
            let count = list.len();
            (list, count)
        } else {
            let count = guard.mails.iter().filter(matched).count();
            (Vec::new(), count)
        };

        CachedInbox {
            schema_version: CACHE_SCHEMA,
            updated_at_ms: if mail_count > 0 || cloud_match || temp_match {
                guard.updated_at_ms
            } else {
                0
            },
            cloud_owner: if cloud_match {
                guard.cloud_owner.clone()
            } else {
                None
            },
            temp_owner: if temp_match {
                guard.temp_owner.clone()
            } else {
                None
            },
            mails,
            cloud_accounts: if include_mails && cloud_match {
                guard.cloud_accounts.clone()
            } else {
                Vec::new()
            },
            cache_bytes: if mail_count > 0 && (cloud_match || temp_match) {
                guard.cache_bytes
            } else {
                0
            },
            mail_count,
        }
    }

    fn commit_locked(&self, guard: &mut CachedInbox) -> Result<(), String> {
        guard.schema_version = CACHE_SCHEMA;
        guard
            .mails
            .sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
        guard.mails.truncate(MAX_CACHED_MAILS);
        guard.mail_count = guard.mails.len();
        guard.updated_at_ms = now_ms();
        let len = persist(&self.path, guard).map_err(|e| format!("无法写入本地缓存文件：{e}"))?;
        guard.cache_bytes = len;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn replace_primary(
        &self,
        mails: &[UnifiedMail],
        accounts: &[cloud_mail::Account],
        keep_existing_cloud: bool,
        keep_existing_temp: bool,
        cloud_owner: Option<&str>,
        temp_owner: Option<&str>,
        allow_temp_cache: bool,
    ) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let cloud_same = cloud_owner.is_some() && guard.cloud_owner.as_deref() == cloud_owner;
        let temp_same =
            allow_temp_cache && temp_owner.is_some() && guard.temp_owner.as_deref() == temp_owner;

        let mut map: HashMap<(Source, Option<String>, i64), UnifiedMail> = HashMap::new();
        for old in &guard.mails {
            let retain = match old.source {
                Source::Cloud => cloud_same && keep_existing_cloud,
                Source::Temp => temp_same && keep_existing_temp,
            };
            if retain {
                map.insert(mail_key(old), old.clone());
            }
        }
        for m in mails {
            let allow = match m.source {
                Source::Cloud => cloud_owner.is_some(),
                Source::Temp => allow_temp_cache && temp_owner.is_some(),
            };
            if allow {
                map.insert(mail_key(m), trim_mail(m.clone()));
            }
        }

        guard.mails = map.into_values().collect();
        guard.cloud_owner = cloud_owner.map(str::to_owned);
        guard.temp_owner = if allow_temp_cache {
            temp_owner.map(str::to_owned)
        } else {
            None
        };
        if cloud_owner.is_some() && !keep_existing_cloud {
            guard.cloud_accounts = accounts.to_vec();
        } else if !cloud_same {
            guard.cloud_accounts.clear();
        }
        self.commit_locked(&mut guard)
    }

    pub fn merge_incoming(
        &self,
        incoming: &[UnifiedMail],
        cloud_owner: Option<&str>,
        temp_owner: Option<&str>,
        allow_temp_cache: bool,
    ) -> Result<(), String> {
        if incoming.is_empty() {
            return Ok(());
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let cloud_same = cloud_owner.is_some() && guard.cloud_owner.as_deref() == cloud_owner;
        let temp_same =
            allow_temp_cache && temp_owner.is_some() && guard.temp_owner.as_deref() == temp_owner;
        let mut map: HashMap<(Source, Option<String>, i64), UnifiedMail> = guard
            .mails
            .drain(..)
            .filter(|m| match m.source {
                Source::Cloud => cloud_same,
                Source::Temp => temp_same,
            })
            .map(|m| (mail_key(&m), m))
            .collect();

        let mut changed = false;
        for m in incoming {
            match m.source {
                Source::Cloud if cloud_owner.is_some() => {
                    guard.cloud_owner = cloud_owner.map(str::to_owned);
                    map.insert(mail_key(m), trim_mail(m.clone()));
                    changed = true;
                }
                Source::Temp if allow_temp_cache && temp_owner.is_some() => {
                    guard.temp_owner = temp_owner.map(str::to_owned);
                    map.insert(mail_key(m), trim_mail(m.clone()));
                    changed = true;
                }
                _ => {}
            }
        }
        guard.mails = map.into_values().collect();
        if changed {
            self.commit_locked(&mut guard)?;
        }
        Ok(())
    }

    pub fn mark_read(
        &self,
        source: Source,
        id: i64,
        temp_address: Option<&str>,
    ) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        for m in &mut guard.mails {
            if m.source == source
                && m.id == id
                && m.temp_address.as_deref() == temp_address
                && m.unread
            {
                m.unread = false;
                changed = true;
            }
        }
        if changed {
            self.commit_locked(&mut guard)?;
        }
        Ok(())
    }

    pub fn remove_mail(
        &self,
        source: Source,
        id: i64,
        temp_address: Option<&str>,
    ) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.mails.len();
        guard.mails.retain(|m| {
            !(m.source == source && m.id == id && m.temp_address.as_deref() == temp_address)
        });
        if guard.mails.len() != before {
            self.commit_locked(&mut guard)?;
        }
        Ok(())
    }

    pub fn prune_source(&self, source: Source) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.mails.retain(|m| m.source != source);
        match source {
            Source::Cloud => {
                guard.cloud_owner = None;
                guard.cloud_accounts.clear();
            }
            Source::Temp => {
                guard.temp_owner = None;
            }
        }
        self.commit_locked(&mut guard)
    }

    pub fn prune_temp_address(&self, address: &str) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.mails.len();
        guard
            .mails
            .retain(|m| !(m.source == Source::Temp && m.temp_address.as_deref() == Some(address)));
        if guard.mails.len() != before {
            self.commit_locked(&mut guard)?;
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if self.path.exists() {
            fs::remove_file(&self.path).map_err(|e| format!("无法删除本地缓存文件：{e}"))?;
        }
        *guard = CachedInbox {
            schema_version: CACHE_SCHEMA,
            ..Default::default()
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::MailCache;
    use crate::adapters::{MailDirection, Source, UnifiedMail};
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "muxmail-cache-test-{name}-{}-{id}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample_mail(source: Source, id: i64, temp_address: Option<&str>, unread: bool) -> UnifiedMail {
        UnifiedMail {
            source,
            id,
            account_id: if source == Source::Cloud { Some(1) } else { None },
            temp_address: temp_address.map(str::to_owned),
            sender: "Sender".into(),
            sender_address: "sender@example.com".into(),
            recipient: temp_address.unwrap_or("owner@example.com").into(),
            subject: format!("Mail {id}"),
            text: "Hello".into(),
            html: String::new(),
            unread,
            code: String::new(),
            auth_link: String::new(),
            timestamp_ms: 1_700_000_000_000 + id * 1000,
            date: "2026-12-02T00:00:00Z".into(),
            attachments: Vec::new(),
            send_status: None,
            send_error: String::new(),
            direction: MailDirection::Incoming,
        }
    }

    #[test]
    fn isolates_owners_and_prunes_temp_addresses() {
        let dir = temp_dir("isolation");
        let cache = MailCache::open(dir.clone());
        let cloud_mail = sample_mail(Source::Cloud, 1, None, true);
        let temp_a = sample_mail(Source::Temp, 2, Some("a@temp.test"), true);
        let temp_b = sample_mail(Source::Temp, 3, Some("b@temp.test"), false);

        cache
            .replace_primary(
                &[cloud_mail, temp_a, temp_b],
                &[],
                false,
                false,
                Some("https://c.test|a@c.test"),
                Some("https://t.test"),
                true,
            )
            .unwrap();

        let stats = cache.snapshot_for(
            Some("https://c.test|a@c.test"),
            Some("https://t.test"),
            true,
            false,
        );
        assert_eq!(stats.mail_count, 3);
        assert!(stats.mails.is_empty());

        let other_owner = cache.snapshot_for(
            Some("https://c.test|other@c.test"),
            Some("https://t.test"),
            false,
            true,
        );
        assert_eq!(other_owner.mail_count, 0);

        cache.mark_read(Source::Cloud, 1, None).unwrap();
        cache.prune_temp_address("a@temp.test").unwrap();

        let snap = cache.snapshot_for(
            Some("https://c.test|a@c.test"),
            Some("https://t.test"),
            true,
            true,
        );
        assert_eq!(snap.mails.len(), 2);
        assert!(snap.mails.iter().all(|m| m.temp_address.as_deref() != Some("a@temp.test")));
        assert!(!snap.mails.iter().find(|m| m.id == 1).unwrap().unread);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
