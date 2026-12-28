use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    process::Command,
    sync::{Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use minisign_verify::{PublicKey, Signature};
use reqwest::{redirect, Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tauri_plugin_window_state::AppHandleExt;
use url::Url;

use crate::geometry_flags;

const REPO_API_LATEST: &str = "https://api.github.com/repos/0000068/muxmail/releases/latest";
const RELEASES_URL: &str = "https://github.com/0000068/muxmail/releases";
const DOWNLOAD_PREFIX: &str = "/0000068/muxmail/releases/download/";
const MAX_INSTALLER_BYTES: u64 = 120 * 1024 * 1024;
const MAX_META_BYTES: usize = 1024 * 1024;
const STALE_UPDATE_DIR_AGE_SECS: u64 = 3600;
const ALLOWED_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

static LAST_CHECKED: OnceLock<Mutex<Option<ResolvedRelease>>> = OnceLock::new();

fn last_checked_slot() -> &'static Mutex<Option<ResolvedRelease>> {
    LAST_CHECKED.get_or_init(|| Mutex::new(None))
}

fn embedded_publisher_pubkey() -> Option<&'static str> {
    option_env!("MUXMAIL_UPDATE_PUBKEY")
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_name: String,
    pub notes: String,
    pub published_at: String,
    pub release_url: String,
    pub installer_name: Option<String>,
    pub installer_size: u64,
    pub verified_download_ready: bool,
    pub publisher_key_embedded: bool,
    pub signature_verified: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub downloaded: u64,
    pub total: u64,
    pub message: String,
}

#[derive(Deserialize)]
struct GhAsset {
    #[serde(default)]
    id: u64,
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Clone)]
struct ResolvedRelease {
    info: UpdateInfo,
    installer_asset_id: Option<u64>,
    installer_url: Option<String>,
    expected_sha256: Option<String>,
}

fn is_allowed_host(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .host_str()
            .is_some_and(|h| ALLOWED_HOSTS.iter().any(|allowed| h.eq_ignore_ascii_case(allowed)))
}

fn is_trusted_release_asset(raw: &str) -> bool {
    let Ok(u) = Url::parse(raw) else {
        return false;
    };
    u.scheme() == "https"
        && u.host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("github.com"))
        && u.path().starts_with(DOWNLOAD_PREFIX)
        && u.username().is_empty()
        && u.password().is_none()
}

fn is_exact_x64_setup_installer(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with("-setup.exe")
        && (lower.contains("_x64-") || lower.contains("-x64-") || lower.contains("x86_64"))
        && !lower.contains("arm64")
        && !lower.contains("x86-")
}

fn build_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("MuxMail/{}", env!("CARGO_PKG_VERSION")))
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() <= 5 && is_allowed_host(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| "无法初始化更新网络客户端".into())
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn parse_sha256_for(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        let name = name_raw.trim_start_matches('*');
        if name.eq_ignore_ascii_case(filename)
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn parse_pubkey(raw: &str) -> Option<PublicKey> {
    let trimmed = raw.trim();
    if let Ok(pk) = PublicKey::from_base64(trimmed) {
        return Some(pk);
    }
    if let Some(line) = trimmed
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
    {
        if let Ok(pk) = PublicKey::from_base64(line) {
            return Some(pk);
        }
    }
    if let Ok(decoded) = crate::dpapi::decode_b64_utf8(trimmed) {
        if let Some(line) = decoded
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        {
            if let Ok(pk) = PublicKey::from_base64(line) {
                return Some(pk);
            }
        }
    }
    None
}

fn parse_signature(raw: &str) -> Option<Signature> {
    let trimmed = raw.trim();
    if let Ok(sig) = Signature::decode(trimmed) {
        return Some(sig);
    }
    if let Ok(decoded) = crate::dpapi::decode_b64_utf8(trimmed) {
        if let Ok(sig) = Signature::decode(decoded.trim()) {
            return Some(sig);
        }
    }
    None
}

fn verify_publisher_sig(pubkey_b64: &str, sums_bytes: &[u8], sig_text: &str) -> bool {
    let Some(pk) = parse_pubkey(pubkey_b64) else {
        return false;
    };
    let Some(sig) = parse_signature(sig_text) else {
        return false;
    };
    pk.verify(sums_bytes, &sig, true).is_ok()
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

async fn read_limited_bytes(mut res: reqwest::Response, max: usize) -> Option<Vec<u8>> {
    if res
        .content_length()
        .is_some_and(|n| n > max as u64)
    {
        return None;
    }
    let mut out = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if out.len().saturating_add(chunk.len()) > max {
            return None;
        }
        out.extend_from_slice(&chunk);
    }
    Some(out)
}

fn cleanup_stale_update_dirs() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("MuxMail-update-") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let is_old = meta
            .modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age.as_secs() >= STALE_UPDATE_DIR_AGE_SECS);
        if is_old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

