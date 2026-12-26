//! 解析内置的 `genshin_metadata.json`：角色、武器与祈愿卡池事件。

use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use serde::Deserialize;

use crate::assets;

#[derive(Clone, Debug)]
pub struct ItemInfo {
    pub id: u32,
    pub name: String,
    pub icon: String,
    /// 对应 QualityType：1 白 2 绿 3 蓝 4 紫 5 橙
    pub quality: u8,
    pub is_avatar: bool,
}

#[derive(Clone, Debug)]
pub struct GachaEvent {
    pub name: String,
    pub version: String,
    pub order: u32,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub gacha_type: u32,
    pub up_orange: Vec<u32>,
    pub up_purple: Vec<u32>,
}

#[derive(Clone, Default)]
pub struct Metadata {
    pub items: HashMap<u32, ItemInfo>,
    pub avatar_names: HashMap<String, ItemInfo>,
    pub weapon_names: HashMap<String, ItemInfo>,
    pub gacha_events: Vec<GachaEvent>,
}

impl Metadata {
    pub fn load_bundled() -> Result<Self> {
        Self::parse_json(assets::METADATA_JSON)
    }

    pub fn parse_json(bytes: &[u8]) -> Result<Self> {
        let data: MetadataFile = serde_json::from_slice(bytes).context("解析元数据 JSON 失败")?;

        let mut meta = Metadata::default();

        for avatar in data.avatars {
            if avatar.id == 0 || avatar.name.is_empty() {
                continue;
            }
            let item = ItemInfo {
                id: avatar.id,
                name: avatar.name,
                icon: avatar.icon,
                quality: avatar.quality as u8,
                is_avatar: true,
            };
            meta.avatar_names.insert(item.name.clone(), item.clone());
            meta.items.insert(item.id, item);
        }

        for weapon in data.weapons {
            if weapon.id == 0 || weapon.name.is_empty() {
                continue;
            }
            let item = ItemInfo {
                id: weapon.id,
                name: weapon.name,
                icon: weapon.icon,
                quality: weapon.quality as u8,
                is_avatar: false,
            };
            meta.weapon_names.insert(item.name.clone(), item.clone());
            meta.items.insert(item.id, item);
        }

        for event in data.gacha_events {
            let from = parse_event_time(&event.from);
            let to = parse_event_time(&event.to);
            meta.gacha_events.push(GachaEvent {
                name: event.name,
                version: event.version,
                order: event.order,
                from,
                to,
                gacha_type: event.gacha_type,
                up_orange: event.up_orange,
                up_purple: event.up_purple,
            });
        }

        meta.gacha_events.sort_by_key(|event| event.from);

        Ok(meta)
    }

    pub fn resolve_item_id(&self, name: &str, item_type: &str) -> Option<u32> {
        match item_type {
            "角色" => self.avatar_names.get(name).map(|item| item.id),
            "武器" => self.weapon_names.get(name).map(|item| item.id),
            _ => None,
        }
    }

    pub fn item(&self, id: u32) -> Option<&ItemInfo> {
        self.items.get(&id)
    }

    /// 找出包含该时间的祈愿活动（按 GachaType 匹配）。
    pub fn event_for(&self, gacha_type: u32, time: DateTime<Utc>) -> Option<&GachaEvent> {
        self.gacha_events
            .iter()
            .filter(|event| event.gacha_type == gacha_type && event.from <= time && time <= event.to)
            .max_by_key(|event| event.from)
    }

    pub fn is_up_orange(&self, gacha_type: u32, time: DateTime<Utc>, item_id: u32) -> Option<bool> {
        let event = self.event_for(gacha_type, time)?;
        if event.up_orange.is_empty() && event.up_purple.is_empty() {
            return None;
        }
        Some(event.up_orange.contains(&item_id))
    }
}

fn parse_event_time(wire: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(wire)
        .map(|value| value.with_timezone(&Utc))
        .unwrap_or_else(|_| {
            NaiveDateTime::parse_from_str(wire.trim_end_matches('Z'), "%Y-%m-%dT%H:%M:%S%.f")
                .map(|naive| Utc.from_utc_datetime(&naive))
                .unwrap_or_else(|_| Utc.timestamp_opt(0, 0).single().unwrap_or_default())
        })
}

#[derive(Deserialize)]
struct MetadataFile {
    avatars: Vec<AvatarWire>,
    weapons: Vec<WeaponWire>,
    #[serde(default)]
    gacha_events: Vec<GachaEventWire>,
}

#[derive(Deserialize)]
struct AvatarWire {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    quality: i32,
}

#[derive(Deserialize)]
struct WeaponWire {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    quality: i32,
}

#[derive(Deserialize)]
struct GachaEventWire {
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    order: u32,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
    #[serde(default)]
    gacha_type: u32,
    #[serde(default)]
    up_orange: Vec<u32>,
    #[serde(default)]
    up_purple: Vec<u32>,
}

/// 将区域时间偏移转换为固定时区。
pub fn region_fixed_offset(region: &str) -> FixedOffset {
    let hours = match region {
        "os_usa" => -5,
        "os_euro" => 1,
        _ => 8,
    };
    FixedOffset::east_opt(hours * 3600).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap())
}

/// 解析祈愿 API 返回的 `yyyy-MM-dd HH:mm:ss`（区域本地时间）为 UTC。
pub fn parse_server_time(time: &str, offset: FixedOffset) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(time.trim(), "%Y-%m-%d %H:%M:%S").ok()?;
    offset
        .from_local_datetime(&naive)
        .single()
        .map(|value| value.with_timezone(&Utc))
}
