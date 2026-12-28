use crate::{
    adapters::{cloud_mail, temp_mail, Source, UnifiedMail},
    config::{AppConfig, BoxInfo, Store, Temp},
    http::Http,
};
use serde::Serialize;
use std::collections::HashMap;
use tokio::task::JoinSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceError {
    pub source: Source,
    pub address: Option<String>,
    pub message: String,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    pub mails: Vec<UnifiedMail>,
    pub cloud_accounts: Vec<cloud_mail::Account>,
    pub temp_mailboxes: Vec<BoxInfo>,
    pub cloud_total: u64,
    pub cloud_has_more: bool,
    pub cloud_cursor_id: i64,
    pub errors: Vec<ServiceError>,
    pub cache_warning: Option<String>,
}

pub(crate) fn snapshot_temp_jwts_for(t: &Temp) -> HashMap<String, String> {
    t.mailboxes
        .iter()
        .filter(|b| !b.info.invalid)
        .map(|b| (b.info.address.clone(), b.jwt().to_owned()))
        .collect()
}

pub(crate) fn snapshot_temp_jwts(cfg: &AppConfig) -> HashMap<String, String> {
    cfg.temp_mail
        .as_ref()
        .map(snapshot_temp_jwts_for)
        .unwrap_or_default()
}

/// Drops temp mails whose mailbox was removed, invalidated, or re-imported with a different
/// JWT while an async fetch/poll was in flight.
pub(crate) fn filter_live_temp_mails(
    mails: &mut Vec<UnifiedMail>,
    cfg: &AppConfig,
    polled_jwts: &HashMap<String, String>,
) {
    mails.retain(|m| {
        if m.source != Source::Temp {
            return true;
        }
        let Some(addr) = m.temp_address.as_deref() else {
            return false;
        };
        let Some(polled_jwt) = polled_jwts.get(addr) else {
            return false;
        };
        cfg.temp_mail.as_ref().is_some_and(|t| {
            t.mailboxes.iter().any(|b| {
                b.info.address == addr && !b.info.invalid && b.jwt() == polled_jwt.as_str()
            })
        })
    });
}

pub(crate) async fn temp_pages(
    http: &Http,
    site: &Temp,
    only_address: Option<&str>,
) -> (Vec<UnifiedMail>, Vec<(String, String)>, Vec<ServiceError>) {
    temp_pages_for(http, site, |addr| only_address.is_none_or(|a| a == addr)).await
}

