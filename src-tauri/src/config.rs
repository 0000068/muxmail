use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

use crate::dpapi;

pub fn normalize_poll_seconds(seconds: u32) -> u32 {
    match seconds {
        0 => 0,
        1..=20 => 15,
        21..=45 => 30,
        _ => 60,
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub theme: Theme,
    pub close_to_tray: bool,
    pub block_remote_images: bool,
    pub list_pane_width: u32,
    pub dnd: bool,
    pub global_shortcut_enabled: bool,
    pub autostart: bool,
    pub temp_poll_seconds: u32,
    pub show_notification_details: bool,
    pub temp_session_only_cache: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            close_to_tray: true,
            block_remote_images: true,
            list_pane_width: 320,
            dnd: false,
            global_shortcut_enabled: true,
            autostart: false,
            temp_poll_seconds: 30,
            show_notification_details: false,
            temp_session_only_cache: true,
        }
    }
}

/// Explicit on-disk secret representation.
/// - New format: `{ "v": 2, "dpapi": "<base64>" }` (never collides with plaintext strings starting with `dpapi:`)
/// - Backward compatible when reading legacy `v1.7.0` plaintext strings and `v1.7.1` `"dpapi:<b64>"` strings.
#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
enum DiskSecret {
    Envelope { v: u8, dpapi: String },
    LegacyString(String),
}

/// Runtime credential wrapper that caches its encrypted on-disk blob so preference-only
/// updates (`theme`, `list_pane_width`, `dnd`) NEVER re-encrypt unchanged secrets, and
/// gracefully records decrypt failure per connection instead of blocking app startup.
#[derive(Clone, Default)]
pub struct SecretField {
    plain: String,
    disk_cipher: Option<String>,
    decrypt_error: Option<String>,
}

