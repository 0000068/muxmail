use super::{items, string, timestamp, Attachment, Source, UnifiedMail};
use crate::{
    config::Cloud,
    http::{self, Auth, Http},
};
use reqwest::{Method, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize)]
struct Envelope {
    code: i64,
    #[serde(default)]
    message: String,
    data: Option<Value>,
}
async fn data(response: Response) -> Result<Value, String> {
    let reply: Envelope = http::json(response).await?;
    match reply.code {
        200 => Ok(reply.data.unwrap_or(Value::Null)),
        401 => Err("401：主力邮局令牌已过期，请重新登录".into()),
        _ => Err(reply.message),
    }
}

pub async fn login(http: &Http, base: &str, email: &str, password: &str) -> Result<String, String> {
    let res = http
        .send(
            Method::POST,
            base,
            "/api/login",
            Auth::Cloud(None),
            &[],
            Some(json!({ "email": email, "password": password })),
        )
        .await?;
    data(res).await?["token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "登录响应缺少 token".into())
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub account_id: i64,
    pub email: String,
    pub name: Option<String>,
}

async fn api(
    http: &Http,
    c: &Cloud,
    method: Method,
    path: &str,
    query: &[(&str, String)],
    body: Option<Value>,
) -> Result<Value, String> {
    data(
        http.send(
            method,
            &c.info.url,
            path,
            Auth::Cloud(Some(&c.token)),
            query,
            body,
        )
        .await?,
    )
    .await
}

pub async fn accounts(http: &Http, c: &Cloud) -> Result<Vec<Account>, String> {
    serde_json::from_value(
        api(
            http,
            c,
            Method::GET,
            "/api/account/list",
            &[("accountId", "0".into()), ("size", "50".into())],
            None,
        )
        .await?,
    )
    .map_err(|_| "无效的主力账号列表".into())
}

pub struct Page {
    pub accounts: Vec<Account>,
    pub mails: Vec<UnifiedMail>,
    pub total: u64,
    pub more: bool,
    pub cursor: i64,
}

fn recipient(row: &Value) -> String {
    let direct = row["toEmail"].as_str().unwrap_or("").trim();
    if !direct.is_empty() {
        return direct.to_owned();
    }
    // Sent mail stores its recipients as a JSON-encoded array.
    let entries = row["recipient"]
        .as_str()
        .and_then(|raw| serde_json::from_str::<Vec<Value>>(raw).ok())
        .unwrap_or_default();
    entries
        .iter()
        .filter_map(|entry| entry["address"].as_str())
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub async fn page(
    http: &Http,
    c: &Cloud,
    id: Option<i64>,
    kind: u8,
    cursor: i64,
    search: &str,
) -> Result<Page, String> {
    let accounts = accounts(http, c).await?;
    let account = id
        .or_else(|| accounts.first().map(|a| a.account_id))
        .unwrap_or(0);
    let mut query = vec![
        ("accountId", account.to_string()),
        ("allReceive", if id.is_some() { "0" } else { "1" }.into()),
        ("emailId", cursor.to_string()),
        ("timeSort", "0".into()),
        ("size", "30".into()),
        ("type", kind.to_string()),
        ("full", "1".into()),
    ];
    if !search.is_empty() {
        query.extend([("searchType", "subject".into()), ("text", search.into())]);
    }
    let value = api(http, c, Method::GET, "/api/email/list", &query, None).await?;
    let list = value["list"].as_array().ok_or("缺少主力邮件列表")?;
    let mut mails = Vec::with_capacity(list.len());
    for row in list {
        let (date, timestamp_ms) = timestamp(&string(row, "createTime"));
        mails.push(UnifiedMail {
            source: Source::Cloud,
            id: row["emailId"].as_i64().ok_or("缺少邮件 ID")?,
            account_id: row["accountId"].as_i64(),
            temp_address: None,
            sender: string(row, "name"),
            sender_address: string(row, "sendEmail"),
            recipient: recipient(row),
            subject: string(row, "subject"),
            text: string(row, "text"),
            html: string(row, "content"),
            code: string(row, "code"),
            auth_link: String::new(),
            unread: row["unread"].as_i64() == Some(0),
            date,
            timestamp_ms,
            attachments: items(row, "attList")
                .map(|a| Attachment {
                    filename: string(a, "filename"),
                    key: a["key"].as_str().map(str::to_owned),
                    size: a["size"].as_u64().unwrap_or(0),
                    mime_type: string(a, "mimeType"),
                })
                .collect(),
        });
    }
    let next = mails.last().map(|m| m.id).unwrap_or(0);
    let total = value["total"].as_u64().unwrap_or(0);
    let more = list.len() == 30 && next != cursor && (cursor != 0 || total > 30);
    Ok(Page {
        accounts,
        mails,
        total,
        more,
        cursor: next,
    })
}

pub async fn change(http: &Http, c: &Cloud, id: i64, delete: bool) -> Result<(), String> {
    if delete {
        api(
            http,
            c,
            Method::DELETE,
            "/api/email/delete",
            &[("emailIds", id.to_string())],
            None,
        )
        .await?;
    } else {
        api(
            http,
            c,
            Method::PUT,
            "/api/email/read",
            &[],
            Some(json!({"emailIds":[id]})),
        )
        .await?;
    }
    Ok(())
}

pub async fn attachment(http: &Http, c: &Cloud, key: &str) -> Result<Response, String> {
    let key = key.trim_start_matches('/');
    if key.is_empty()
        || key.contains(['\\', '?', '#', ':', '%'])
        || key
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return Err("无效的附件键".into());
    }
    let auth = || Auth::Cloud(Some(c.token.as_str()));
    if key.starts_with("attachments/") || key.starts_with("static/") {
        let r = http
            .send(
                Method::GET,
                &c.info.url,
                &format!("/{key}"),
                auth(),
                &[],
                None,
            )
            .await?;
        if r.status() != StatusCode::NOT_FOUND {
            return http::success(r).await;
        }
    }
    http::success(
        http.send(
            Method::GET,
            &c.info.url,
            &format!("/oss/{key}"),
            auth(),
            &[],
            None,
        )
        .await?,
    )
    .await
}
