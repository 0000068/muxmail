use std::{error::Error, fs, io::ErrorKind};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use url::Url;

const DEFAULT_MAIL: &str = "https://mail.0000068.xyz";
const DEFAULT_TEMP: &str = "https://temp.0000068.xyz";

pub struct Config {
    pub mail_url: Url,
    pub temp_url: Url,
    pub close_to_tray: bool,
}

fn https_url(value: &Value, fallback: &str) -> Url {
    value
        .as_str()
        .and_then(|raw| {
            let authority = raw.strip_prefix("https://")?.split(['/', '?', '#']).next()?;
            if authority.is_empty()
                || authority.contains('@')
                || raw.contains('\\')
                || raw.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return None;
            }
            Url::parse(raw)
                .ok()
                .filter(|url| url.scheme() == "https" && url.has_host())
        })
        .unwrap_or_else(|| Url::parse(fallback).expect("valid built-in HTTPS URL"))
}

pub fn load(app: &AppHandle) -> Result<Config, Box<dyn Error>> {
    let dir = app.path().app_config_dir()?;
    let path = dir.join("config.json");
    let value: Value = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let defaults = json!({
                "mail_url": DEFAULT_MAIL,
                "temp_url": DEFAULT_TEMP,
                "close_to_tray": true
            });
            fs::create_dir_all(dir)?;
            fs::write(path, serde_json::to_vec_pretty(&defaults)?)?;
            defaults
        }
        Err(error) => return Err(error.into()),
    };
    Ok(Config {
        mail_url: https_url(&value["mail_url"], DEFAULT_MAIL),
        temp_url: https_url(&value["temp_url"], DEFAULT_TEMP),
        close_to_tray: value["close_to_tray"].as_bool().unwrap_or(true),
    })
}