impl SecretField {
    pub fn from_plain(plain: String) -> Self {
        Self {
            plain,
            disk_cipher: None,
            decrypt_error: None,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.plain
    }

    pub fn is_empty(&self) -> bool {
        self.plain.is_empty()
    }

    pub fn has_decrypt_error(&self) -> bool {
        self.decrypt_error.is_some()
    }

    pub fn decrypt_error(&self) -> Option<&str> {
        self.decrypt_error.as_deref()
    }

    fn from_disk(raw: DiskSecret) -> (Self, bool) {
        match raw {
            DiskSecret::Envelope { v: 2, dpapi } => {
                if dpapi.is_empty() {
                    return (Self::default(), false);
                }
                match dpapi::unprotect_b64(&dpapi) {
                    Ok(plain) => (
                        Self {
                            plain,
                            disk_cipher: Some(dpapi),
                            decrypt_error: None,
                        },
                        false,
                    ),
                    Err(err) => (
                        Self {
                            plain: String::new(),
                            disk_cipher: Some(dpapi),
                            decrypt_error: Some(err),
                        },
                        false,
                    ),
                }
            }
            DiskSecret::Envelope { dpapi, .. } => (
                Self {
                    plain: String::new(),
                    disk_cipher: Some(dpapi),
                    decrypt_error: Some("不支持的加密凭证格式版本，请重新连接".into()),
                },
                false,
            ),
            DiskSecret::LegacyString(s) => {
                if s.is_empty() {
                    return (Self::default(), false);
                }
                if let Some(b64) = dpapi::strip_legacy_prefix(&s) {
                    match dpapi::unprotect_b64(b64) {
                        Ok(plain) => (
                            Self {
                                plain,
                                disk_cipher: Some(b64.to_owned()),
                                decrypt_error: None,
                            },
                            true,
                        ),
                        Err(err) => (
                            Self {
                                plain: String::new(),
                                disk_cipher: Some(b64.to_owned()),
                                decrypt_error: Some(err),
                            },
                            false,
                        ),
                    }
                } else {
                    (
                        Self {
                            plain: s,
                            disk_cipher: None,
                            decrypt_error: None,
                        },
                        dpapi::is_supported(),
                    )
                }
            }
        }
    }

    fn to_disk_and_cache(&mut self) -> io::Result<DiskSecret> {
        // Preserve untouched encrypted blob when decrypt failed OR when secret is unchanged.
        if let Some(cipher) = &self.disk_cipher {
            return Ok(DiskSecret::Envelope {
                v: 2,
                dpapi: cipher.clone(),
            });
        }
        if self.plain.is_empty() {
            return Ok(DiskSecret::LegacyString(String::new()));
        }
        if dpapi::is_supported() {
            let cipher = dpapi::protect_plaintext(&self.plain)
                .map_err(io::Error::other)?;
            self.disk_cipher = Some(cipher.clone());
            Ok(DiskSecret::Envelope { v: 2, dpapi: cipher })
        } else {
            Ok(DiskSecret::LegacyString(self.plain.clone()))
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudInfo {
    pub url: String,
    pub label: String,
    pub email: String,
}

#[derive(Clone)]
pub struct Cloud {
    pub info: CloudInfo,
    pub token_field: SecretField,
}

impl Cloud {
    pub fn token(&self) -> &str {
        self.token_field.as_str()
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Capabilities {
    pub domains: Vec<String>,
    pub default_domains: Vec<String>,
    pub random_subdomain_domains: Vec<String>,
    pub enable_user_create_email: bool,
    pub enable_user_delete_email: bool,
    pub enable_mail_read_status: bool,
    pub enable_send_mail: bool,
    pub disable_custom_address_name: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxInfo {
    pub address: String,
    pub created_at: u64,
    pub send_balance: i64,
    pub invalid: bool,
}

#[derive(Clone)]
pub struct Mailbox {
    pub info: BoxInfo,
    pub jwt_field: SecretField,
}

impl Mailbox {
    pub fn jwt(&self) -> &str {
        self.jwt_field.as_str()
    }
}

#[derive(Clone)]
pub struct Temp {
    pub url: String,
    pub label: String,
    pub site_password_field: SecretField,
    pub caps: Capabilities,
    pub mailboxes: Vec<Mailbox>,
}

impl Temp {
    pub fn site_password(&self) -> &str {
        self.site_password_field.as_str()
    }

    pub fn mailbox(&self, address: &str) -> Result<&Mailbox, String> {
        self.mailboxes
            .iter()
            .find(|b| b.info.address == address)
            .ok_or_else(|| "未找到本地临时邮箱".into())
    }
}

#[derive(Clone)]
pub struct AppConfig {
    pub schema_version: u32,
    pub cloud_mail: Option<Cloud>,
    pub temp_mail: Option<Temp>,
    pub prefs: Preferences,
    pub cloud_epoch: u64,
    pub temp_epoch: u64,
}

impl AppConfig {
    pub fn cloud_owner(&self) -> Option<String> {
        self.cloud_mail.as_ref().map(|c| {
            format!(
                "{}|{}",
                c.info.url.trim().to_ascii_lowercase(),
                c.info.email.trim().to_ascii_lowercase()
            )
        })
    }

    pub fn temp_owner(&self) -> Option<String> {
        self.temp_mail
            .as_ref()
            .map(|t| t.url.trim().to_ascii_lowercase())
    }

    pub fn verify_source(
        &self,
        source: crate::adapters::Source,
        expected_owner: Option<&str>,
        expected_epoch: Option<u64>,
    ) -> Result<(), String> {
        let (cur_owner, cur_epoch) = match source {
            crate::adapters::Source::Cloud => (self.cloud_owner(), self.cloud_epoch),
            crate::adapters::Source::Temp => (self.temp_owner(), self.temp_epoch),
        };
        if let Some(epoch) = expected_epoch {
            if epoch != cur_epoch {
                return Err("连接已变更，请重试".into());
            }
        }
        if let Some(owner) = expected_owner.map(str::trim).filter(|s| !s.is_empty()) {
            let expected_norm = owner.to_ascii_lowercase();
            if cur_owner.as_deref() != Some(expected_norm.as_str()) {
                return Err("当前邮局账号已变更，操作已取消".into());
            }
        }
        Ok(())
    }

    pub fn has_any_decrypt_error(&self) -> bool {
        self.cloud_mail
            .as_ref()
            .is_some_and(|c| c.token_field.has_decrypt_error())
            || self.temp_mail.as_ref().is_some_and(|t| {
                t.site_password_field.has_decrypt_error()
                    || t.mailboxes.iter().any(|b| b.jwt_field.has_decrypt_error())
            })
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: 2,
            cloud_mail: None,
            temp_mail: None,
            prefs: Preferences::default(),
            cloud_epoch: 0,
            temp_epoch: 0,
        }
    }
}

// --- Explicit On-Disk Serde Models ---

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskCloud {
    #[serde(flatten)]
    info: CloudInfo,
    token: DiskSecret,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskMailbox {
    #[serde(flatten)]
    info: BoxInfo,
    jwt: DiskSecret,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskTemp {
    url: String,
    label: String,
    site_password: DiskSecret,
    #[serde(flatten)]
    caps: Capabilities,
    mailboxes: Vec<DiskMailbox>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiskConfig {
    schema_version: u32,
    cloud_mail: Option<DiskCloud>,
    temp_mail: Option<DiskTemp>,
    #[serde(flatten)]
    prefs: Preferences,
}

impl DiskConfig {
    fn into_runtime(self) -> (AppConfig, bool) {
        let mut needs_migration = false;
        let cloud_mail = self.cloud_mail.map(|c| {
            let (token_field, mig) = SecretField::from_disk(c.token);
            needs_migration |= mig;
            Cloud {
                info: c.info,
                token_field,
            }
        });
        let temp_mail = self.temp_mail.map(|t| {
            let (site_password_field, mig_pw) = SecretField::from_disk(t.site_password);
            needs_migration |= mig_pw;
            let mailboxes = t
                .mailboxes
                .into_iter()
                .map(|mut b| {
                    let (jwt_field, mig_jwt) = SecretField::from_disk(b.jwt);
                    needs_migration |= mig_jwt;
                    if jwt_field.has_decrypt_error() {
                        b.info.invalid = true;
                    }
                    Mailbox {
                        info: b.info,
                        jwt_field,
                    }
                })
                .collect();
            Temp {
                url: t.url,
                label: t.label,
                site_password_field,
                caps: t.caps,
                mailboxes,
            }
        });
        let mut prefs = self.prefs;
        prefs.list_pane_width = prefs.list_pane_width.clamp(260, 460);
        prefs.temp_poll_seconds = normalize_poll_seconds(prefs.temp_poll_seconds);
        (
            AppConfig {
                schema_version: 2,
                cloud_mail,
                temp_mail,
                prefs,
                cloud_epoch: 0,
                temp_epoch: 0,
            },
            needs_migration,
        )
    }

    fn from_runtime(cfg: &mut AppConfig) -> io::Result<Self> {
        let cloud_mail = match &mut cfg.cloud_mail {
            Some(c) => Some(DiskCloud {
                info: c.info.clone(),
                token: c.token_field.to_disk_and_cache()?,
            }),
            None => None,
        };
        let temp_mail = match &mut cfg.temp_mail {
            Some(t) => {
                let site_password = t.site_password_field.to_disk_and_cache()?;
                let mut mailboxes = Vec::with_capacity(t.mailboxes.len());
                for b in &mut t.mailboxes {
                    mailboxes.push(DiskMailbox {
                        info: b.info.clone(),
                        jwt: b.jwt_field.to_disk_and_cache()?,
                    });
                }
                Some(DiskTemp {
                    url: t.url.clone(),
                    label: t.label.clone(),
                    site_password,
                    caps: t.caps.clone(),
                    mailboxes,
                })
            }
            None => None,
        };
        Ok(Self {
            schema_version: 2,
            cloud_mail,
            temp_mail,
            prefs: cfg.prefs.clone(),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicTemp {
    url: String,
    label: String,
    has_site_password: bool,
    #[serde(flatten)]
    caps: Capabilities,
    mailboxes: Vec<BoxInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicConfig {
    cloud_mail: Option<CloudInfo>,
    temp_mail: Option<PublicTemp>,
    #[serde(flatten)]
    prefs: Preferences,
    config_path: String,
    needs_onboarding: bool,
    secrets_protected: bool,
    cloud_decrypt_error: Option<String>,
    temp_decrypt_error: Option<String>,
    startup_error: Option<String>,
    cloud_epoch: u64,
    temp_epoch: u64,
}

pub struct Store {
    path: PathBuf,
    config: Mutex<AppConfig>,
    startup_error: Mutex<Option<String>>,
}

fn persist(path: &Path, config: &mut AppConfig) -> io::Result<()> {
    let on_disk = DiskConfig::from_runtime(config)?;
    let bytes = serde_json::to_vec_pretty(&on_disk)?;
    let tmp = path.with_extension("tmp");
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
    result
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let path = dir.join("config.json");
        let config = match fs::read(&path) {
            Ok(bytes) => {
                let raw: serde_json::Value = serde_json::from_slice(&bytes)?;
                if raw["schemaVersion"] == 2 {
                    let disk: DiskConfig = serde_json::from_value(raw)?;
                    let (mut cfg, needs_migration) = disk.into_runtime();
                    // Only auto-migrate when every credential decrypted cleanly; if any
                    // field failed DPAPI decrypt, leave the original file untouched on disk.
                    if needs_migration && !cfg.has_any_decrypt_error() {
                        persist(&path, &mut cfg)?;
                    }
                    cfg
                } else if raw.get("schemaVersion").is_none() && raw.get("mail_url").is_some() {
                    let mut cfg = AppConfig::default();
                    cfg.prefs.close_to_tray = raw["close_to_tray"].as_bool().unwrap_or(true);
                    persist(&path, &mut cfg)?;
                    cfg
                } else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "不支持的配置版本",
                    ));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut cfg = AppConfig::default();
                persist(&path, &mut cfg)?;
                cfg
            }
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            config: Mutex::new(config),
            startup_error: Mutex::new(None),
        })
    }

    /// Opens config.json safely at desktop startup: if the file is corrupted or from an
    /// unsupported version, enters read-only recovery mode instead of panicking or silently
    /// overwriting the original file.
    pub fn open_recovering(dir: PathBuf) -> Self {
        let path = dir.join("config.json");
        match Self::open(dir) {
            Ok(store) => store,
            Err(err) => Self {
                path,
                config: Mutex::new(AppConfig::default()),
                startup_error: Mutex::new(Some(format!(
                    "本地配置文件无法读取（{err}），已进入只读保护模式且未覆盖原文件，请修复配置或清空本地数据"
                ))),
            },
        }
    }

    pub fn read(&self) -> AppConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Runs `f` while holding the store lock so cache writes / epoch checks cannot race
    /// with concurrent account switches, disconnects, or `clear_all_local_data`.
    pub fn with_lock<T>(&self, f: impl FnOnce(&AppConfig) -> T) -> T {
        let guard = self.config.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    pub fn update<T>(
        &self,
        edit: impl FnOnce(&mut AppConfig) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut current = self.config.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(err) = self
            .startup_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            return Err(format!("配置处于只读保护模式：{err}"));
        }
        let mut next = current.clone();
        let value = edit(&mut next)?;
        persist(&self.path, &mut next).map_err(|e| format!("无法保存本地配置：{e}"))?;
        *current = next;
        Ok(value)
    }

    /// Explicit full reset used by `clear_all_local_data`; clears any read-only startup error
    /// after persisting a fresh config file.
    pub fn reset_all(
        &self,
        edit: impl FnOnce(&mut AppConfig) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut current = self.config.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = current.clone();
        edit(&mut next)?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("无法创建配置目录：{e}"))?;
        }
        persist(&self.path, &mut next).map_err(|e| format!("无法保存本地配置：{e}"))?;
        *current = next;
        *self
            .startup_error
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }

    pub fn public(&self) -> PublicConfig {
        let cfg = self.read();
        let cloud_decrypt_error = cfg
            .cloud_mail
            .as_ref()
            .and_then(|c| c.token_field.decrypt_error().map(str::to_owned));
        let temp_decrypt_error = cfg.temp_mail.as_ref().and_then(|t| {
            t.site_password_field
                .decrypt_error()
                .map(str::to_owned)
                .or_else(|| {
                    let bad = t
                        .mailboxes
                        .iter()
                        .filter(|b| b.jwt_field.has_decrypt_error())
                        .count();
                    if bad > 0 {
                        Some(format!(
                            "有 {bad} 个本地临时邮箱凭证无法用当前 Windows 用户解密，请重新导入或本机移除"
                        ))
                    } else {
                        None
                    }
                })
        });
        let startup_error = self
            .startup_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        PublicConfig {
            needs_onboarding: cfg.cloud_mail.is_none() && cfg.temp_mail.is_none(),
            cloud_mail: cfg.cloud_mail.map(|c| c.info),
            temp_mail: cfg.temp_mail.map(|t| PublicTemp {
                url: t.url,
                label: t.label,
                has_site_password: !t.site_password_field.is_empty()
                    || t.site_password_field.has_decrypt_error(),
                caps: t.caps,
                mailboxes: t.mailboxes.into_iter().map(|b| b.info).collect(),
            }),
            prefs: cfg.prefs,
            config_path: self.path.display().to_string(),
            secrets_protected: dpapi::is_supported(),
            cloud_decrypt_error,
            temp_decrypt_error,
            startup_error,
            cloud_epoch: cfg.cloud_epoch,
            temp_epoch: cfg.temp_epoch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_poll_seconds, AppConfig, Cloud, CloudInfo, SecretField, Temp};
    use crate::adapters::Source;

    #[test]
    fn normalizes_poll_intervals() {
        assert_eq!(normalize_poll_seconds(0), 0);
        assert_eq!(normalize_poll_seconds(10), 15);
        assert_eq!(normalize_poll_seconds(30), 30);
        assert_eq!(normalize_poll_seconds(90), 60);
    }

    #[test]
    fn verifies_source_owner_and_epoch() {
        let cfg = AppConfig {
            cloud_epoch: 3,
            cloud_mail: Some(Cloud {
                info: CloudInfo {
                    url: "https://Mail.Example.com".into(),
                    label: "Main".into(),
                    email: "Owner@Example.com".into(),
                },
                token_field: SecretField::from_plain("tok".into()),
            }),
            temp_epoch: 2,
            temp_mail: Some(Temp {
                url: "https://Temp.Example.org".into(),
                label: "Temp".into(),
                site_password_field: SecretField::from_plain(String::new()),
                caps: Default::default(),
                mailboxes: Vec::new(),
            }),
            ..Default::default()
        };

        assert!(cfg
            .verify_source(
                Source::Cloud,
                Some("https://mail.example.com|owner@example.com"),
                Some(3),
            )
            .is_ok());
        assert!(cfg
            .verify_source(
                Source::Cloud,
                Some("https://mail.example.com|other@example.com"),
                Some(3),
            )
            .is_err());
        assert!(cfg
            .verify_source(
                Source::Cloud,
                Some("https://mail.example.com|owner@example.com"),
                Some(2),
            )
            .is_err());
        assert!(cfg
            .verify_source(Source::Temp, Some("https://temp.example.org"), Some(2))
            .is_ok());
        assert!(cfg
            .verify_source(Source::Temp, Some("https://other.example.org"), Some(2))
            .is_err());
    }

    #[test]
    fn open_recovering_preserves_corrupt_config_until_explicit_reset() {
        let dir = std::env::temp_dir().join(format!(
            "muxmail-config-recover-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        std::fs::write(&cfg_path, "{broken json").unwrap();

        let store = super::Store::open_recovering(dir.clone());
        let pub_cfg = store.public();
        assert!(pub_cfg.startup_error.is_some());
        assert!(store.update(|_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(&cfg_path).unwrap(), "{broken json");

        store
            .reset_all(|s| {
                *s = AppConfig::default();
                Ok(())
            })
            .unwrap();
        assert!(store.public().startup_error.is_none());
        assert!(store.update(|_| Ok(())).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
