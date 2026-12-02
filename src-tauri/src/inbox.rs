use crate::{
    adapters::{cloud_mail, temp_mail, Source, UnifiedMail},
    config::{BoxInfo, Store, Temp},
    http::Http,
};
use serde::Serialize;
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
}

pub(crate) async fn temp_pages(
    http: &Http,
    site: &Temp,
    only_address: Option<&str>,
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
        .filter(|b| !b.info.invalid && only_address.map_or(true, |a| a == b.info.address))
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
    })
}
