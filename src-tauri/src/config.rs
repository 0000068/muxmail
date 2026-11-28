use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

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

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cloud {
    #[serde(flatten)]
    pub info: CloudInfo,
    pub token: String,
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

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mailbox {
    #[serde(flatten)]
    pub info: BoxInfo,
    pub jwt: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Temp {
    pub url: String,
    pub label: String,
    pub site_password: String,
    #[serde(flatten)]
    pub caps: Capabilities,
    pub mailboxes: Vec<Mailbox>,
}

impl Temp {
    pub fn mailbox(&self, address: &str) -> Result<&Mailbox, String> {
        self.mailboxes
            .iter()
            .find(|b| b.info.address == address)
            .ok_or_else(|| "未找到本地临时邮箱".into())
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub schema_version: u32,
    pub cloud_mail: Option<Cloud>,
    pub temp_mail: Option<Temp>,
    #[serde(flatten)]
    pub prefs: Preferences,
    // Prevent an in-flight request from restoring credentials after disconnect/reset.
    #[serde(skip)]
    pub cloud_epoch: u64,
    #[serde(skip)]
    pub temp_epoch: u64,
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
}

pub struct Store {
    path: PathBuf,
    config: Mutex<AppConfig>,
}

fn persist(path: &Path, config: &AppConfig) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(config)?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path) // Windows: replace existing file without unlinking the original first.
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
                    let mut cfg: AppConfig = serde_json::from_value(raw)?;
                    cfg.prefs.list_pane_width = cfg.prefs.list_pane_width.clamp(260, 460);
                    cfg.prefs.temp_poll_seconds = normalize_poll_seconds(cfg.prefs.temp_poll_seconds);
                    cfg
                } else if raw.get("schemaVersion").is_none() && raw.get("mail_url").is_some() {
                    let mut cfg = AppConfig::default();
                    cfg.prefs.close_to_tray = raw["close_to_tray"].as_bool().unwrap_or(true);
                    persist(&path, &cfg)?;
                    cfg
                } else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "不支持的配置版本",
                    ));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let cfg = AppConfig::default();
                persist(&path, &cfg)?;
                cfg
            }
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            config: Mutex::new(config),
        })
    }

    pub fn read(&self) -> AppConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update<T>(
        &self,
        edit: impl FnOnce(&mut AppConfig) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut current = self.config.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = current.clone();
        let value = edit(&mut next)?;
        persist(&self.path, &next).map_err(|e| format!("无法保存本地配置：{e}"))?;
        *current = next;
        Ok(value)
    }

    pub fn public(&self) -> PublicConfig {
        let cfg = self.read();
        PublicConfig {
            needs_onboarding: cfg.cloud_mail.is_none() && cfg.temp_mail.is_none(),
            cloud_mail: cfg.cloud_mail.map(|s| s.info),
            temp_mail: cfg.temp_mail.map(|s| PublicTemp {
                url: s.url,
                label: s.label,
                has_site_password: !s.site_password.is_empty(),
                caps: s.caps,
                mailboxes: s.mailboxes.into_iter().map(|b| b.info).collect(),
            }),
            prefs: cfg.prefs,
            config_path: self.path.display().to_string(),
        }
    }
}
