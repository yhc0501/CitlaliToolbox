//! 祈愿历史 API 拉取与合并入库。

use std::thread;
use std::time::Duration;

use serde_json::Value;
use uuid::Uuid;

use crate::gacha::db::{Database, GachaItem};
use crate::gacha::metadata::{parse_server_time, region_fixed_offset, Metadata};
use crate::gacha::query::GachaQuery;

pub const QUERY_TYPES: [i32; 5] = [100, 200, 301, 302, 500];
const PAGE_SIZE: usize = 20;

const ENDPOINT_CN: &str = "https://public-operation-hk4e.mihoyo.com/gacha_info/api/getGachaLog";
const ENDPOINT_OVERSEA: &str =
    "https://public-operation-hk4e-sg.hoyoverse.com/gacha_info/api/getGachaLog";

#[derive(Debug, Clone, Default)]
pub struct RefreshOutcome {
    pub added: usize,
    pub uid: Option<String>,
    pub authkey_valid: bool,
    pub message: String,
}

struct ApiItem {
    uid: String,
    gacha_type: i32,
    item_id_raw: String,
    time: String,
    name: String,
    item_type: String,
    id: i64,
}

struct ApiPage {
    list: Vec<ApiItem>,
    region: String,
}

pub fn refresh_gacha(
    db: &mut Database,
    metadata: &Metadata,
    query: &GachaQuery,
    lazy: bool,
    mut progress: impl FnMut(&str),
) -> RefreshOutcome {
    let mut outcome = RefreshOutcome {
        authkey_valid: true,
        ..Default::default()
    };

    for query_type in QUERY_TYPES {
        progress(&format!("正在拉取卡池 {query_type}…"));
        let mut end_id: i64 = 0;
        let mut collected: Vec<GachaItem> = Vec::new();
        let mut archive_id: Option<String> = None;
        let mut uid: Option<String> = None;
        let mut db_end_id: Option<i64> = None;
        let mut done = false;
        let mut type_count = 0usize;

        while !done {
            let page_query = query.with_type_and_end(query_type, end_id, PAGE_SIZE);
            let page = match fetch_page(&page_query, query.is_oversea) {
                Ok(page) => page,
                Err(FetchError::AuthKey(_message)) => {
                    outcome.authkey_valid = false;
                    outcome.message = "记录链接已失效，请重新在游戏内打开一次「祈愿历史记录」页面后再试。".to_owned();
                    return outcome;
                }
                Err(FetchError::Other(message)) => {
                    outcome.authkey_valid = true;
                    outcome.message = format!("拉取祈愿记录失败: {message}");
                    return outcome;
                }
            };

            if page.list.is_empty() {
                break;
            }

            let offset = region_fixed_offset(&page.region);
            let item_count = page.list.len();

            for item in page.list {
                if uid.is_none() && !item.uid.is_empty() {
                    uid = Some(item.uid.clone());
                }

                if archive_id.is_none() {
                    let uid_value = uid.clone().unwrap_or_default();
                    if uid_value.is_empty() {
                        outcome.message = "返回的数据不完整，请稍后重试。".to_owned();
                        return outcome;
                    }
                    match db.get_or_create_archive(&uid_value) {
                        Ok(archive) => {
                            archive_id = Some(archive.inner_id.clone());
                            if lazy {
                                db_end_id = Some(db.newest_id(&archive.inner_id, query_type).unwrap_or(0));
                            }
                        }
                        Err(error) => {
                            outcome.message = format!("创建祈愿档案失败: {error}");
                            return outcome;
                        }
                    }
                }

                if lazy && item.id <= db_end_id.unwrap_or(0) {
                    done = true;
                    break;
                }

                let Some(item_id) = metadata.resolve_item_id(&item.name, &item.item_type) else {
                    outcome.message = format!(
                        "元数据中找不到祈愿物品: {} / {}（item_id={}）",
                        item.name, item.item_type, item.item_id_raw
                    );
                    return outcome;
                };

                let Some(time) = parse_server_time(&item.time, offset) else {
                    outcome.message = format!("无法解析祈愿时间: {}", item.time);
                    return outcome;
                };

                let archive_id_value = archive_id.clone().unwrap_or_default();
                collected.push(GachaItem {
                    inner_id: Uuid::new_v4().to_string(),
                    archive_id: archive_id_value,
                    gacha_type: item.gacha_type,
                    query_type,
                    item_id,
                    time,
                    id: item.id,
                });
                end_id = item.id;
                type_count += 1;
            }

            progress(&format!("卡池 {query_type}: 已读取 {type_count} 条"));

            if done || item_count < PAGE_SIZE {
                break;
            }

            // 与 C# 版一致：翻页之间做短暂延迟，避免触发接口限流
            thread::sleep(Duration::from_millis(900));
        }

        if let (Some(archive_id), Some(uid_value)) = (archive_id, uid.clone()) {
            if !collected.is_empty() {
                if !lazy {
                    // 激进模式：用完整拉取结果替换该卡池
                    let _ = db.delete_newer_than(&archive_id, query_type, end_id);
                }
                match db.insert_items(&collected) {
                    Ok(()) => {
                        outcome.added += collected.len();
                        outcome.uid = Some(uid_value);
                    }
                    Err(error) => {
                        outcome.message = format!("写入数据库失败: {error}");
                        return outcome;
                    }
                }
            }
        }

        if outcome.message.is_empty() {
            outcome.message = format!("刷新完成，共新增 {} 条记录", outcome.added);
        }
    }

    outcome
}

