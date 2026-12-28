use super::{items, string, timestamp, Attachment, MailDirection, Source, UnifiedMail};
use crate::{
    config::{BoxInfo, Capabilities, Mailbox, SecretField, Temp},
    http::{self, Auth, Http},
};
use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

pub async fn probe(http: &Http, base: &str, password: &str) -> Result<Capabilities, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Site {
        need_auth: bool,
        #[serde(flatten)]
        caps: Capabilities,
    }
    let res = http
        .send(
            Method::GET,
            base,
            "/open_api/settings",
            Auth::Temp(password, None),
            &[],
            None,
        )
        .await?;
    if res.status() == StatusCode::UNAUTHORIZED {
        return Err("站点访问密码错误或未填写".into());
    }
    let site: Site = http::json(res).await?;
    if site.need_auth {
        return Err("站点访问密码错误或未填写".into());
    }
    Ok(site.caps)
}

/// Shared 401 classifier for both read (`/api/parsed_mails`) and destroy (`/api/delete_address`).
/// Prioritizes upstream `ErrorCode.AUTH_SITE_PASSWORD_INVALID` before probing `/open_api/settings`.
enum Temp401 {
    SitePassword,
    AddressJwt,
    ProbeFailed(String),
}

fn is_site_password_401_body(body: &str) -> bool {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if val["code"].as_str() == Some("AUTH_SITE_PASSWORD_INVALID") {
            return true;
        }
    }
    let lower = body.to_ascii_lowercase();
    lower.contains("auth_site_password_invalid")
        || lower.contains("custom auth")
        || lower.contains("x-custom-auth")
        || lower.contains("need auth")
}

async fn classify_401(http: &Http, url: &str, password: &str, body: &str) -> Temp401 {
    if is_site_password_401_body(body) {
        return Temp401::SitePassword;
    }
    match probe(http, url, password).await {
        Ok(_) => Temp401::AddressJwt,
        Err(e) if e.contains("401") || e.contains("密码") => Temp401::SitePassword,
        Err(e) => Temp401::ProbeFailed(e),
    }
}

fn mailbox(address: String, jwt: String, send_balance: i64) -> Result<Mailbox, String> {
    if !address.contains('@') || jwt.trim().is_empty() {
        return Err("站点返回的邮箱或凭证为空".into());
    }
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    Ok(Mailbox {
        info: BoxInfo {
            address,
            created_at,
            send_balance,
            invalid: false,
        },
        jwt_field: SecretField::from_plain(jwt),
    })
}

pub async fn create(
    http: &Http,
    t: &Temp,
    name: String,
    domain: Option<String>,
    random: bool,
) -> Result<Mailbox, String> {
    if let Some(err) = t.site_password_field.decrypt_error() {
        return Err(err.to_owned());
    }
    if !t.caps.enable_user_create_email {
        return Err("当前临时邮局未开启建号权限".into());
    }
    let default = t
        .caps
        .default_domains
        .first()
        .or_else(|| t.caps.domains.first());
    let chosen = domain
        .as_ref()
        .filter(|d| !d.is_empty())
        .or_else(|| {
            if random {
                t.caps.random_subdomain_domains.first().or(default)
            } else {
                default
            }
        })
        .ok_or("站点未提供可用域名")?;
    if !t
        .caps
        .domains
        .iter()
        .chain(&t.caps.default_domains)
        .chain(&t.caps.random_subdomain_domains)
        .any(|d| d == chosen)
    {
        return Err("请选择站点提供的域名".into());
    }
    let body = json!({"name":name,"domain":chosen,"enableRandomSubdomain":random});
    let row: Value = http::json(
        http.send(
            Method::POST,
            &t.url,
            "/api/new_address",
            Auth::Temp(t.site_password(), None),
            &[],
            Some(body),
        )
        .await?,
    )
    .await?;
    mailbox(
        string(&row, "address"),
        string(&row, "jwt"),
        row["send_balance"].as_i64().unwrap_or(0),
    )
}

