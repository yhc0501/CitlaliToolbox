use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{TimeZone, Utc};

use super::db::{Database, GachaItem};
use super::metadata::Metadata;
use super::stats;
use super::uigf;

fn temp_db_path(name: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("citlali-test-{name}-{nanos}.db"))
}

#[test]
fn metadata_loads_bundled_json() {
    let metadata = Metadata::load_bundled().expect("内置元数据应能加载");
    assert!(
        metadata.items.len() > 100,
        "角色/武器数量过少: {}",
        metadata.items.len()
    );
    assert!(!metadata.gacha_events.is_empty(), "卡池事件为空");
    assert!(metadata.avatar_names.len() > 50);
    assert!(metadata.weapon_names.len() > 50);
    assert!(
        metadata.avatar_names.contains_key("胡桃")
            || metadata.avatar_names.contains_key("神里绫华")
    );
    let orange = metadata
        .items
        .values()
        .filter(|item| item.quality == 5)
        .count();
    assert!(orange > 20, "五星物品数量异常: {orange}");
}

#[test]
fn uigf_roundtrip_import_export() {
    let metadata = Metadata::load_bundled().unwrap();
    let avatar = metadata
        .avatar_names
        .values()
        .find(|item| item.quality == 5)
        .cloned()
        .expect("需要至少一个五星角色");
    let weapon = metadata
        .weapon_names
        .values()
        .find(|item| item.quality == 4)
        .cloned()
        .expect("需要至少一个四星武器");

    let json = format!(
        r#"{{
          "info": {{ "export_timestamp": 1700000000, "export_app": "test", "export_app_version": "1", "version": "v4.2" }},
          "hk4e": [{{
            "uid": "100000001",
            "timezone": 8,
            "lang": "zh-cn",
            "list": [
              {{ "gacha_type": "301", "item_id": "{}", "count": "1", "time": "2024-01-01 10:00:00", "name": "{}", "item_type": "角色", "rank_type": "5", "id": "170000000000000001", "uigf_gacha_type": "301" }},
              {{ "gacha_type": "302", "item_id": "{}", "count": "1", "time": "2024-01-01 10:01:00", "name": "{}", "item_type": "武器", "rank_type": "4", "id": "170000000000000002", "uigf_gacha_type": "302" }}
            ]
          }}]
        }}"#,
        avatar.id, avatar.name, weapon.id, weapon.name
    );

    let path = temp_db_path("uigf");
    let mut db = Database::open(&path).unwrap();
    let summary = uigf::import_uigf(&mut db, &json).unwrap();
    assert_eq!(summary.imported, 2);
    assert_eq!(summary.uids, vec!["100000001".to_owned()]);

    let archives = db.archives().unwrap();
    assert_eq!(archives.len(), 1);
    let items = db.items(&archives[0].inner_id).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].item_id, avatar.id);
    assert_eq!(items[0].query_type, 301);
    assert_eq!(
        items[0].time,
        Utc.with_ymd_and_hms(2024, 1, 1, 2, 0, 0).unwrap()
    );

    let exported = uigf::export_uigf_v4(&db, &metadata, &["100000001".to_owned()]).unwrap();
    let value: serde_json::Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(value["info"]["version"], "v4.2");
    assert_eq!(value["hk4e"][0]["uid"], "100000001");
    assert_eq!(value["hk4e"][0]["list"].as_array().unwrap().len(), 2);
    assert_eq!(value["hk4e"][0]["list"][0]["time"], "2024-01-01 10:00:00");

    // 再次导入同一份数据不应重复插入（id 不早于现有最旧记录）
    let summary2 = uigf::import_uigf(&mut db, &json).unwrap();
    assert_eq!(summary2.imported, 0);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn statistics_basic_pity() {
    let metadata = Metadata::load_bundled().unwrap();
    let orange_avatar = metadata
        .avatar_names
        .values()
        .find(|item| item.quality == 5)
        .cloned()
        .unwrap();
    let purple_weapon = metadata
        .weapon_names
        .values()
        .find(|item| item.quality == 4)
        .cloned()
        .unwrap();

    let archive_id = "archive-1".to_owned();
    let mut items = Vec::new();
    let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
    for index in 0..10 {
        let item_id = if index == 9 {
            orange_avatar.id
        } else if index == 4 {
            purple_weapon.id
        } else {
            // 找一个三星武器
            metadata
                .weapon_names
                .values()
                .find(|item| item.quality == 3)
                .map(|item| item.id)
                .unwrap_or(orange_avatar.id)
        };
        items.push(GachaItem {
            inner_id: format!("item-{index}"),
            archive_id: archive_id.clone(),
            gacha_type: 301,
            query_type: 301,
            item_id,
            time: start + chrono::Duration::minutes(index as i64),
            id: 1000 + index as i64,
        });
    }

    let stats = stats::compute(&metadata, &items);
    assert_eq!(stats.total_pulls, 10);
    assert_eq!(stats.total_orange, 1);
    assert_eq!(stats.avatar.total, 10);
    assert_eq!(stats.avatar.orange, 1);
    assert_eq!(stats.avatar.max_orange, 10);
    assert_eq!(stats.avatar.last_orange, 0);
    assert_eq!(stats.avatar.summaries.len(), 1);
    assert_eq!(stats.avatar.summaries[0].last_pull, 10);
    assert_eq!(stats.avatar.summaries[0].name, orange_avatar.name);
    // 四星记录也会被保留下来，用于柱状图的「展示四星」开关。
    assert_eq!(stats.avatar.four_stars.len(), 1);
    assert_eq!(stats.avatar.four_stars[0].last_pull, 5);
    assert!(stats.avatar.period().contains(" ~ "));

    // 所有物品都属于 301 卡池，其他卡池为空
    assert_eq!(stats.weapon.total, 0);
    assert_eq!(stats.standard.total, 0);
    assert_eq!(stats.orange_avatars.len(), 1);
    assert_eq!(stats.orange_avatars[0].count, 1);
}

