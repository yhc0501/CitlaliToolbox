//! UIGF v4.0 / v4.2 与 v2.x/v3.x 旧格式的导入导出。

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::gacha::db::{Archive, Database, GachaItem};
use crate::gacha::metadata::Metadata;

pub const UIGF_APP_NAME: &str = "CitlaliToolbox";

pub fn infer_timezone(uid: &str) -> i64 {
    match uid.chars().next() {
        Some('6') => -5,
        Some('7') => 1,
        _ => 8,
    }
}

fn format_local_time(time: DateTime<Utc>, timezone_hours: i64) -> String {
    let offset = FixedOffset::east_opt((timezone_hours * 3600) as i32)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    time.with_timezone(&offset)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

fn item_to_uigf(item: &GachaItem, metadata: &Metadata, timezone_hours: i64) -> Value {
    let (name, item_type, rank_type) = match metadata.item(item.item_id) {
        Some(info) => (
            info.name.clone(),
            if info.is_avatar { "角色" } else { "武器" }.to_owned(),
            info.quality.to_string(),
        ),
        None => (
            format!("未知物品 {}", item.item_id),
            if item.item_id.to_string().len() == 8 {
                "角色"
            } else {
                "武器"
            }
            .to_owned(),
            "3".to_owned(),
        ),
    };

    json!({
        "gacha_type": item.gacha_type.to_string(),
        "item_id": item.item_id.to_string(),
        "count": "1",
        "time": format_local_time(item.time, timezone_hours),
        "name": name,
        "item_type": item_type,
        "rank_type": rank_type,
        "id": item.id.to_string(),
        "uigf_gacha_type": item.query_type.to_string(),
    })
}

/// 导出指定 UID 为 UIGF v4.2 JSON。
pub fn export_uigf_v4(db: &Database, metadata: &Metadata, uids: &[String]) -> Result<String> {
    let mut entries = Vec::new();
    for uid in uids {
        let Some(archive) = db.archive_by_uid(uid)? else {
            continue;
        };
        let items = db.items(&archive.inner_id)?;
        let timezone = infer_timezone(uid);
        let list: Vec<Value> = items
            .iter()
            .map(|item| item_to_uigf(item, metadata, timezone))
            .collect();

        entries.push(json!({
            "uid": uid,
            "timezone": timezone,
            "lang": "zh-cn",
            "list": list,
        }));
    }

    let root = json!({
        "info": {
            "export_timestamp": Utc::now().timestamp(),
            "export_app": UIGF_APP_NAME,
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "version": "v4.2",
        },
        "hk4e": entries,
        "hk4e_ugc": [],
    });

    Ok(serde_json::to_string_pretty(&root)?)
}

/// 导出单个 UID 为 UIGF v3.0 旧格式 JSON。
pub fn export_uigf_v3(db: &Database, metadata: &Metadata, uid: &str) -> Result<String> {
    let archive = db
        .archive_by_uid(uid)?
        .ok_or_else(|| anyhow!("未找到 UID {uid} 的祈愿档案"))?;
    let items = db.items(&archive.inner_id)?;
    let timezone = infer_timezone(uid);
    let list: Vec<Value> = items
        .iter()
        .map(|item| item_to_uigf(item, metadata, timezone))
        .collect();

    let root = json!({
        "info": {
            "uid": uid,
            "export_timestamp": Utc::now().timestamp(),
            "export_time": chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            "export_app": UIGF_APP_NAME,
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "uigf_version": "v3.0",
            "region_time_zone": timezone,
        },
        "list": list,
    });

    Ok(serde_json::to_string_pretty(&root)?)
}

#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub uids: Vec<String>,
    pub imported: usize,
    pub skipped: usize,
    pub message: String,
}

struct RawUigfItem {
    gacha_type: i32,
    query_type: i32,
    item_id: u32,
    time: DateTime<Utc>,
    id: i64,
}

