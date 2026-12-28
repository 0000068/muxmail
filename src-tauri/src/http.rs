use reqwest::{redirect, Client, Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

pub fn normalize_https_origin(raw: &str) -> Result<Url, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("请输入邮局实例域名或 HTTPS 地址".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") {
        return Err("出于安全考虑，仅支持 HTTPS 加密实例地址".into());
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let u = Url::parse(&candidate).map_err(|_| "请输入有效的邮局域名（例如 mail.example.com）")?;
    if u.scheme() != "https"
        || !u.has_host()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.path() != "/"
        || u.query().is_some()
        || u.fragment().is_some()
        || candidate.contains(['\\', '@'])
        || candidate.chars().any(|c| c.is_control() || c.is_whitespace())
        || !candidate.to_ascii_lowercase().starts_with("https://")
        || candidate[8..].contains('/')
    {
        return Err("实例地址只能包含域名和可选端口（例如 https://mail.example.com）".into());
    }
    Ok(u)
}

fn same_origin(a: &Url, b: &Url) -> bool {
    b.scheme() == "https"
        && a.origin() == b.origin()
        && b.username().is_empty()
        && b.password().is_none()
}

pub fn build_allowed_url(base: &str, path: &str) -> Result<Url, String> {
    let origin = normalize_https_origin(base)?;
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return Err("已阻止非站内请求".into());
    }
    let url = origin.join(path).map_err(|_| "无效的站内路径")?;
    if !same_origin(&origin, &url) {
        return Err("已阻止跨源请求".into());
    }
    Ok(url)
}

pub fn build_allowed_wss_url(base: &str, path: &str) -> Result<(Url, String), String> {
    let origin = normalize_https_origin(base)?;
    let mut url = build_allowed_url(base, path)?;
    url.set_scheme("wss")
        .map_err(|_| "无法构造安全的 WebSocket 地址")?;
    if url.host_str() != origin.host_str()
        || url.port_or_known_default() != origin.port_or_known_default()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("已阻止跨源 WebSocket 连接".into());
    }
    Ok((url, origin.origin().ascii_serialization()))
}

/// Parses RFC 9110 `Retry-After` header: either integer delta-seconds or IMF-fixdate HTTP-date
/// (e.g. `Wed, 02 Dec 2026 05:30:00 GMT`).
pub fn parse_retry_after_header(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if let Ok(secs) = trimmed.parse::<u64>() {
        return Some(secs.clamp(5, 300));
    }
    let epoch_secs = parse_imf_fixdate_epoch(trimmed)?;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let delta = epoch_secs.saturating_sub(now_secs);
    Some(delta.clamp(5, 300))
}

fn parse_imf_fixdate_epoch(raw: &str) -> Option<u64> {
    // Format: "Wed, 02 Dec 2026 05:30:00 GMT"
    let after_comma = raw.split_once(',').map(|(_, rhs)| rhs).unwrap_or(raw).trim();
    let mut parts = after_comma.split_whitespace();
    let day: u64 = parts.next()?.parse().ok()?;
    let mon_str = parts.next()?;
    let year: i64 = parts.next()?.parse().ok()?;
    let hms = parts.next()?;
    let tz = parts.next()?;
    if !tz.eq_ignore_ascii_case("GMT") && !tz.eq_ignore_ascii_case("UTC") {
        return None;
    }
    let month: u64 = match mon_str.to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };
    let mut tparts = hms.split(':');
    let hour: u64 = tparts.next()?.parse().ok()?;
    let min: u64 = tparts.next()?.parse().ok()?;
    let sec: u64 = tparts.next()?.parse().ok()?;
    if !(1970..=9999).contains(&year) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=max_day).contains(&day) {
        return None;
    }
    // Howard Hinnant civil-from-days inverse algorithm (days since 1970-01-01).
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era.checked_mul(146_097)?.checked_add(doe as i64)?.checked_sub(719_468)?;
    if days < 0 {
        return None;
    }
    (days as u64)
        .checked_mul(86_400)?
        .checked_add(hour * 3600 + min * 60 + sec)
}

#[derive(Clone, Copy)]
pub enum RateSlot {
    Cloud,
    Temp,
}

#[derive(Default)]
struct RateGates {
    cloud_until: Option<Instant>,
    temp_until: Option<Instant>,
}

