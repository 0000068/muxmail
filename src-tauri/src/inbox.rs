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
) -> (Vec<UnifiedMail>, Vec<(String, String)>, Vec<ServiceError>) {
    let (mut mails, mut invalid, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    let mut boxes: Vec<_> = site.mailboxes.iter().filter(|b| !b.info.invalid).collect();
    boxes.sort_by_key(|b| std::cmp::Reverse(b.info.created_at));
    // Bound simultaneous requests without silently omitting older mailboxes.
    for batch in boxes.chunks(4) {
        let mut tasks = JoinSet::new();
        for &b in batch {
            let (http, url, pw, b) = (
                http.clone(),
                site.url.clone(),
                site.site_password.clone(),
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
                Ok((b, Ok(temp_mail::BoxPage::Invalid))) => {
                    errors.push(ServiceError {
                        source: Source::Temp,
                        address: Some(b.info.address.clone()),
                        message: "凭证已失效，可重新导入".into(),
                    });
                    invalid.push((b.info.address, b.jwt));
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
    (mails, invalid, errors)
}

pub async fn fetch(
    store: &Store,
    http: &Http,
    id: Option<i64>,
    kind: u8,
    cursor: i64,
    search: String,
) -> Result<Inbox, String> {
    if kind > 1 || cursor < 0 || id.is_some_and(|n| n < 0) {
        return Err("无效的邮件筛选条件".into());
    }
    let cfg = store.read();
    let (cloud, temp) = tokio::join!(
        async {
            if let Some(c) = &cfg.cloud_mail {
                Some(cloud_mail::page(http, c, id, kind, cursor, search.trim()).await)
            } else {
                None
            }
        },
        async {
            if let Some(t) = &cfg.temp_mail {
                temp_pages(http, t).await
            } else {
                Default::default()
            }
        }
    );
    let (mails, invalid, errors) = temp;
    let mut out = Inbox {
        mails,
        errors,
        ..Default::default()
    };
    match cloud {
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
            if current.temp_epoch == cfg.temp_epoch {
                if let Some(t) = &mut current.temp_mail {
                    for b in &mut t.mailboxes {
                        if invalid
                            .iter()
                            .any(|(a, j)| a == &b.info.address && j == &b.jwt)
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
    if current.cloud_epoch != cfg.cloud_epoch || current.temp_epoch != cfg.temp_epoch {
        return Err("连接已改变，请刷新列表".into());
    }
    if let Some(t) = current.temp_mail {
        out.temp_mailboxes = t.mailboxes.into_iter().map(|b| b.info).collect();
    }
    out.mails
        .sort_by_key(|m| std::cmp::Reverse((m.timestamp_ms, m.id)));
    Ok(out)
}