pub(crate) async fn temp_pages_for(
    http: &Http,
    site: &Temp,
    allow_address: impl Fn(&str) -> bool,
) -> (Vec<UnifiedMail>, Vec<(String, String)>, Vec<ServiceError>) {
    if let Some(err) = site.site_password_field.decrypt_error() {
        return (
            Vec::new(),
            Vec::new(),
            vec![ServiceError {
                source: Source::Temp,
                address: None,
                message: err.to_owned(),
            }],
        );
    }
    let (mut mails, mut invalid, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    let mut boxes: Vec<_> = site
        .mailboxes
        .iter()
        .filter(|b| !b.info.invalid && allow_address(&b.info.address))
        .collect();
    boxes.sort_by_key(|b| std::cmp::Reverse(b.info.created_at));
    let mut site_auth_error: Option<String> = None;

    for batch in boxes.chunks(4) {
        if site_auth_error.is_some() {
            break;
        }
        let mut tasks = JoinSet::new();
        for &b in batch {
            let (http, url, pw, b) = (
                http.clone(),
                site.url.clone(),
                site.site_password().to_owned(),
                b.clone(),
            );
            tasks.spawn(async move {
                let page = temp_mail::page(&http, &url, &pw, &b).await;
                (b, page)
            });
        }
        while let Some(result) = tasks.join_next().await {
            match result {
                Ok((_, Ok(temp_mail::BoxPage::Mails(page)))) => mails.extend(page),
                Ok((_, Ok(temp_mail::BoxPage::SiteAuthFailed(msg)))) => {
                    site_auth_error = Some(msg);
                }
                Ok((b, Ok(temp_mail::BoxPage::InvalidJwt))) => {
                    errors.push(ServiceError {
                        source: Source::Temp,
                        address: Some(b.info.address.clone()),
                        message: "地址凭证 (JWT) 已失效，可重新导入".into(),
                    });
                    let jwt = b.jwt().to_owned();
                    invalid.push((b.info.address, jwt));
                }
                Ok((b, Err(message))) => errors.push(ServiceError {
                    source: Source::Temp,
                    address: Some(b.info.address),
                    message,
                }),
                Err(_) => errors.push(ServiceError {
                    source: Source::Temp,
                    address: None,
                    message: "临时邮箱读取任务中断".into(),
                }),
            }
        }
    }
    if let Some(msg) = site_auth_error {
        // Site password failure affects the whole site; never mark individual JWTs invalid.
        invalid.clear();
        errors.clear();
        errors.push(ServiceError {
            source: Source::Temp,
            address: None,
            message: msg,
        });
    }
    (mails, invalid, errors)
}

pub struct FetchResult {
    pub inbox: Inbox,
    pub cloud_fetched: bool,
    pub temp_fetched: bool,
    pub cloud_epoch: u64,
    pub temp_epoch: u64,
    pub cloud_owner: Option<String>,
    pub temp_owner: Option<String>,
    pub polled_temp_jwts: HashMap<String, String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn fetch(
    store: &Store,
    http: &Http,
    id: Option<i64>,
    kind: u8,
    cursor: i64,
    search: String,
    scope: Option<&str>,
    temp_address: Option<&str>,
) -> Result<FetchResult, String> {
    if kind > 1 || cursor < 0 || id.is_some_and(|n| n < 0) {
        return Err("无效的邮件筛选条件".into());
    }
    let scope_norm = scope.unwrap_or("all").trim();
    if !matches!(scope_norm, "all" | "cloud" | "temp") {
        return Err("无效的刷新范围".into());
    }
    let cfg = store.read();
    let cloud_epoch = cfg.cloud_epoch;
    let temp_epoch = cfg.temp_epoch;
    let cloud_owner = cfg.cloud_owner();
    let temp_owner = cfg.temp_owner();
    let polled_temp_jwts = snapshot_temp_jwts(&cfg);

    let want_cloud = scope_norm != "temp" && cfg.cloud_mail.is_some();
    let want_temp =
        scope_norm != "cloud" && kind == 0 && cursor == 0 && cfg.temp_mail.is_some();

    let (cloud_res, temp) = tokio::join!(
        async {
            if want_cloud {
                if let Some(c) = &cfg.cloud_mail {
                    Some(cloud_mail::page(http, c, id, kind, cursor, search.trim()).await)
                } else {
                    None
                }
            } else {
                None
            }
        },
        async {
            if want_temp {
                if let Some(t) = &cfg.temp_mail {
                    Some(temp_pages(http, t, temp_address).await)
                } else {
                    None
                }
            } else {
                None
            }
        }
    );

    let (mails, invalid, errors) = temp.unwrap_or_default();
    let mut out = Inbox {
        mails,
        errors,
        ..Default::default()
    };
    match cloud_res {
        Some(Ok(p)) => {
            out.cloud_accounts = p.accounts;
            out.mails.extend(p.mails);
            out.cloud_total = p.total;
            out.cloud_has_more = p.more;
            out.cloud_cursor_id = p.cursor;
        }
        Some(Err(message)) => out.errors.push(ServiceError {
            source: Source::Cloud,
            address: None,
            message,
        }),
        None => {}
    }
    if !invalid.is_empty() {
        if let Err(message) = store.update(|current| {
            if current.temp_epoch == temp_epoch {
                if let Some(t) = &mut current.temp_mail {
                    for b in &mut t.mailboxes {
                        if invalid
                            .iter()
                            .any(|(a, j)| a == &b.info.address && j == b.jwt())
                        {
                            b.info.invalid = true;
                        }
                    }
                }
            }
            Ok(())
        }) {
            out.errors.push(ServiceError {
                source: Source::Temp,
                address: None,
                message,
            });
        }
    }
    let current = store.read();
    if current.cloud_epoch != cloud_epoch || current.temp_epoch != temp_epoch {
        return Err("连接已改变，请刷新列表".into());
    }
    filter_live_temp_mails(&mut out.mails, &current, &polled_temp_jwts);
    if let Some(t) = current.temp_mail {
        out.temp_mailboxes = t.mailboxes.into_iter().map(|b| b.info).collect();
    }
    out.mails
        .sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
    Ok(FetchResult {
        inbox: out,
        cloud_fetched: want_cloud,
        temp_fetched: want_temp,
        cloud_epoch,
        temp_epoch,
        cloud_owner,
        temp_owner,
        polled_temp_jwts,
    })
}

#[cfg(test)]
mod tests {
    use super::{filter_live_temp_mails, snapshot_temp_jwts};
    use crate::{
        adapters::{MailDirection, Source, UnifiedMail},
        config::{AppConfig, BoxInfo, Mailbox, SecretField, Temp},
    };

    fn mail(source: Source, id: i64, temp_address: Option<&str>) -> UnifiedMail {
        UnifiedMail {
            source,
            id,
            account_id: None,
            temp_address: temp_address.map(str::to_owned),
            sender: "s".into(),
            sender_address: "s@example.com".into(),
            recipient: temp_address.unwrap_or("o@example.com").into(),
            subject: "sub".into(),
            text: "txt".into(),
            html: String::new(),
            unread: true,
            code: String::new(),
            auth_link: String::new(),
            timestamp_ms: 1,
            date: String::new(),
            attachments: Vec::new(),
            send_status: None,
            send_error: String::new(),
            direction: MailDirection::Incoming,
        }
    }

    fn mailbox(address: &str, jwt: &str, invalid: bool) -> Mailbox {
        Mailbox {
            info: BoxInfo {
                address: address.into(),
                created_at: 1,
                send_balance: 0,
                invalid,
            },
            jwt_field: SecretField::from_plain(jwt.into()),
        }
    }

    #[test]
    fn filters_out_deleted_or_rotated_temp_mailboxes() {
        let before = AppConfig {
            temp_mail: Some(Temp {
                url: "https://temp.example.org".into(),
                label: "Temp".into(),
                site_password_field: SecretField::from_plain(String::new()),
                caps: Default::default(),
                mailboxes: vec![
                    mailbox("keep@temp.test", "jwt-1", false),
                    mailbox("deleted@temp.test", "jwt-2", false),
                    mailbox("rotated@temp.test", "jwt-old", false),
                ],
            }),
            ..Default::default()
        };
        let polled = snapshot_temp_jwts(&before);

        let mut after = before.clone();
        after.temp_mail.as_mut().unwrap().mailboxes = vec![
            mailbox("keep@temp.test", "jwt-1", false),
            mailbox("rotated@temp.test", "jwt-new", false),
        ];

        let mut mails = vec![
            mail(Source::Cloud, 1, None),
            mail(Source::Temp, 2, Some("keep@temp.test")),
            mail(Source::Temp, 3, Some("deleted@temp.test")),
            mail(Source::Temp, 4, Some("rotated@temp.test")),
        ];
        filter_live_temp_mails(&mut mails, &after, &polled);
        let ids: Vec<i64> = mails.iter().map(|m| m.id).collect();
        assert_eq!(ids, vec![1, 2]);
    }
}
