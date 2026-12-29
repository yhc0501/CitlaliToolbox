//! 原神兑换码数据：国服来自 BetterGI 社区维护的 codes.json，国际服来自 hoyo-codes 服务。

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use chrono::NaiveDate;
use md5::Digest;
use serde::{Deserialize, Serialize};

const CN_URL: &str = "https://cnb.cool/bettergi/genshin-redeem-code/-/git/raw/main/codes.json";
const OS_URL: &str = "https://hoyo-codes.seria.moe/codes?game=genshin";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RedeemCode {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub codes: Vec<String>,
    #[serde(default)]
    pub valid: String,
}

#[derive(Debug, Deserialize)]
struct HoyoCodesResponse {
    #[serde(default)]
    codes: Vec<HoyoCodeItem>,
}

#[derive(Debug, Deserialize)]
struct HoyoCodeItem {
    #[serde(default)]
    code: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    rewards: String,
}

/// 拉取当前区服的兑换码列表。
pub fn fetch(oversea: bool) -> Result<Vec<RedeemCode>> {
    let text = http_get(if oversea { OS_URL } else { CN_URL })?;
    if oversea {
        parse_os(&text)
    } else {
        parse_cn(&text)
    }
}

fn http_get(url: &str) -> Result<String> {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent = config.new_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .header("Accept", "application/json")
        .call()
        .map_err(|error| anyhow!("请求兑换码失败: {error}"))?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|error| anyhow!("读取兑换码响应失败: {error}"))
}

fn parse_cn(text: &str) -> Result<Vec<RedeemCode>> {
    let items: Vec<RedeemCode> = serde_json::from_str(text).context("解析国服兑换码失败")?;
    Ok(items
        .into_iter()
        .map(|mut item| {
            item.codes.retain(|code| !code.trim().is_empty());
            item
        })
        .filter(|item| !item.codes.is_empty())
        .collect())
}

fn parse_os(text: &str) -> Result<Vec<RedeemCode>> {
    let response: HoyoCodesResponse = serde_json::from_str(text).context("解析国际服兑换码失败")?;
    Ok(response
        .codes
        .into_iter()
        .filter(|item| item.status.eq_ignore_ascii_case("OK") && !item.code.trim().is_empty())
        .map(|item| {
            let rewards = item.rewards.trim();
            RedeemCode {
                title: if rewards.is_empty() {
                    "国际服兑换码".to_owned()
                } else {
                    rewards.to_owned()
                },
                codes: vec![item.code.trim().to_owned()],
                ..Default::default()
            }
        })
        .collect())
}

/// 计算兑换码集合的指纹，用于检测是否有新兑换码。
pub fn fingerprint(items: &[RedeemCode]) -> String {
    let mut parts: Vec<String> = items
        .iter()
        .map(|item| {
            let mut codes = item.codes.clone();
            codes.sort();
            format!(
                "{}|{}|{}|{}",
                item.title.trim(),
                codes.join(","),
                item.valid.trim(),
                item.time.trim()
            )
        })
        .collect();
    parts.sort();
    let joined = parts.join(";");
    let mut hasher = md5::Md5::new();
    hasher.update(joined.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 从 `valid`（或 `time`）字段中解析有效期日期。
pub fn parse_valid_date(value: &str) -> Option<NaiveDate> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let pattern = regex::Regex::new(r"(\d{4})[-/](\d{1,2})[-/](\d{1,2})").ok()?;
    let caps = pattern.captures(trimmed)?;
    let year: i32 = caps.get(1)?.as_str().parse().ok()?;
    let month: u32 = caps.get(2)?.as_str().parse().ok()?;
    let day: u32 = caps.get(3)?.as_str().parse().ok()?;
    NaiveDate::from_ymd_opt(year, month, day)
}

/// 兑换码是否已过期（无法解析有效期时视为未过期）。
pub fn is_expired(item: &RedeemCode, today: NaiveDate) -> bool {
    parse_valid_date(&item.valid)
        .map(|date| date < today)
        .unwrap_or(false)
}

/// 有效期的剩余时间提示；已过期返回 None。
pub fn remaining_text(item: &RedeemCode, today: NaiveDate) -> Option<String> {
    let valid = parse_valid_date(&item.valid)?;
    let days = (valid - today).num_days();
    if days < 0 {
        None
    } else if days == 0 {
        Some("今天到期".to_owned())
    } else {
        Some(format!("剩余 {days} 天"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cn_codes() {
        let text = r#"[
            {"title":"版本前瞻","content":"原石*100","time":"2026-12-04 19:39","codes":["AAA","BBB"],"valid":"2026-12-07"},
            {"title":"空码","content":"","time":"","codes":["  "],"valid":""}
        ]"#;
        let items = parse_cn(text).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "版本前瞻");
        assert_eq!(items[0].codes, vec!["AAA", "BBB"]);
        assert_eq!(items[0].valid, "2026-12-07");
    }

    #[test]
    fn parses_os_codes_and_filters_status() {
        let text = r#"{"codes":[
            {"id":1,"code":"HAPPY","status":"OK","game":"genshin","rewards":"Mora*20000"},
            {"id":2,"code":"OLD","status":"INVALID","rewards":""},
            {"id":3,"code":"NORE","status":"OK","rewards":""}
        ]}"#;
        let items = parse_os(text).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Mora*20000");
        assert_eq!(items[0].codes, vec!["HAPPY"]);
        assert_eq!(items[1].title, "国际服兑换码");
    }

    #[test]
    #[ignore = "需要联网，手动运行验证兑换码拉取"]
    fn fetches_online() {
        let cn = fetch(false).expect("国服兑换码拉取失败");
        assert!(!cn.is_empty());
        let os = fetch(true).expect("国际服兑换码拉取失败");
        assert!(!os.is_empty());
    }

    #[test]
    fn fingerprint_detects_new_codes() {
        let mut first = RedeemCode {
            title: "版本前瞻".to_owned(),
            codes: vec!["AAA".to_owned(), "BBB".to_owned()],
            valid: "2026-12-31".to_owned(),
            ..Default::default()
        };
        let base = fingerprint(&[first.clone()]);
        // 顺序无关
        let mut reordered = first.clone();
        reordered.codes = vec!["BBB".to_owned(), "AAA".to_owned()];
        assert_eq!(base, fingerprint(&[reordered]));
        // 新增兑换码后指纹变化
        first.codes.push("CCC".to_owned());
        assert_ne!(base, fingerprint(&[first]));
    }

    #[test]
    fn computes_validity() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        let mut item = RedeemCode {
            valid: "2026-12-31".to_owned(),
            ..Default::default()
        };
        assert_eq!(remaining_text(&item, today).as_deref(), Some("剩余 2 天"));
        assert!(!is_expired(&item, today));

        item.valid = "2026-12-29".to_owned();
        assert_eq!(remaining_text(&item, today).as_deref(), Some("今天到期"));

        item.valid = "2026-12-01".to_owned();
        assert_eq!(remaining_text(&item, today), None);
        assert!(is_expired(&item, today));

        item.valid = String::new();
        assert_eq!(remaining_text(&item, today), None);
        assert!(!is_expired(&item, today));
    }
}
