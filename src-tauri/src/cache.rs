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

const CACHE_SCHEMA: u32 = 1;
const MAX_CACHED_MAILS: usize = 200;
const MAX_CACHED_HTML_BYTES: usize = 256 * 1024;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CachedInbox {
    pub schema_version: u32,
    pub updated_at_ms: u64,
    pub mails: Vec<UnifiedMail>,
    pub cloud_accounts: Vec<cloud_mail::Account>,
    pub cache_bytes: u64,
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

    pub fn snapshot(&self) -> CachedInbox {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn commit_locked(&self, guard: &mut CachedInbox) {
        guard.schema_version = CACHE_SCHEMA;
        guard.mails.sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
        guard.mails.truncate(MAX_CACHED_MAILS);
        guard.updated_at_ms = now_ms();
        if let Ok(len) = persist(&self.path, guard) {
            guard.cache_bytes = len;
        }
    }

    pub fn replace_primary(
        &self,
        mails: &[UnifiedMail],
        accounts: &[cloud_mail::Account],
        keep_existing_cloud: bool,
        keep_existing_temp: bool,
        has_cloud: bool,
        has_temp: bool,
    ) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut map: HashMap<(Source, Option<String>, i64), UnifiedMail> = HashMap::new();

        for old in &guard.mails {
            let retain = match old.source {
                Source::Cloud => has_cloud && keep_existing_cloud,
                Source::Temp => has_temp && keep_existing_temp,
            };
            if retain {
                map.insert(mail_key(old), old.clone());
            }
        }
        for m in mails {
            map.insert(mail_key(m), trim_mail(m.clone()));
        }

        guard.mails = map.into_values().collect();
        if has_cloud && !keep_existing_cloud {
            guard.cloud_accounts = accounts.to_vec();
        } else if !has_cloud {
            guard.cloud_accounts.clear();
        }
        self.commit_locked(&mut guard);
    }

    pub fn merge_incoming(&self, incoming: &[UnifiedMail]) {
        if incoming.is_empty() {
            return;
        }
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut map: HashMap<(Source, Option<String>, i64), UnifiedMail> = guard
            .mails
            .drain(..)
            .map(|m| (mail_key(&m), m))
            .collect();
        for m in incoming {
            map.insert(mail_key(m), trim_mail(m.clone()));
        }
        guard.mails = map.into_values().collect();
        self.commit_locked(&mut guard);
    }

    pub fn mark_read(&self, source: Source, id: i64, temp_address: Option<&str>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        for m in &mut guard.mails {
            if m.source == source && m.id == id && m.temp_address.as_deref() == temp_address {
                if m.unread {
                    m.unread = false;
                    changed = true;
                }
            }
        }
        if changed {
            self.commit_locked(&mut guard);
        }
    }

    pub fn remove_mail(&self, source: Source, id: i64, temp_address: Option<&str>) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.mails.len();
        guard
            .mails
            .retain(|m| !(m.source == source && m.id == id && m.temp_address.as_deref() == temp_address));
        if guard.mails.len() != before {
            self.commit_locked(&mut guard);
        }
    }

    pub fn prune_source(&self, source: Source) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.mails.retain(|m| m.source != source);
        if source == Source::Cloud {
            guard.cloud_accounts.clear();
        }
        self.commit_locked(&mut guard);
    }

    pub fn prune_temp_address(&self, address: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = guard.mails.len();
        guard
            .mails
            .retain(|m| !(m.source == Source::Temp && m.temp_address.as_deref() == Some(address)));
        if guard.mails.len() != before {
            self.commit_locked(&mut guard);
        }
    }

    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *guard = CachedInbox {
            schema_version: CACHE_SCHEMA,
            ..Default::default()
        };
        if self.path.exists() {
            fs::remove_file(&self.path).map_err(|e| format!("无法清除本地缓存：{e}"))?;
        }
        Ok(())
    }
}
