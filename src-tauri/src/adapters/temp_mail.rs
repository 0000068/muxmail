use super::{items, string, timestamp, Attachment, Source, UnifiedMail};
use crate::{
    config::{BoxInfo, Capabilities, Mailbox, Temp},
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
        jwt,
    })
}

pub async fn create(
    http: &Http,
    t: &Temp,
    name: String,
    domain: Option<String>,
    random: bool,
) -> Result<Mailbox, String> {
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
            Auth::Temp(&t.site_password, None),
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
    let row: Value = http::json(
        http.send(
            Method::GET,
            &t.url,
            "/api/settings",
            Auth::Temp(&t.site_password, Some(&jwt)),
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
    Invalid,
    Mails(Vec<UnifiedMail>),
}
pub async fn page(http: &Http, url: &str, password: &str, b: &Mailbox) -> Result<BoxPage, String> {
    let res = http
        .send(
            Method::GET,
            url,
            "/api/parsed_mails",
            Auth::Temp(password, Some(&b.jwt)),
            &[("limit", "30".into()), ("offset", "0".into())],
            None,
        )
        .await?;
    if res.status() == StatusCode::UNAUTHORIZED {
        return Ok(BoxPage::Invalid);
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
    let auth = Auth::Temp(&t.site_password, Some(&t.mailbox(address)?.jwt));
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
    let res = http
        .send(
            Method::DELETE,
            &t.url,
            "/api/delete_address",
            Auth::Temp(&t.site_password, Some(&t.mailbox(address)?.jwt)),
            &[],
            None,
        )
        .await?;
    let status = res.status();
    if status.is_success() || status == StatusCode::NOT_FOUND {
        return Ok(());
    }
    if status == StatusCode::UNAUTHORIZED {
        let body = res.text().await.unwrap_or_default();
        let lower = body.to_ascii_lowercase();
        let looks_like_site_pwd = lower.contains("custom auth")
            || lower.contains("x-custom-auth")
            || lower.contains("password")
            || lower.contains("need auth");
        // Verify whether the site password itself is rejected before blaming the address JWT.
        let site_rejected = if looks_like_site_pwd {
            true
        } else {
            probe(http, &t.url, &t.site_password)
                .await
                .is_err_and(|e| e.contains("401") || e.contains("密码"))
        };
        return if site_rejected {
            Err("SITE_AUTH: 临时邮局站点访问密码无效或已轮换，远端邮箱可能仍在收信，已保留本地凭证。请先在设置中更新站点密码后再销毁。".into())
        } else {
            Err("JWT_AUTH: 该临时邮箱的地址凭证 (JWT) 未通过服务端校验，已保留本地凭证。可重新导入有效凭证，或右键选择「仅从本机移除」。".into())
        };
    }
    http::success(res).await.map(|_| ())
}
