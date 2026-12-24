//! 祈愿历史 URL 来源：游戏 webCaches 缓存、手动粘贴 URL。

use std::fs;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;

#[derive(Debug, Clone)]
pub struct GachaQuery {
    pub params: Vec<(String, String)>,
    pub is_oversea: bool,
}

impl GachaQuery {
    pub fn to_query_string(&self) -> String {
        encode_params(&self.params)
    }

    pub fn with_type_and_end(&self, gacha_type: i32, end_id: i64, size: usize) -> String {
        let mut params = self.params.clone();
        set_param(&mut params, "gacha_type", &gacha_type.to_string());
        set_param(&mut params, "size", &size.to_string());
        set_param(&mut params, "end_id", &end_id.to_string());
        encode_params(&params)
    }
}

pub fn parse_query(input: &str) -> Vec<(String, String)> {
    input
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => (key.to_owned(), value.to_owned()),
            None => (pair.to_owned(), String::new()),
        })
        .collect()
}

pub fn set_param(params: &mut Vec<(String, String)>, key: &str, value: &str) {
    for (existing_key, existing_value) in params.iter_mut() {
        if existing_key.eq_ignore_ascii_case(key) {
            *existing_value = value.to_owned();
            return;
        }
    }
    params.push((key.to_owned(), value.to_owned()));
}

pub fn encode_params(params: &[(String, String)]) -> String {
    params
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// 从游戏目录的 `webCaches/<版本>/Cache/Cache_Data/data_2` 提取最新的祈愿 URL。
pub fn webcache_query(game_exe: &Path) -> Result<GachaQuery> {
    let game_dir = game_exe
        .parent()
        .ok_or_else(|| anyhow!("无效的游戏路径"))?;
    let file_name = game_exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_uppercase();
    let is_oversea = file_name == "GENSHINIMPACT.EXE";
    let data_dir_name = if is_oversea {
        "GenshinImpact_Data"
    } else {
        "YuanShen_Data"
    };

    let web_caches = game_dir.join(data_dir_name).join("webCaches");
    if !web_caches.is_dir() {
        bail!("未找到游戏缓存目录，请确认游戏路径正确，并在游戏内打开过一次「祈愿历史记录」页面。");
    }

    let version_regex = Regex::new(r"^[1-9]\d*\.\d+\.\d+\.\d+$")?;
    let latest = fs::read_dir(&web_caches)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if version_regex.is_match(&name) {
                let parsed = parse_version_key(&name);
                Some((parsed, entry.path()))
            } else {
                None
            }
        })
        .max_by_key(|(key, _)| *key)
        .map(|(_, path)| path)
        .unwrap_or_else(|| web_caches.clone());

    let cache_file = latest.join("Cache").join("Cache_Data").join("data_2");
    if !cache_file.is_file() {
        bail!("未找到游戏记录缓存，请先在游戏内打开一次「祈愿历史记录」页面。");
    }

    let bytes = fs::read(&cache_file).context("读取游戏记录缓存失败，请检查文件权限")?;

    let needle: &[u8] = if is_oversea {
        b"https://gs.hoyoverse.com/genshin/event/e20190909gacha"
    } else {
        b"https://webstatic.mihoyo.com/hk4e/event/e20190909gacha"
    };

    let index = find_last(&bytes, needle)
        .ok_or_else(|| anyhow!("未找到祈愿记录，请先在游戏内打开一次「祈愿历史记录」页面"))?;
    let tail = &bytes[index..];
    let end = tail.iter().position(|&byte| byte == 0).unwrap_or(tail.len());
    let url = String::from_utf8_lossy(&tail[..end]);
    let query_part = url
        .split('?')
        .nth(1)
        .ok_or_else(|| anyhow!("读取到的记录链接不完整，请重新在游戏内打开一次「祈愿历史记录」页面"))?;
    let mut params = parse_query(query_part);

    let authkey = params
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("authkey"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    if authkey.is_empty() {
        bail!("记录链接已失效，请重新在游戏内打开一次「祈愿历史记录」页面");
    }

    set_param(&mut params, "lang", "zh-cn");

    Ok(GachaQuery {
        params,
        is_oversea,
    })
}

/// 用户手动粘贴的祈愿历史页面 URL。
pub fn manual_query(url: &str) -> Result<GachaQuery> {
    let mut text = url.trim();
    if let Some(index) = text.find('#') {
        text = &text[..index];
    }
    let query_part = match text.find('?') {
        Some(index) => &text[index + 1..],
        None => text,
    };
    let query_part = query_part
        .split_whitespace()
        .next()
        .unwrap_or(query_part);

    let mut params = parse_query(query_part);
    let auth_appid = params
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("auth_appid"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    if auth_appid != "webview_gacha" {
        bail!("链接不完整，请复制游戏内「祈愿历史记录」页面的完整链接");
    }
    let authkey = params
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("authkey"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    if authkey.is_empty() {
        bail!("链接不完整，请复制游戏内「祈愿历史记录」页面的完整链接");
    }

    set_param(&mut params, "lang", "zh-cn");
    let is_oversea = encode_params(&params)
        .to_ascii_lowercase()
        .contains("region=os_");

    Ok(GachaQuery {
        params,
        is_oversea,
    })
}

fn parse_version_key(text: &str) -> (u64, u64, u64, u64) {
    let mut parts = text
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn find_last(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn manual_query_parses_url_and_forces_lang() {
        let url = "https://webstatic.mihoyo.com/hk4e/event/e20190909gacha-v2/?win_mode=fullscreen&authkey_ver=1&sign_type=2&auth_appid=webview_gacha&authkey=abc%2Bdef&game_biz=hk4e_cn&region=cn_gf01#/log";
        let query = manual_query(url).unwrap();
        assert!(!query.is_oversea);
        assert!(query
            .params
            .iter()
            .any(|(key, value)| key == "authkey" && value == "abc%2Bdef"));
        assert!(query
            .params
            .iter()
            .any(|(key, value)| key == "lang" && value == "zh-cn"));
        let encoded = query.with_type_and_end(301, 12345, 20);
        assert!(encoded.contains("gacha_type=301"));
        assert!(encoded.contains("end_id=12345"));
        assert!(encoded.contains("size=20"));

        assert!(manual_query("https://example.com/?foo=1").is_err());
    }

    #[test]
    fn webcache_query_extracts_latest_url() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("citlali-webcache-{nanos}"));
        let data_dir = root.join("YuanShen_Data").join("webCaches");
        let cache_dir = data_dir
            .join("6.7.0.0")
            .join("Cache")
            .join("Cache_Data");
        std::fs::create_dir_all(&cache_dir).unwrap();
        let exe = root.join("YuanShen.exe");
        std::fs::write(&exe, b"").unwrap();
        let url = b"https://webstatic.mihoyo.com/hk4e/event/e20190909gacha-v2/?authkey=test123&auth_appid=webview_gacha&region=cn_gf01\0junk";
        std::fs::write(cache_dir.join("data_2"), url).unwrap();

        let query = webcache_query(&exe).unwrap();
        assert!(!query.is_oversea);
        assert!(query
            .params
            .iter()
            .any(|(key, value)| key == "authkey" && value == "test123"));
        assert!(query
            .params
            .iter()
            .any(|(key, value)| key == "lang" && value == "zh-cn"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