pub enum Auth<'a> {
    Cloud(Option<&'a str>),
    Temp(&'a str, Option<&'a str>),
}

#[derive(Clone)]
pub struct Http {
    client: Client,
    gates: Arc<Mutex<RateGates>>,
}

impl Http {
    pub fn new() -> reqwest::Result<Self> {
        Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .redirect(redirect::Policy::custom(|attempt| {
                if attempt.previous().len() <= 3
                    && attempt
                        .previous()
                        .first()
                        .is_some_and(|first| same_origin(first, attempt.url()))
                {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .map(|client| Self {
                client,
                gates: Arc::new(Mutex::new(RateGates::default())),
            })
    }

    pub fn remaining_backoff_secs(&self, slot: RateSlot) -> Option<u64> {
        let now = Instant::now();
        let mut g = self.gates.lock().unwrap_or_else(|e| e.into_inner());
        let target = match slot {
            RateSlot::Cloud => &mut g.cloud_until,
            RateSlot::Temp => &mut g.temp_until,
        };
        if let Some(until) = *target {
            if until > now {
                return Some(until.saturating_duration_since(now).as_secs().max(1));
            }
            *target = None;
        }
        None
    }

    pub fn next_retry_epoch_ms(&self, slot: RateSlot) -> u64 {
        let Some(secs) = self.remaining_backoff_secs(slot) else {
            return 0;
        };
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        now_ms.saturating_add(secs.saturating_mul(1000))
    }

    pub fn record_backoff(&self, slot: RateSlot, secs: u64) {
        let clamped = secs.clamp(5, 300);
        let until = Instant::now() + Duration::from_secs(clamped);
        let mut g = self.gates.lock().unwrap_or_else(|e| e.into_inner());
        let target = match slot {
            RateSlot::Cloud => &mut g.cloud_until,
            RateSlot::Temp => &mut g.temp_until,
        };
        if target.is_none_or(|old| until > old) {
            *target = Some(until);
        }
    }

    pub fn clear_backoff(&self, slot: RateSlot) {
        let mut g = self.gates.lock().unwrap_or_else(|e| e.into_inner());
        match slot {
            RateSlot::Cloud => g.cloud_until = None,
            RateSlot::Temp => g.temp_until = None,
        }
    }

    pub async fn send(
        &self,
        method: Method,
        base: &str,
        path: &str,
        auth: Auth<'_>,
        query: &[(&str, String)],
        body: Option<Value>,
    ) -> Result<Response, String> {
        self.send_with_timeout(method, base, path, auth, query, body, None)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_with_timeout(
        &self,
        method: Method,
        base: &str,
        path: &str,
        auth: Auth<'_>,
        query: &[(&str, String)],
        body: Option<Value>,
        timeout: Option<Duration>,
    ) -> Result<Response, String> {
        let slot = match auth {
            Auth::Cloud(_) => RateSlot::Cloud,
            Auth::Temp(_, _) => RateSlot::Temp,
        };
        // Enforce shared per-source 429 backoff on read/sync GET endpoints across WS, poll, and manual refresh.
        if method == Method::GET {
            if let Some(wait) = self.remaining_backoff_secs(slot) {
                return Err(format!("429:{wait}：邮局限流退避中，请 {wait} 秒后重试"));
            }
        }
        let url = build_allowed_url(base, path)?;
        let mut r = self.client.request(method, url).query(query);
        if let Some(t) = timeout {
            r = r.timeout(t);
        }
        match auth {
            Auth::Cloud(token) => {
                r = r.header("accept-language", "zh");
                if let Some(t) = token {
                    r = r.header("Authorization", t);
                }
            }
            Auth::Temp(password, token) => {
                r = r.header("x-lang", "zh");
                if !password.is_empty() {
                    r = r.header("x-custom-auth", password);
                }
                if let Some(t) = token {
                    r = r.bearer_auth(t);
                }
            }
        }
        if let Some(body) = body {
            r = r.json(&body);
        }
        let res = r.send().await.map_err(|e| {
            if e.is_timeout() {
                "邮局请求超时"
            } else {
                "连接失败，请检查实例地址、系统代理或网络"
            }
        })?;
        if res.status().is_redirection() {
            return Err("已阻止跨源或过多的重定向".into());
        }
        if res.status() == StatusCode::TOO_MANY_REQUESTS {
            let wait = res
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(parse_retry_after_header)
                .unwrap_or(30);
            self.record_backoff(slot, wait);
        }
        Ok(res)
    }
}

pub async fn success(res: Response) -> Result<Response, String> {
    if res.status().is_success() {
        return Ok(res);
    }
    let status = res.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err("401：凭证已过期，请在设置中重新连接".into());
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        let wait = res
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_retry_after_header)
            .unwrap_or(30);
        return Err(format!("429:{wait}：邮局限流，请 {wait} 秒后重试"));
    }
    let detail = limited(res, 4096).await.unwrap_or_default();
    let parsed: Option<Value> = serde_json::from_slice(&detail).ok();
    let text = String::from_utf8_lossy(&detail);
    let message = parsed
        .as_ref()
        .and_then(|v| v["message"].as_str())
        .unwrap_or(&text);
    Err(format!(
        "HTTP {status}：{}",
        message.chars().take(240).collect::<String>()
    ))
}

async fn limited(mut res: Response, max: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| "读取邮局响应失败")? {
        if bytes.len() + chunk.len() > max {
            return Err("邮局响应过大".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub async fn json<T: DeserializeOwned>(res: Response) -> Result<T, String> {
    serde_json::from_slice(&limited(success(res).await?, 32 * 1024 * 1024).await?)
        .map_err(|_| "邮局返回的数据格式不符合接口契约".into())
}

#[cfg(test)]
mod tests {
    use super::{
        build_allowed_url, build_allowed_wss_url, normalize_https_origin, parse_imf_fixdate_epoch,
        parse_retry_after_header, Http, RateSlot,
    };

    #[test]
    fn normalizes_https_origin_and_blocks_unsafe_urls() {
        assert_eq!(
            normalize_https_origin("mail.example.com")
                .unwrap()
                .origin()
                .ascii_serialization(),
            "https://mail.example.com"
        );
        assert_eq!(
            normalize_https_origin("https://mail.example.com:8443/")
                .unwrap()
                .origin()
                .ascii_serialization(),
            "https://mail.example.com:8443"
        );
        assert!(normalize_https_origin("http://mail.example.com").is_err());
        assert!(normalize_https_origin("https://user:pass@mail.example.com").is_err());
        assert!(normalize_https_origin("https://mail.example.com/path").is_err());
    }

    #[test]
    fn enforces_same_origin_for_http_and_wss() {
        assert_eq!(
            build_allowed_url("mail.example.com", "/api/email/list")
                .unwrap()
                .as_str(),
            "https://mail.example.com/api/email/list"
        );
        assert!(build_allowed_url("mail.example.com", "//evil.example.com/x").is_err());
        let (wss, origin) = build_allowed_wss_url("mail.example.com", "/realtime").unwrap();
        assert_eq!(wss.as_str(), "wss://mail.example.com/realtime");
        assert_eq!(origin, "https://mail.example.com");
    }

    #[test]
    fn parses_retry_after_and_tracks_rate_slot_backoff() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        assert_eq!(parse_retry_after_header("2"), Some(5));
        assert_eq!(parse_retry_after_header("45"), Some(45));
        assert_eq!(parse_retry_after_header("999"), Some(300));
        assert_eq!(parse_retry_after_header("not-a-date"), None);
        assert_eq!(
            parse_imf_fixdate_epoch("Wed, 02 Dec 2026 05:30:00 GMT"),
            Some(1_796_189_400)
        );
        assert_eq!(
            parse_imf_fixdate_epoch("Fri, 29 Feb 2025 00:00:00 GMT"),
            None
        );
        assert_eq!(
            parse_imf_fixdate_epoch("Wed, 02 Dec 999999999999999 05:30:00 GMT"),
            None
        );
        assert_eq!(
            parse_imf_fixdate_epoch("Wed, 02 Dec 1969 05:30:00 GMT"),
            None
        );

        let http = Http::new().unwrap();
        assert_eq!(http.remaining_backoff_secs(RateSlot::Cloud), None);
        http.record_backoff(RateSlot::Cloud, 20);
        assert!(http.remaining_backoff_secs(RateSlot::Cloud).is_some());
        assert_eq!(http.remaining_backoff_secs(RateSlot::Temp), None);
        http.clear_backoff(RateSlot::Cloud);
        assert_eq!(http.remaining_backoff_secs(RateSlot::Cloud), None);
    }
}
