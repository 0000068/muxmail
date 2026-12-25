pub mod cloud_mail;
pub mod temp_mail;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Cloud,
    Temp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MailDirection {
    #[default]
    Incoming,
    Outgoing,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub filename: String,
    pub key: Option<String>,
    pub size: u64,
    pub mime_type: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedMail {
    pub source: Source,
    pub id: i64,
    pub account_id: Option<i64>,
    pub temp_address: Option<String>,
    pub sender: String,
    pub sender_address: String,
    pub recipient: String,
    pub subject: String,
    pub text: String,
    pub html: String,
    pub unread: bool,
    pub code: String,
    pub auth_link: String,
    pub timestamp_ms: i64,
    pub date: String,
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub send_status: Option<i64>,
    #[serde(default)]
    pub send_error: String,
    #[serde(default)]
    pub direction: MailDirection,
}

fn string(row: &Value, field: &str) -> String {
    row[field].as_str().unwrap_or("").to_owned()
}
fn items<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    row[field].as_array().into_iter().flatten()
}

// SQLite CURRENT_TIMESTAMP is UTC, never the computer's current time zone.
fn timestamp(raw: &str) -> (String, i64) {
    fn parse(raw: &str) -> Option<(String, i64)> {
        let raw = raw.trim().trim_end_matches('Z');
        if !raw.is_ascii() || raw.len() < 19 {
            return None;
        }
        let (y, m, d, h, min, s): (i64, i64, i64, i64, i64, i64) = (
            raw[0..4].parse().ok()?,
            raw[5..7].parse().ok()?,
            raw[8..10].parse().ok()?,
            raw[11..13].parse().ok()?,
            raw[14..16].parse().ok()?,
            raw[17..19].parse().ok()?,
        );
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let days_in_month = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if !(1..=12).contains(&m)
            || !(1..=days_in_month[m as usize - 1]).contains(&d)
            || !(0..24).contains(&h)
            || !(0..60).contains(&min)
            || !(0..60).contains(&s)
            || !matches!(&raw[10..11], " " | "T")
        {
            return None;
        }
        let fraction = match raw.get(19..) {
            Some("") => 0,
            Some(f) if f.starts_with('.') && f[1..].bytes().all(|b| b.is_ascii_digit()) => {
                format!("{:0<3}", &f[1..f.len().min(4)])
                    .parse::<i64>()
                    .ok()?
            }
            _ => return None,
        };
        let year = if m <= 2 { y - 1 } else { y };
        let era = year.div_euclid(400);
        let yo = year - era * 400;
        let shifted = if m > 2 { m - 3 } else { m + 9 };
        let days =
            era * 146097 + yo * 365 + yo / 4 - yo / 100 + (153 * shifted + 2) / 5 + d - 1 - 719468;
        Some((
            format!("{}Z", raw.replace(' ', "T")),
            (((days * 24 + h) * 60 + min) * 60 + s) * 1000 + fraction,
        ))
    }
    parse(raw).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::timestamp;

    #[test]
    fn parses_sqlite_utc_and_iso_timestamps() {
        let (date, ms) = timestamp("2026-12-02 05:30:00");
        assert_eq!(date, "2026-12-02T05:30:00Z");
        assert_eq!(ms, 1_796_189_400_000);

        let (date_ms, ms_frac) = timestamp("2026-12-02T05:30:00.45Z");
        assert_eq!(date_ms, "2026-12-02T05:30:00.45Z");
        assert_eq!(ms_frac, 1_796_189_400_450);
    }

    #[test]
    fn validates_leap_years_and_rejects_invalid_dates() {
        assert!(timestamp("2024-02-29 12:00:00").1 > 0);
        assert_eq!(timestamp("2025-02-29 12:00:00"), (String::new(), 0));
        assert_eq!(timestamp("2026-13-01 00:00:00"), (String::new(), 0));
        assert_eq!(timestamp("not-a-date"), (String::new(), 0));
    }
}
