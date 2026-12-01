use reqwest::{redirect, Client, Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;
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

pub enum Auth<'a> {
    Cloud(Option<&'a str>),
    Temp(&'a str, Option<&'a str>),
}
#[derive(Clone)]
pub struct Http(Client);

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
            .map(Self)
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
        let url = build_allowed_url(base, path)?;
        let mut r = self.0.request(method, url).query(query);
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
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(30)
            .clamp(5, 300);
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
