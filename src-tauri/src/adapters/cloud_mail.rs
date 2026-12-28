use super::{items, string, timestamp, Attachment, MailDirection, Source, UnifiedMail};
use crate::{
    config::Cloud,
    http::{self, Auth, Http},
};
use reqwest::{Method, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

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
        _ => Err(if reply.message.trim().is_empty() {
            format!("邮局返回错误码 {}", reply.code)
        } else {
            reply.message
        }),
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

#[derive(Clone, Deserialize, Serialize)]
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
    api_with_timeout(http, c, method, path, query, body, None).await
}

async fn api_with_timeout(
    http: &Http,
    c: &Cloud,
    method: Method,
    path: &str,
    query: &[(&str, String)],
    body: Option<Value>,
    timeout: Option<Duration>,
) -> Result<Value, String> {
    if let Some(err) = c.token_field.decrypt_error() {
        return Err(format!("401：{err}"));
    }
    data(
        http.send_with_timeout(
            method,
            &c.info.url,
            path,
            Auth::Cloud(Some(c.token())),
            query,
            body,
            timeout,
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

fn parse_send_error(row: &Value) -> String {
    let raw = row["message"].as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return String::new();
    }
    let extracted = serde_json::from_str::<Value>(raw)
        .ok()
        .and_then(|v| v["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| raw.to_owned());
    let clean = extracted.trim();
    if clean.chars().count() > 240 {
        format!("{}…", clean.chars().take(240).collect::<String>())
    } else {
        clean.to_owned()
    }
}

fn parse_mail_row(row: &Value, fallback_direction: MailDirection) -> Result<UnifiedMail, String> {
    let (date, timestamp_ms) = timestamp(&string(row, "createTime"));
    let direction = match row["type"].as_i64() {
        Some(1) => MailDirection::Outgoing,
        Some(0) => MailDirection::Incoming,
        _ => fallback_direction,
    };
    Ok(UnifiedMail {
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
        unread: direction == MailDirection::Incoming && row["unread"].as_i64() == Some(0),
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
        send_status: row["status"].as_i64(),
        send_error: parse_send_error(row),
        direction,
    })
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
    let fallback_dir = if kind == 1 {
        MailDirection::Outgoing
    } else {
        MailDirection::Incoming
    };
    let mut mails = Vec::with_capacity(list.len());
    for row in list {
        mails.push(parse_mail_row(row, fallback_dir)?);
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

pub async fn latest(
    http: &Http,
    c: &Cloud,
    after_email_id: i64,
    account_id: i64,
) -> Result<Vec<UnifiedMail>, String> {
    let query = [
        ("emailId", after_email_id.max(0).to_string()),
        ("accountId", account_id.max(0).to_string()),
        ("allReceive", "1".into()),
    ];
    let value = api(http, c, Method::GET, "/api/email/latest", &query, None).await?;
    let list = value.as_array().ok_or("无效的增量邮件响应")?;
    let mut mails = Vec::with_capacity(list.len());
    for row in list {
        mails.push(parse_mail_row(row, MailDirection::Incoming)?);
    }
    Ok(mails)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendAttachment {
    pub filename: String,
    pub mime_type: String,
    pub content_base64: String,
}

fn is_valid_email(addr: &str) -> bool {
    let s = addr.trim();
    if s.is_empty() || s.len() > 254 || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn clean_addresses(list: Vec<String>) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for raw in list {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        if !is_valid_email(s) {
            return Err(format!("邮箱地址格式无效：{s}"));
        }
        if !out.iter().any(|old: &String| old.eq_ignore_ascii_case(s)) {
            out.push(s.to_owned());
        }
    }
    Ok(out)
}

fn plain_to_html(text: &str) -> String {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;");
    let normalized = escaped.replace("\r\n", "\n").replace('\r', "\n");
    let body = normalized
        .split("\n\n")
        .map(|para| format!("<p>{}</p>", para.replace('\n', "<br/>")))
        .collect::<Vec<_>>()
        .join("");
    if body.is_empty() {
        "<p></p>".into()
    } else {
        body
    }
}

pub struct SendInput {
    pub account_id: i64,
    pub name: String,
    pub send_type: String,
    pub reply_email_id: Option<i64>,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    pub attachments: Vec<SendAttachment>,
}

pub async fn send(http: &Http, c: &Cloud, input: SendInput) -> Result<UnifiedMail, String> {
    if input.account_id <= 0 {
        return Err("请选择有效的发件账号".into());
    }
    let receive_email = clean_addresses(input.to)?;
    if receive_email.is_empty() {
        return Err("请至少填写一个收件人邮箱".into());
    }
    let cc_email = clean_addresses(input.cc)?;
    let bcc_email = clean_addresses(input.bcc)?;
    if receive_email.len() + cc_email.len() + bcc_email.len() > 50 {
        return Err("单封邮件收件人总数不能超过 50 个".into());
    }
    let send_type = match input.send_type.trim() {
        "" => "",
        "reply" => "reply",
        _ => return Err("不支持的发送类型".into()),
    };
    if send_type == "reply" && input.reply_email_id.unwrap_or(0) <= 0 {
        return Err("回复邮件缺少原邮件 ID".into());
    }
    if input.attachments.len() > 10 {
        return Err("单封邮件最多添加 10 个附件".into());
    }
    let mut total_b64 = 0usize;
    let mut encoded_atts = Vec::with_capacity(input.attachments.len());
    for att in input.attachments {
        let filename = att.filename.trim();
        if filename.is_empty() {
            return Err("附件缺少文件名".into());
        }
        // cloud-mail calls atob(att.content) directly — strip any data URI prefix!
        let raw_b64 = att
            .content_base64
            .trim()
            .split_once(";base64,")
            .map(|(_, rhs)| rhs)
            .unwrap_or(att.content_base64.trim());
        if raw_b64.is_empty() {
            return Err(format!("附件「{filename}」内容为空"));
        }
        total_b64 = total_b64.saturating_add(raw_b64.len());
        if total_b64 > 14_000_000 {
            return Err("附件总大小超过 10 MB 限制".into());
        }
        let mime = if att.mime_type.trim().is_empty() {
            "application/octet-stream"
        } else {
            att.mime_type.trim()
        };
        encoded_atts.push(json!({
            "filename": filename,
            "type": mime,
            "content": raw_b64,
        }));
    }

    let text = input.text;
    let content = plain_to_html(&text);
    let subject = input.subject.trim();
    if subject.is_empty() && text.trim().is_empty() && encoded_atts.is_empty() {
        return Err("请填写邮件主题或正文内容".into());
    }

    let body = json!({
        "accountId": input.account_id,
        "name": input.name.trim(),
        "sendType": send_type,
        "emailId": if send_type == "reply" { input.reply_email_id } else { None },
        "receiveEmail": receive_email,
        "ccEmail": cc_email,
        "bccEmail": bcc_email,
        "text": text,
        "content": content,
        "subject": subject,
        "attachments": encoded_atts,
    });

    let value = api_with_timeout(
        http,
        c,
        Method::POST,
        "/api/email/send",
        &[],
        Some(body),
        Some(Duration::from_secs(120)),
    )
    .await?;
    // cloud-mail may return an object or array depending on separate/normal mode.
    let row = if let Some(first) = value.as_array().and_then(|arr| arr.first()) {
        first
    } else {
        &value
    };
    Ok(parse_mail_row(row, MailDirection::Outgoing).unwrap_or_else(|_| UnifiedMail {
        source: Source::Cloud,
        id: 0,
        account_id: Some(input.account_id),
        temp_address: None,
        sender: input.name,
        sender_address: String::new(),
        recipient: receive_email.join(", "),
        subject: subject.to_owned(),
        text,
        html: content,
        unread: false,
        code: String::new(),
        auth_link: String::new(),
        timestamp_ms: 0,
        date: String::new(),
        attachments: Vec::new(),
        send_status: Some(1),
        send_error: String::new(),
        direction: MailDirection::Outgoing,
    }))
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
    if let Some(err) = c.token_field.decrypt_error() {
        return Err(format!("401：{err}"));
    }
    let auth = || Auth::Cloud(Some(c.token()));
    let dl_timeout = Some(Duration::from_secs(300));
    if key.starts_with("attachments/") || key.starts_with("static/") {
        let r = http
            .send_with_timeout(
                Method::GET,
                &c.info.url,
                &format!("/{key}"),
                auth(),
                &[],
                None,
                dl_timeout,
            )
            .await?;
        if r.status() != StatusCode::NOT_FOUND {
            return http::success(r).await;
        }
    }
    http::success(
        http.send_with_timeout(
            Method::GET,
            &c.info.url,
            &format!("/oss/{key}"),
            auth(),
            &[],
            None,
            dl_timeout,
        )
        .await?,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::{clean_addresses, is_valid_email, parse_mail_row, plain_to_html};
    use crate::adapters::MailDirection;
    use serde_json::json;

    #[test]
    fn validates_and_deduplicates_email_addresses() {
        assert!(is_valid_email("user@example.com"));
        assert!(!is_valid_email("bad-address"));
        assert!(!is_valid_email("a@.example.com"));
        let cleaned = clean_addresses(vec![
            " Alice@Example.com ".into(),
            "alice@example.com".into(),
            "".into(),
            "bob@example.org".into(),
        ])
        .unwrap();
        assert_eq!(cleaned, vec!["Alice@Example.com", "bob@example.org"]);
    }

    #[test]
    fn escapes_plain_text_into_paragraphs() {
        let html = plain_to_html("hi <script>\nline2\n\nnext & end");
        assert_eq!(
            html,
            "<p>hi &lt;script&gt;<br/>line2</p><p>next &amp; end</p>"
        );
    }

    #[test]
    fn parses_direction_and_send_error_fields() {
        let incoming_row = json!({
            "emailId": 10,
            "accountId": 2,
            "type": 0,
            "name": "Alice",
            "sendEmail": "alice@example.com",
            "toEmail": "me@example.org",
            "subject": "Hello",
            "text": "Body",
            "unread": 0,
            "createTime": "2026-12-02 05:30:00"
        });
        let m_in = parse_mail_row(&incoming_row, MailDirection::Outgoing).unwrap();
        assert_eq!(m_in.direction, MailDirection::Incoming);
        assert!(m_in.unread);

        let failed_sent = json!({
            "emailId": 11,
            "accountId": 2,
            "type": 1,
            "sendEmail": "me@example.org",
            "recipient": "[{\"address\":\"peer@example.com\"}]",
            "subject": "Reply",
            "unread": 0,
            "status": 8,
            "message": "{\"message\":\"mailbox unavailable\"}",
            "createTime": "2026-12-02 05:31:00"
        });
        let m_out = parse_mail_row(&failed_sent, MailDirection::Incoming).unwrap();
        assert_eq!(m_out.direction, MailDirection::Outgoing);
        assert!(!m_out.unread);
        assert_eq!(m_out.recipient, "peer@example.com");
        assert_eq!(m_out.send_status, Some(8));
        assert_eq!(m_out.send_error, "mailbox unavailable");
    }
}