/// 导入 UIGF JSON（支持 v2.x/v3.x 旧格式与 v4.0/v4.1/v4.2）。
pub fn import_uigf(db: &mut Database, text: &str) -> Result<ImportSummary> {
    let value: Value = serde_json::from_str(text).context("导入的文件格式不正确")?;

    let mut raw_entries: Vec<(String, i64, Vec<Value>)> = Vec::new();

    if let Some(hk4e) = value.get("hk4e").and_then(Value::as_array) {
        for entry in hk4e {
            let uid = json_text(entry.get("uid"));
            let timezone = entry
                .get("timezone")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| infer_timezone(&uid));
            let list = entry
                .get("list")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            raw_entries.push((uid, timezone, list));
        }
    } else if let Some(list) = value.get("list").and_then(Value::as_array) {
        let info = value.get("info").cloned().unwrap_or(Value::Null);
        let uid = json_text(info.get("uid"));
        let timezone = info
            .get("region_time_zone")
            .and_then(Value::as_i64)
            .unwrap_or_else(|| infer_timezone(&uid));
        raw_entries.push((uid, timezone, list.clone()));
    } else {
        bail!("无法识别导入文件的格式");
    }

    let mut summary = ImportSummary::default();

    for (uid, timezone, list) in raw_entries {
        if uid.is_empty() {
            summary.skipped += list.len();
            continue;
        }
        let offset = FixedOffset::east_opt((timezone * 3600) as i32)
            .ok_or_else(|| anyhow!("无效的时区偏移: {timezone}"))?;

        let mut parsed: Vec<RawUigfItem> = Vec::new();
        for raw in &list {
            let item_id = json_u32(raw.get("item_id")).unwrap_or(0);
            if item_id == 0 {
                bail!("导入文件中存在无法识别的记录，请检查文件是否完整");
            }
            let gacha_type = json_i32(raw.get("gacha_type")).unwrap_or(0);
            let query_type = json_i32(raw.get("uigf_gacha_type"))
                .unwrap_or_else(|| crate::gacha::api::to_query_type(gacha_type));
            let id = json_i64(raw.get("id")).unwrap_or(0);
            let time_text = json_text(raw.get("time"));
            let naive = NaiveDateTime::parse_from_str(time_text.trim(), "%Y-%m-%d %H:%M:%S")
                .with_context(|| format!("无法解析时间: {time_text}"))?;
            let Some(time) = offset
                .from_local_datetime(&naive)
                .single()
                .map(|value| value.with_timezone(&Utc))
            else {
                bail!("无效的本地时间: {time_text}");
            };

            parsed.push(RawUigfItem {
                gacha_type,
                query_type,
                item_id,
                time,
                id,
            });
        }

        let archive: Archive = db.get_or_create_archive(&uid)?;
        let mut grouped: BTreeMap<i32, Vec<RawUigfItem>> = BTreeMap::new();
        for item in parsed {
            grouped.entry(item.query_type).or_default().push(item);
        }

        let mut archive_imported = 0usize;
        for (query_type, items) in grouped {
            let trim_id = db.oldest_id(&archive.inner_id, query_type)?;
            let mut to_insert: Vec<GachaItem> = items
                .into_iter()
                .filter(|item| item.id < trim_id)
                .map(|item| GachaItem {
                    inner_id: Uuid::new_v4().to_string(),
                    archive_id: archive.inner_id.clone(),
                    gacha_type: item.gacha_type,
                    query_type: item.query_type,
                    item_id: item.item_id,
                    time: item.time,
                    id: item.id,
                })
                .collect();
            to_insert.sort_by(|a, b| b.id.cmp(&a.id));
            if !to_insert.is_empty() {
                let count = to_insert.len();
                db.insert_items(&to_insert)?;
                archive_imported += count;
            }
        }

        summary.imported += archive_imported;
        summary.uids.push(uid);
    }

    summary.message = format!(
        "导入完成：UID {}，新增 {} 条记录",
        summary.uids.join("、"),
        summary.imported
    );
    Ok(summary)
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
        None => None,
        _ => None,
    }
}

fn json_i32(value: Option<&Value>) -> Option<i32> {
    json_i64(value).and_then(|value| i32::try_from(value).ok())
}

fn json_u32(value: Option<&Value>) -> Option<u32> {
    json_i64(value).and_then(|value| u32::try_from(value).ok())
}