#[test]
fn five_star_resets_four_star_pity() {
    let metadata = Metadata::load_bundled().unwrap();
    let orange = metadata
        .avatar_names
        .values()
        .find(|item| item.quality == 5)
        .cloned()
        .unwrap();
    let purple = metadata
        .weapon_names
        .values()
        .find(|item| item.quality == 4)
        .cloned()
        .unwrap();
    let blue = metadata
        .weapon_names
        .values()
        .find(|item| item.quality == 3)
        .cloned()
        .unwrap();
    let archive_id = "archive-1".to_owned();
    let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
    let make = |index: i64, item_id: u32| GachaItem {
        inner_id: format!("item-{index}"),
        archive_id: archive_id.clone(),
        gacha_type: 301,
        query_type: 301,
        item_id,
        time: start + chrono::Duration::minutes(index),
        id: 1000 + index,
    };
    // 五星先出，随后两抽三星，再出四星：四星垫抽应为 3 而不是 4。
    let items = vec![
        make(0, orange.id),
        make(1, blue.id),
        make(2, blue.id),
        make(3, purple.id),
    ];

    let stats = stats::compute(&metadata, &items);
    assert_eq!(stats.avatar.four_stars.len(), 1);
    assert_eq!(stats.avatar.four_stars[0].last_pull, 3);
    assert_eq!(stats.avatar.avg_purple, 3.0);
    assert_eq!(stats.avatar.last_purple, 0);
}

#[test]
fn uigf_v3_legacy_import() {
    let metadata = Metadata::load_bundled().unwrap();
    let avatar = metadata
        .avatar_names
        .values()
        .find(|item| item.quality == 5)
        .cloned()
        .unwrap();
    let json = format!(
        r#"{{
          "info": {{ "uid": "100000002", "region_time_zone": 8, "export_timestamp": 1700000000, "uigf_version": "v3.0" }},
          "list": [
            {{ "gacha_type": "301", "item_id": "{}", "count": "1", "time": "2024-02-01 12:00:00", "name": "{}", "item_type": "角色", "rank_type": "5", "id": "180000000000000001" }},
            {{ "gacha_type": "400", "item_id": "{}", "count": "1", "time": "2024-02-01 12:01:00", "name": "{}", "item_type": "角色", "rank_type": "5", "id": "180000000000000002" }}
          ]
        }}"#,
        avatar.id, avatar.name, avatar.id, avatar.name
    );
    let path = temp_db_path("uigf3");
    let mut db = Database::open(&path).unwrap();
    let summary = uigf::import_uigf(&mut db, &json).unwrap();
    assert_eq!(summary.imported, 2);
    let archive = &db.archives().unwrap()[0];
    let items = db.items(&archive.inner_id).unwrap();
    // 400 应归一化为 301 查询类型
    assert!(items.iter().all(|item| item.query_type == 301));
    let mut v3_export = String::new();
    let metadata2 = metadata.clone();
    v3_export.push_str(&uigf::export_uigf_v3(&db, &metadata2, "100000002").unwrap());
    let value: serde_json::Value = serde_json::from_str(&v3_export).unwrap();
    assert_eq!(value["info"]["uigf_version"], "v3.0");
    assert_eq!(value["list"].as_array().unwrap().len(), 2);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn up_classification_handles_collapsed_banner_and_time_skew() {
    let metadata = Metadata::load_bundled().unwrap();
    // 400 卡池的 UP 角色，历史数据中可能已被归一化为 301
    let inside = Utc.with_ymd_and_hms(2025, 1, 10, 0, 0, 0).unwrap();
    assert_eq!(
        metadata.is_up_orange(301, inside, 10000107),
        Some(true),
        "角色活动祈愿二的 UP 角色应能被识别"
    );
    // 旧数据的 UTC 时间偏早数小时，开池当天的抽取仍应算作当期 UP
    let early = Utc.with_ymd_and_hms(2021, 2, 2, 18, 0, 0).unwrap();
    assert_eq!(
        metadata.is_up_orange(301, early, 10000026),
        Some(true),
        "开池时间前的容差窗口应生效"
    );
    // 常驻五星（七七）不应被误判为 UP
    assert_eq!(metadata.is_up_orange(301, inside, 10000035), Some(false));
}
