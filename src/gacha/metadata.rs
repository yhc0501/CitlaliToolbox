//! 解析 C# 版内置的 `GenshinMetadata.CHS.hutaobin`：
//! 16 字节 IV + AES-256-CBC 加密 + zlib 压缩 + protobuf。

use std::collections::HashMap;
use std::io::Read;

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockDecryptMut, KeyIvInit};
use prost::Message;

use crate::assets;

const AES_KEY_HEX: &str = "f2ca5fcad3cffec1bf94a817366ddf076a88b40f324cebd71e4c2d58ef5786e1";
const AES_IV_LEN: usize = 16;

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
        Self::parse_bundle(assets::METADATA_BUNDLE)
    }

    pub fn parse_bundle(bytes: &[u8]) -> Result<Self> {
        let plain = decode_bundle(bytes).context("解码元数据包失败")?;
        let bundle = MetadataBundle::decode(plain.as_slice()).context("解析元数据 protobuf 失败")?;
        let language = bundle
            .languages
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("元数据包没有语言数据"))?;

        let mut meta = Metadata::default();

        for avatar in language.avatars {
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

        for weapon in language.weapons {
            if weapon.id == 0 || weapon.name.is_empty() {
                continue;
            }
            let item = ItemInfo {
                id: weapon.id,
                name: weapon.name,
                icon: weapon.icon,
                quality: weapon.rank_level as u8,
                is_avatar: false,
            };
            meta.weapon_names.insert(item.name.clone(), item.clone());
            meta.items.insert(item.id, item);
        }

        for event in language.gacha_events {
            let from = parse_event_time(&event.from_wire);
            let to = parse_event_time(&event.to_wire);
            meta.gacha_events.push(GachaEvent {
                name: event.name,
                version: event.version,
                order: event.order,
                from,
                to,
                gacha_type: event.event_type as u32,
                up_orange: event.up_orange_list,
                up_purple: event.up_purple_list,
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

fn decode_bundle(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() < AES_IV_LEN {
        return Err(anyhow!("元数据文件过短"));
    }

    let key = hex_decode(AES_KEY_HEX)?;
    let iv = &bytes[..AES_IV_LEN];
    let mut encrypted = bytes[AES_IV_LEN..].to_vec();

    let decryptor = cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, iv)
        .map_err(|_| anyhow!("AES 参数无效"))?;
    let decrypted = decryptor
        .decrypt_padded_mut::<Pkcs7>(&mut encrypted)
        .map_err(|_| anyhow!("AES 解密失败"))?;

    let mut decoder = flate2::read::ZlibDecoder::new(decrypted);
    let mut output = Vec::with_capacity(decrypted.len() * 4);
    decoder
        .read_to_end(&mut output)
        .context("zlib 解压元数据失败")?;
    Ok(output)
}

fn hex_decode(hex: &str) -> Result<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return Err(anyhow!("无效的十六进制字符串"));
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).map_err(Into::into))
        .collect()
}

#[derive(Clone, PartialEq, Message)]
struct MetadataBundle {
    #[prost(message, optional, tag = "1")]
    version: Option<GameVersion>,
    #[prost(message, optional, tag = "2")]
    info: Option<MetadataInfo>,
    #[prost(message, repeated, tag = "3")]
    languages: Vec<LanguageMetadata>,
}

#[derive(Clone, PartialEq, Message)]
struct GameVersion {
    #[prost(int32, tag = "1")]
    major: i32,
    #[prost(int32, tag = "2")]
    minor: i32,
    #[prost(int32, tag = "3")]
    patch: i32,
}

#[derive(Clone, PartialEq, Message)]
struct MetadataInfo {
    #[prost(string, tag = "1")]
    publisher: String,
    #[prost(string, tag = "2")]
    generated_at: String,
}

#[derive(Clone, PartialEq, Message)]
struct LanguageMetadata {
    #[prost(string, tag = "1")]
    language: String,
    #[prost(message, repeated, tag = "4")]
    avatars: Vec<AvatarWire>,
    #[prost(message, repeated, tag = "7")]
    byd_materials: Vec<BydMaterialWire>,
    #[prost(message, repeated, tag = "16")]
    gacha_events: Vec<GachaEventWire>,
    #[prost(message, repeated, tag = "34")]
    weapons: Vec<WeaponWire>,
}

#[derive(Clone, PartialEq, Message)]
struct AvatarWire {
    #[prost(uint32, tag = "1")]
    id: u32,
    #[prost(string, tag = "5")]
    icon: String,
    #[prost(string, tag = "7")]
    name: String,
    #[prost(int32, tag = "10")]
    quality: i32,
}

#[derive(Clone, PartialEq, Message)]
struct WeaponWire {
    #[prost(uint32, tag = "1")]
    id: u32,
    #[prost(int32, tag = "5")]
    rank_level: i32,
    #[prost(string, tag = "6")]
    name: String,
    #[prost(string, tag = "8")]
    icon: String,
}

#[derive(Clone, PartialEq, Message)]
struct BydMaterialWire {
    #[prost(uint32, tag = "1")]
    id: u32,
    #[prost(string, tag = "2")]
    name: String,
    #[prost(int32, tag = "6")]
    rank_level: i32,
}

#[derive(Clone, PartialEq, Message)]
struct GachaEventWire {
    #[prost(string, tag = "1")]
    name: String,
    #[prost(string, tag = "2")]
    version: String,
    #[prost(uint32, tag = "3")]
    order: u32,
    #[prost(string, tag = "6")]
    from_wire: String,
    #[prost(string, tag = "7")]
    to_wire: String,
    #[prost(int32, tag = "8")]
    event_type: i32,
    #[prost(uint32, repeated, tag = "9")]
    up_orange_list: Vec<u32>,
    #[prost(uint32, repeated, tag = "10")]
    up_purple_list: Vec<u32>,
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