async fn resolve_latest() -> Result<ResolvedRelease, String> {
    let current = env!("CARGO_PKG_VERSION").to_owned();
    let pubkey = embedded_publisher_pubkey();
    let client = build_client(20)?;
    let res = client
        .get(REPO_API_LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "连接 GitHub Releases 失败，请检查网络或代理".to_string())?;

    if res.status() == StatusCode::NOT_FOUND {
        return Ok(ResolvedRelease {
            info: UpdateInfo {
                current_version: current.clone(),
                latest_version: current,
                has_update: false,
                release_name: "当前已是最新版本".into(),
                notes: String::new(),
                published_at: String::new(),
                release_url: RELEASES_URL.into(),
                installer_name: None,
                installer_size: 0,
                verified_download_ready: false,
                publisher_key_embedded: pubkey.is_some(),
                signature_verified: false,
            },
            installer_asset_id: None,
            installer_url: None,
            expected_sha256: None,
        });
    }

    if !res.status().is_success() {
        return Err(format!("检查更新失败（HTTP {}）", res.status()));
    }

    let release: GhRelease = res
        .json()
        .await
        .map_err(|_| "解析 GitHub Release 元数据失败".to_string())?;

    let latest = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    let has_update = is_newer(&latest, &current);

    // Strictly bind exact Windows x64 NSIS setup installer — no loose `.exe` fallback.
    let installer = release
        .assets
        .iter()
        .find(|a| is_exact_x64_setup_installer(&a.name) && is_trusted_release_asset(&a.browser_download_url));

    let sums_asset = release.assets.iter().find(|a| {
        a.name.eq_ignore_ascii_case("SHA256SUMS.txt")
            && is_trusted_release_asset(&a.browser_download_url)
    });

    let sig_asset = release.assets.iter().find(|a| {
        (a.name.eq_ignore_ascii_case("SHA256SUMS.txt.sig")
            || a.name.eq_ignore_ascii_case("SHA256SUMS.txt.minisig"))
            && is_trusted_release_asset(&a.browser_download_url)
    });

    let mut expected_sha256 = None;
    let mut signature_verified = false;
    if has_update {
        if let (Some(inst), Some(sums)) = (installer, sums_asset) {
            if let Ok(resp) = client.get(&sums.browser_download_url).send().await {
                if resp.status().is_success() {
                    if let Some(sums_bytes) = read_limited_bytes(resp, MAX_META_BYTES).await {
                        if let Ok(text) = std::str::from_utf8(&sums_bytes) {
                            expected_sha256 = parse_sha256_for(text, &inst.name);
                        }
                        if let (Some(pk), Some(sig_a)) = (pubkey, sig_asset) {
                            if let Ok(sresp) = client.get(&sig_a.browser_download_url).send().await
                            {
                                if sresp.status().is_success() {
                                    if let Some(sig_bytes) =
                                        read_limited_bytes(sresp, MAX_META_BYTES).await
                                    {
                                        if let Ok(sig_text) = std::str::from_utf8(&sig_bytes) {
                                            signature_verified =
                                                verify_publisher_sig(pk, &sums_bytes, sig_text);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let sig_gate_ok = pubkey.is_none() || signature_verified;
    let verified_download_ready =
        installer.is_some() && expected_sha256.is_some() && sig_gate_ok;

    let release_url = if release.html_url.starts_with("https://github.com/0000068/muxmail/") {
        release.html_url
    } else {
        RELEASES_URL.into()
    };

    Ok(ResolvedRelease {
        info: UpdateInfo {
            current_version: current,
            latest_version: if latest.is_empty() {
                release.tag_name.clone()
            } else {
                latest
            },
            has_update,
            release_name: if release.name.trim().is_empty() {
                release.tag_name
            } else {
                release.name
            },
            notes: release.body.chars().take(2400).collect(),
            published_at: release.published_at,
            release_url,
            installer_name: installer.map(|a| a.name.clone()),
            installer_size: installer.map(|a| a.size).unwrap_or(0),
            verified_download_ready,
            publisher_key_embedded: pubkey.is_some(),
            signature_verified,
        },
        installer_asset_id: installer.map(|a| a.id),
        installer_url: installer.map(|a| a.browser_download_url.clone()),
        expected_sha256,
    })
}

pub async fn check() -> Result<UpdateInfo, String> {
    cleanup_stale_update_dirs();
    let resolved = resolve_latest().await?;
    let info = resolved.info.clone();
    *last_checked_slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(resolved);
    Ok(info)
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    downloaded: u64,
    total: u64,
    message: impl Into<String>,
) {
    let _ = app.emit(
        "update:progress",
        UpdateProgress {
            stage: stage.into(),
            downloaded,
            total,
            message: message.into(),
        },
    );
}

pub async fn download_and_install(app: &AppHandle) -> Result<(), String> {
    // Strictly install the exact release snapshot the user checked and confirmed — never re-resolve a moving `latest`.
    let resolved = last_checked_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "请先点击「检查更新」确认要安装的版本".to_string())?;

    if !resolved.info.has_update {
        return Err("当前已是最新版本".into());
    }
    if resolved.info.publisher_key_embedded && !resolved.info.signature_verified {
        return Err(
            "独立发布者签名验证未通过或缺少签名文件，已拒绝启动安装程序，请前往 GitHub Release 手动核验".into(),
        );
    }
    let Some(url) = resolved.installer_url else {
        return Err("该版本未提供 Windows x64 安装程序，请前往 Release 页面手动下载".into());
    };
    let Some(filename) = resolved.info.installer_name else {
        return Err("未找到有效安装文件名".into());
    };
    let Some(expected_hash) = resolved.expected_sha256 else {
        return Err(
            "该版本缺少 SHA256SUMS.txt 校验文件，为确保安全请前往 GitHub Release 页面手动下载"
                .into(),
        );
    };
    let _asset_id = resolved
        .installer_asset_id
        .ok_or_else(|| "缺少安装资产标识，请重新检查更新".to_string())?;

    if filename.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || !is_exact_x64_setup_installer(&filename)
    {
        return Err("安装包文件名不符合 x64 安装包规范，已终止更新".into());
    }

    emit_progress(
        app,
        "downloading",
        0,
        resolved.info.installer_size,
        format!("正在下载 v{} 安装包…", resolved.info.latest_version),
    );

    let client = build_client(300)?;
    let mut res = client
        .get(&url)
        .send()
        .await
        .map_err(|_| "下载更新安装包失败，请检查网络或稍后重试".to_string())?;
    if !res.status().is_success() {
        return Err(format!("下载更新失败（HTTP {}）", res.status()));
    }

    let total = res.content_length().unwrap_or(resolved.info.installer_size);
    if total > MAX_INSTALLER_BYTES {
        return Err("安装包体积超出安全上限，已中止下载".into());
    }

    // Clean up old installer temp dirs from prior completed updates before staging a new one.
    cleanup_stale_update_dirs();
    // Create a unique per-attempt temp directory and exclusive new file to eliminate shared-path races.
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("MuxMail-update-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建临时更新目录：{e}"))?;
    let dest = dir.join(&filename);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|e| format!("无法独占创建安装包文件：{e}"))?;

    let mut downloaded: u64 = 0;
    let mut last_reported: u64 = 0;

    let download_result: Result<(), String> = async {
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|_| "安装包下载中断，请重试".to_string())?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_INSTALLER_BYTES {
                return Err("安装包体积超出安全上限，已中止下载".into());
            }
            file.write_all(&chunk)
                .map_err(|e| format!("写入安装包失败：{e}"))?;
            if downloaded.saturating_sub(last_reported) >= 65_536 || downloaded == total {
                last_reported = downloaded;
                emit_progress(app, "downloading", downloaded, total, "正在下载安装包…");
            }
        }
        file.sync_all()
            .map_err(|e| format!("刷新安装包失败：{e}"))?;
        Ok(())
    }
    .await;
    drop(file);

    if let Err(err) = download_result {
        let _ = fs::remove_dir_all(&dir);
        emit_progress(app, "error", downloaded, total, err.clone());
        return Err(err);
    }

    emit_progress(
        app,
        "verifying",
        downloaded,
        total,
        if resolved.info.signature_verified {
            "发布者签名已验证，正在锁定文件并校验 SHA-256…"
        } else {
            "正在锁定文件并校验磁盘 SHA-256 完整性…"
        },
    );

    // Reopen read-only with FILE_SHARE_READ only (forbidding concurrent write or delete)
    // and compute SHA-256 directly over the exact on-disk file kept locked until spawn().
    #[cfg(windows)]
    let mut locked_file = {
        use std::os::windows::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .share_mode(0x0000_0001)
            .open(&dest)
            .map_err(|e| {
                let _ = fs::remove_dir_all(&dir);
                format!("无法锁定待校验安装包：{e}")
            })?
    };
    #[cfg(not(windows))]
    let mut locked_file = fs::File::open(&dest).map_err(|e| {
        let _ = fs::remove_dir_all(&dir);
        format!("无法读取待校验安装包：{e}")
    })?;

    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = locked_file.read(&mut buf).map_err(|e| {
            let _ = fs::remove_dir_all(&dir);
            format!("读取待校验安装包失败：{e}")
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let actual_hash = hex_encode(&hasher.finalize());
    if actual_hash != expected_hash {
        drop(locked_file);
        let _ = fs::remove_dir_all(&dir);
        let msg = "SHA-256 完整性校验失败，已删除损坏文件";
        emit_progress(app, "error", downloaded, total, msg);
        return Err(msg.into());
    }

    emit_progress(
        app,
        "launching",
        downloaded,
        total,
        "校验通过，正在无损更新并自动重启…",
    );
    let _ = app.save_window_state(geometry_flags());
    let spawn_res = Command::new(&dest).args(["/P", "/UPDATE", "/R"]).spawn();
    // Release read-lock handle only AFTER process creation succeeds (or fails).
    drop(locked_file);
    spawn_res.map_err(|e| format!("无法启动更新安装程序：{e}"))?;

    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        is_allowed_host, is_exact_x64_setup_installer, is_newer, is_trusted_release_asset,
        parse_semver, parse_sha256_for,
    };
    use url::Url;

    #[test]
    fn compares_semver_versions_and_validates_assets() {
        assert_eq!(parse_semver("v1.10.2"), Some((1, 10, 2)));
        assert_eq!(parse_semver("2.0"), Some((2, 0, 0)));
        assert!(is_newer("v1.10.2", "1.10.1"));
        assert!(!is_newer("v1.10.1", "1.10.1"));
        assert!(!is_newer("v1.9.9", "1.10.1"));

        assert!(is_exact_x64_setup_installer("MuxMail_1.10.2_x64-setup.exe"));
        assert!(!is_exact_x64_setup_installer("MuxMail_1.10.2_arm64-setup.exe"));
        assert!(!is_exact_x64_setup_installer("MuxMail_1.10.2_x64_en-US.msi"));
        assert!(!is_exact_x64_setup_installer("random.exe"));

        assert!(is_trusted_release_asset(
            "https://github.com/0000068/muxmail/releases/download/v1.10.2/SHA256SUMS.txt"
        ));
        assert!(!is_trusted_release_asset(
            "https://github.com/evil/muxmail/releases/download/v1.10.2/SHA256SUMS.txt"
        ));
        assert!(is_allowed_host(
            &Url::parse("https://release-assets.githubusercontent.com/file").unwrap()
        ));
        assert!(!is_allowed_host(
            &Url::parse("https://evil.example.com/file").unwrap()
        ));

        let hash = "a".repeat(64);
        let sums = format!("{hash}  *MuxMail_1.10.2_x64-setup.exe\n");
        assert_eq!(
            parse_sha256_for(&sums, "MuxMail_1.10.2_x64-setup.exe"),
            Some(hash)
        );
        assert_eq!(parse_sha256_for(&sums, "other.exe"), None);
    }
}