enum FetchError {
    AuthKey(String),
    Other(String),
}

fn fetch_page(query: &str, is_oversea: bool) -> std::result::Result<ApiPage, FetchError> {
    let endpoint = if is_oversea { ENDPOINT_OVERSEA } else { ENDPOINT_CN };
    let url = format!("{endpoint}?{query}");

    let config = ureq::config::Config::builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent = config.new_agent();

    let response = agent
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) CitlaliToolbox/0.1")
        .call()
        .map_err(|error| FetchError::Other(format!("网络请求失败: {error}")))?;

    let mut response = response;
    let value: Value = response
        .body_mut()
        .read_json()
        .map_err(|error| FetchError::Other(format!("解析响应 JSON 失败: {error}")))?;

    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误")
        .to_owned();

    if retcode != 0 {
        return Err(FetchError::AuthKey(format!("{message} (retcode={retcode})")));
    }

    let data = value
        .get("data")
        .ok_or_else(|| FetchError::Other("响应缺少 data 字段".to_owned()))?;
    let region = data
        .get("region")
        .and_then(Value::as_str)
        .unwrap_or("cn_gf01")
        .to_owned();

    let mut list = Vec::new();
    if let Some(items) = data.get("list").and_then(Value::as_array) {
        for item in items {
            let uid = json_text(item.get("uid"));
            let gacha_type = json_i64(item.get("gacha_type"))
                .or_else(|| json_text(item.get("gacha_type")).parse::<i64>().ok())
                .unwrap_or(0) as i32;
            let item_id_raw = json_text(item.get("item_id"));
            let time = json_text(item.get("time"));
            let name = json_text(item.get("name"));
            let item_type = json_text(item.get("item_type"));
            let id = json_i64(item.get("id"))
                .or_else(|| json_text(item.get("id")).parse::<i64>().ok())
                .unwrap_or(0);

            if id == 0 {
                continue;
            }

            list.push(ApiItem {
                uid,
                gacha_type,
                item_id_raw,
                time,
                name,
                item_type,
                id,
            });
        }
    }

    Ok(ApiPage { list, region })
}

fn json_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

fn json_i64(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 将 API 返回的 gacha_type 映射为 UIGF 查询类型（400 → 301 等）。
pub fn to_query_type(gacha_type: i32) -> i32 {
    match gacha_type {
        400 => 301,
        20011 | 20012 | 20021 | 20022 => 2000,
        _ => gacha_type,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "需要联网，手动运行验证 TLS/响应解析"]
    fn endpoint_reachable_and_parses_json() {
        let result = fetch_page("lang=zh-cn&gacha_type=301&size=20&end_id=0", false);
        match result {
            Err(FetchError::AuthKey(message)) => {
                println!("authkey error as expected: {message}");
            }
            Err(FetchError::Other(message)) => panic!("transport/parse failed: {message}"),
            Ok(_) => panic!("expected retcode error without authkey"),
        }
    }
}