pub async fn import(http: &Http, t: &Temp, jwt: String) -> Result<Mailbox, String> {
    if let Some(err) = t.site_password_field.decrypt_error() {
        return Err(err.to_owned());
    }
    let row: Value = http::json(
        http.send(
            Method::GET,
            &t.url,
            "/api/settings",
            Auth::Temp(t.site_password(), Some(&jwt)),
            &[],
            None,
        )
        .await?,
    )
    .await?;
    mailbox(
        string(&row, "address"),
        jwt,
        row["send_balance"].as_i64().unwrap_or(0),
    )
}

pub enum BoxPage {
    InvalidJwt,
    SiteAuthFailed(String),
    Mails(Vec<UnifiedMail>),
}

pub async fn page(http: &Http, url: &str, password: &str, b: &Mailbox) -> Result<BoxPage, String> {
    if let Some(err) = b.jwt_field.decrypt_error() {
        return Err(err.to_owned());
    }
    let res = http
        .send(
            Method::GET,
            url,
            "/api/parsed_mails",
            Auth::Temp(password, Some(b.jwt())),
            &[("limit", "30".into()), ("offset", "0".into())],
            None,
        )
        .await?;
    if res.status() == StatusCode::UNAUTHORIZED {
        let body = res.text().await.unwrap_or_default();
        return match classify_401(http, url, password, &body).await {
            Temp401::SitePassword => Ok(BoxPage::SiteAuthFailed(
                "临时邮局站点访问密码错误或已轮换，请在设置中更新密码（所有本地邮箱凭证均已保留）"
                    .into(),
            )),
            Temp401::AddressJwt => Ok(BoxPage::InvalidJwt),
            Temp401::ProbeFailed(err) => Err(format!("临时邮局鉴权核验失败：{err}")),
        };
    }
    let rows: Value = http::json(res).await?;
    let mut mails = Vec::new();
    for row in rows["results"].as_array().ok_or("缺少已解析邮件列表")? {
        let meta: Value =
            serde_json::from_str(row["metadata"].as_str().unwrap_or("")).unwrap_or_default();
        let ai = &meta["ai_extract"];
        let result = ai["result"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(ai["result_text"].as_str())
            .unwrap_or("");
        let (date, timestamp_ms) = timestamp(&string(row, "created_at"));
        mails.push(UnifiedMail {
            source: Source::Temp,
            id: row["id"].as_i64().ok_or("缺少临时邮件 ID")?,
            account_id: None,
            temp_address: Some(b.info.address.clone()),
            recipient: b.info.address.clone(),
            sender: string(row, "sender"),
            sender_address: string(row, "source"),
            subject: string(row, "subject"),
            text: string(row, "text"),
            html: string(row, "html"),
            date,
            timestamp_ms,
            unread: row["is_unread"]
                .as_bool()
                .unwrap_or_else(|| row["is_unread"].as_i64() == Some(1)),
            code: if ai["type"] == "auth_code" {
                result.into()
            } else {
                String::new()
            },
            auth_link: if ai["type"] == "auth_link" {
                result.into()
            } else {
                String::new()
            },
            attachments: items(row, "attachments")
                .map(|a| Attachment {
                    filename: string(a, "filename"),
                    mime_type: string(a, "mimeType"),
                    size: a["size"].as_u64().unwrap_or(0),
                    key: None,
                })
                .collect(),
            send_status: None,
            send_error: String::new(),
            direction: MailDirection::Incoming,
        });
    }
    Ok(BoxPage::Mails(mails))
}

pub async fn change(
    http: &Http,
    t: &Temp,
    address: &str,
    id: i64,
    delete: bool,
) -> Result<(), String> {
    if let Some(err) = t.site_password_field.decrypt_error() {
        return Err(err.to_owned());
    }
    let mb = t.mailbox(address)?;
    if let Some(err) = mb.jwt_field.decrypt_error() {
        return Err(err.to_owned());
    }
    let auth = Auth::Temp(t.site_password(), Some(mb.jwt()));
    let (method, path, body) = if delete {
        (Method::DELETE, format!("/api/mails/{id}"), None)
    } else {
        (
            Method::PATCH,
            format!("/api/mails/{id}/read"),
            Some(json!({"isUnread":false})),
        )
    };
    let res = http.send(method, &t.url, &path, auth, &[], body).await?;
    if res.status() == StatusCode::FORBIDDEN {
        return if delete {
            Err("当前临时邮局未开启用户删信权限".into())
        } else {
            Ok(())
        };
    }
    http::success(res).await.map(|_| ())
}

pub async fn destroy(http: &Http, t: &Temp, address: &str) -> Result<(), String> {
    if let Some(err) = t.site_password_field.decrypt_error() {
        return Err(format!("SITE_AUTH: {err}"));
    }
    let mb = t.mailbox(address)?;
    if let Some(err) = mb.jwt_field.decrypt_error() {
        return Err(format!("JWT_AUTH: {err}"));
    }
    let res = http
        .send(
            Method::DELETE,
            &t.url,
            "/api/delete_address",
            Auth::Temp(t.site_password(), Some(mb.jwt())),
            &[],
            None,
        )
        .await?;
    let status = res.status();
    if status.is_success() {
        let body = res.text().await.unwrap_or_default();
        let parsed: Option<Value> = serde_json::from_str(&body).ok();
        if parsed.as_ref().and_then(|v| v["success"].as_bool()) == Some(true) {
            return Ok(());
        }
        return Err(
            "服务端未返回明确销毁确认（success != true），已保留本地凭证。可稍后重试，或选择「仅从本机移除」。"
                .into(),
        );
    }
    if status == StatusCode::NOT_FOUND {
        return Err(
            "销毁接口返回 404（实例路由异常或地址状态不明），已保留本地凭证。确认无需保留时请选择「仅从本机移除」。"
                .into(),
        );
    }
    if status == StatusCode::UNAUTHORIZED {
        let body = res.text().await.unwrap_or_default();
        return match classify_401(http, &t.url, t.site_password(), &body).await {
            Temp401::SitePassword => Err(
                "SITE_AUTH: 临时邮局站点访问密码无效或已轮换，远端邮箱可能仍在收信，已保留本地凭证。请先在设置中更新站点密码后再销毁。"
                    .into(),
            ),
            Temp401::AddressJwt => Err(
                "JWT_AUTH: 该临时邮箱的地址凭证 (JWT) 未通过服务端校验，已保留本地凭证。可重新导入有效凭证，或选择「仅从本机移除」。"
                    .into(),
            ),
            Temp401::ProbeFailed(err) => Err(format!(
                "无法确认远端鉴权状态（{err}），已保留本地凭证。请检查网络后重试，或选择「仅从本机移除」。"
            )),
        };
    }
    http::success(res).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::{is_site_password_401_body, mailbox};

    #[test]
    fn detects_site_password_401_bodies() {
        assert!(is_site_password_401_body(
            r#"{"code":"AUTH_SITE_PASSWORD_INVALID","message":"bad"}"#
        ));
        assert!(is_site_password_401_body("Need x-custom-auth header"));
        assert!(!is_site_password_401_body("Invalid JWT token"));
    }

    #[test]
    fn rejects_empty_address_or_jwt_in_mailbox_builder() {
        assert!(mailbox("invalid".into(), "jwt".into(), 0).is_err());
        assert!(mailbox("a@temp.test".into(), "  ".into(), 0).is_err());
        let mb = mailbox("a@temp.test".into(), "tok".into(), 3).unwrap();
        assert_eq!(mb.info.address, "a@temp.test");
        assert_eq!(mb.info.send_balance, 3);
        assert_eq!(mb.jwt(), "tok");
    }
}
