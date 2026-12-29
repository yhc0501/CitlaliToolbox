//! 插件系统：内置插件清单（manifest）、配置读写辅助与启动下发数据生成。
//!
//! 每个插件用一份 JSON 清单声明自己有哪些配置项，工具箱只根据清单渲染界面、
//! 保存键值配置，并在启动游戏时按插件绑定的方式下发（共享内存控制块 + JSON 文件 / 第三方 INI）。

pub mod diagnostics;
pub mod external;
pub mod update;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::{LaunchSettings, PluginConfig};
use crate::win::system;

pub const ISLAND_ID: &str = "island";
pub const AUTOPICKUP_ID: &str = "autopickup";
pub const DISPLAYCD_ID: &str = "displaycd";
pub const ISLAND_CONFIG_FILE: &str = "island-config.json";

pub type PluginMap = HashMap<String, PluginConfig>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    #[serde(default = "default_schema")]
    pub schema: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub short_name: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_icon_name")]
    pub icon: String,
    #[serde(default)]
    pub default_enabled: bool,
    #[serde(default)]
    pub bind: PluginBind,
    #[serde(default)]
    pub update: Option<PluginUpdateSource>,
    #[serde(default)]
    pub groups: Vec<PluginGroup>,
    #[serde(default)]
    pub items: Vec<PluginItem>,
}

fn default_schema() -> u32 {
    1
}

fn default_icon_name() -> String {
    "sparkles".to_owned()
}

impl PluginManifest {
    pub fn item(&self, key: &str) -> Option<&PluginItem> {
        self.items.iter().find(|item| item.key == key)
    }

    /// 列表 / 按钮文案使用的短名称。
    pub fn display_short(&self) -> &str {
        self.short_name.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PluginBind {
    /// 仅作为清单存在，不参与注入。
    #[default]
    None,
    /// 由 CitlaliIsland DLL 读取共享内存控制块与 JSON 配置文件。
    IslandShm,
    /// 独立 DLL：启动前由工具箱写入其 config.ini 并通过 helper 注入。
    ExternalIni {
        dll: String,
        #[serde(default)]
        subdir: String,
        #[serde(default)]
        display_name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        developer: String,
        #[serde(default)]
        version: String,
        #[serde(default)]
        game_version: String,
        /// 外部导入的插件目录名（位于 `{数据目录}/plugins/<dir>/`），为空表示内置投递插件。
        #[serde(default)]
        dir: Option<String>,
    },
    /// 原生 JSON 插件：启动前由工具箱写入 config.json（`{"values": {...}}`）并通过 helper 注入 DLL。
    ExternalJson {
        dll: String,
        #[serde(default)]
        subdir: String,
        #[serde(default = "default_config_file")]
        config_file: String,
        /// 外部导入的插件目录名（位于 `{数据目录}/plugins/<dir>/`）。
        #[serde(default)]
        dir: Option<String>,
    },
}

fn default_config_file() -> String {
    "config.json".to_owned()
}

impl PluginBind {
    /// 外部导入的插件目录名（`{数据目录}/plugins/<dir>/`）。
    pub fn external_dir(&self) -> Option<&str> {
        match self {
            PluginBind::ExternalIni { dir, .. } | PluginBind::ExternalJson { dir, .. } => {
                dir.as_deref()
            }
            _ => None,
        }
    }

    /// 是否为通过 helper 注入的外部 DLL 插件。
    pub fn is_external(&self) -> bool {
        matches!(
            self,
            PluginBind::ExternalIni { .. } | PluginBind::ExternalJson { .. }
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginUpdateSource {
    #[serde(default = "default_update_provider")]
    pub provider: String,
    pub repo: String,
}

fn default_update_provider() -> String {
    "github".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginGroup {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Bool,
    Number,
    Text,
    Enum,
    Hotkey,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginItem {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: ItemKind,
    #[serde(default)]
    pub default: Value,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub decimals: Option<u8>,
    #[serde(default)]
    pub options: Vec<ItemOption>,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub visible_when: Map<String, Value>,
    #[serde(default)]
    pub wide: bool,
    #[serde(default)]
    pub ini_section: Option<String>,
}

pub struct PluginRegistry {
    manifests: Vec<PluginManifest>,
}

static REGISTRY: OnceLock<RwLock<&'static PluginRegistry>> = OnceLock::new();

const BUILTIN_MANIFESTS: &[&str] = &[
    include_str!("../../assets/plugins/island.json"),
    include_str!("../../assets/plugins/autopickup.json"),
    include_str!("../../assets/plugins/displaycd.json"),
];

fn builtin_registry() -> &'static PluginRegistry {
    Box::leak(Box::new(PluginRegistry::parse_builtin()))
}

impl PluginRegistry {
    fn parse_builtin() -> Self {
        let mut manifests = Vec::new();
        for text in BUILTIN_MANIFESTS {
            match serde_json::from_str::<PluginManifest>(text) {
                Ok(manifest) => manifests.push(manifest),
                Err(error) => eprintln!("内置插件清单解析失败: {error}"),
            }
        }
        Self { manifests }
    }

    /// 以内置清单为兜底，再用数据目录下 `plugins/<id>/plugin.json` 覆盖。
    /// 这些覆盖清单由插件发布包提供，新增/调整设置项无需更新工具箱。
    pub fn load(data_dir: &Path) -> Self {
        let mut registry = Self::parse_builtin();
        let plugins_dir = data_dir.join("plugins");
        let Ok(entries) = fs::read_dir(&plugins_dir) else {
            return registry;
        };
        for entry in entries.flatten() {
            let manifest_path = entry.path().join("plugin.json");
            let Ok(text) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            match serde_json::from_str::<PluginManifest>(&text) {
                Ok(manifest) => match registry.manifests.iter_mut().find(|item| item.id == manifest.id)
                {
                    Some(existing) => *existing = manifest,
                    None if manifest.bind.is_external() => {
                        registry.manifests.push(manifest);
                    }
                    None => eprintln!(
                        "忽略未内置的插件清单 {}（id={}）",
                        manifest_path.display(),
                        manifest.id
                    ),
                },
                Err(error) => eprintln!(
                    "插件清单解析失败 ({}): {error}",
                    manifest_path.display()
                ),
            }
        }
        registry
    }

    pub fn manifests(&self) -> impl Iterator<Item = &PluginManifest> {
        self.manifests.iter()
    }

    pub fn get(&self, id: &str) -> Option<&PluginManifest> {
        self.manifests.iter().find(|manifest| manifest.id == id)
    }
}

/// 加载生效的插件清单：内置兜底 + 数据目录下插件自带的覆盖清单。
/// 应在界面创建前调用；之后可通过 `registry()` 获取当前快照。
pub fn reload_registry(data_dir: &Path) {
    let snapshot: &'static PluginRegistry = Box::leak(Box::new(PluginRegistry::load(data_dir)));
    let lock = REGISTRY.get_or_init(|| RwLock::new(builtin_registry()));
    *lock.write().unwrap_or_else(|error| error.into_inner()) = snapshot;
}

pub fn registry() -> &'static PluginRegistry {
    let lock = REGISTRY.get_or_init(|| RwLock::new(builtin_registry()));
    *lock.read().unwrap_or_else(|error| error.into_inner())
}

pub fn manifest(id: &str) -> Option<&'static PluginManifest> {
    registry().get(id)
}

/// 插件文本配置项在输入框表里的键。
pub fn input_key(plugin_id: &str, item_key: &str) -> String {
    format!("{plugin_id}.{item_key}")
}

/// 清单未显式提供 default 时按类型给出兜底默认值。
pub fn item_default(item: &PluginItem) -> Value {
    if !item.default.is_null() {
        return item.default.clone();
    }
    match item.kind {
        ItemKind::Bool => Value::Bool(false),
        ItemKind::Number => Value::from(0.0),
        ItemKind::Text => Value::String(String::new()),
        ItemKind::Enum => Value::String(
            item.options
                .first()
                .map(|option| option.value.clone())
                .unwrap_or_default(),
        ),
        ItemKind::Hotkey => Value::from(0),
    }
}

/// 读取配置项当前值；未保存过时回退到清单默认值。
pub fn value_of(plugins: &PluginMap, id: &str, key: &str) -> Value {
    if let Some(value) = plugins.get(id).and_then(|plugin| plugin.values.get(key)) {
        return value.clone();
    }
    manifest(id)
        .and_then(|manifest| manifest.item(key))
        .map(item_default)
        .unwrap_or(Value::Null)
}

pub fn bool_of(plugins: &PluginMap, id: &str, key: &str) -> bool {
    match value_of(plugins, id, key) {
        Value::Bool(value) => value,
        Value::Number(number) => number.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(text) => matches!(text.trim(), "1" | "true" | "True" | "TRUE"),
        _ => false,
    }
}

pub fn number_of(plugins: &PluginMap, id: &str, key: &str) -> f64 {
    match value_of(plugins, id, key) {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.trim().parse().unwrap_or(0.0),
        Value::Bool(value) => {
            if value {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

pub fn int_of(plugins: &PluginMap, id: &str, key: &str) -> i64 {
    number_of(plugins, id, key).round() as i64
}

pub fn str_of(plugins: &PluginMap, id: &str, key: &str) -> String {
    match value_of(plugins, id, key) {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn enabled_in(plugins: &PluginMap, id: &str) -> bool {
    match plugins.get(id) {
        Some(plugin) => plugin.enabled,
        None => manifest(id).map(|manifest| manifest.default_enabled).unwrap_or(false),
    }
}

pub fn enabled_manifests(plugins: &PluginMap) -> Vec<&'static PluginManifest> {
    registry()
        .manifests()
        .filter(|manifest| enabled_in(plugins, &manifest.id))
        .collect()
}

/// 已启用插件的短名称列表（按清单顺序），用于按钮文案与状态摘要。
pub fn enabled_short_names(plugins: &PluginMap) -> Vec<String> {
    enabled_manifests(plugins)
        .into_iter()
        .map(|manifest| manifest.display_short().to_owned())
        .collect()
}

/// 宽松比较：把标量转成字符串比较，兼容 "1" 与 1、true 与 "true"。
pub fn loose_eq(left: &Value, right: &Value) -> bool {
    fn scalar(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => {
                if let Some(int) = number.as_i64() {
                    int.to_string()
                } else if let Some(uint) = number.as_u64() {
                    uint.to_string()
                } else {
                    let float = number.as_f64().unwrap_or(0.0);
                    if float.fract() == 0.0 {
                        format!("{float:.0}")
                    } else {
                        float.to_string()
                    }
                }
            }
            Value::Bool(value) => value.to_string(),
            _ => String::new(),
        }
    }
    scalar(left) == scalar(right)
}

pub fn item_visible_with(
    manifest: &PluginManifest,
    plugins: &PluginMap,
    item: &PluginItem,
) -> bool {
    item.visible_when.iter().all(|(key, expected)| {
        let actual = value_of(plugins, &manifest.id, key);
        loose_eq(&actual, expected)
    })
}

pub fn item_label_text(plugin_id: &str, key: &str) -> String {
    manifest(plugin_id)
        .and_then(|manifest| manifest.item(key))
        .map(|item| item.label.clone())
        .unwrap_or_else(|| key.to_owned())
}

/// CitlaliIsland 的 JSON 配置文件位置。
pub fn island_config_path(data_dir: &Path) -> PathBuf {
    data_dir
        .join("Repository")
        .join("Snap.ContentDelivery")
        .join(ISLAND_CONFIG_FILE)
}

/// 生成下发给 CitlaliIsland 的配置键值：
/// 汇总 island / autopickup 清单中的所有项（含默认值），并附加开关与派生值。
pub fn island_config_values(
    settings: &LaunchSettings,
    plugins: &PluginMap,
    game_process_id: u32,
) -> Value {
    let mut values = Map::new();
    for id in [ISLAND_ID, AUTOPICKUP_ID] {
        if let Some(manifest) = manifest(id) {
            for item in &manifest.items {
                values.insert(item.key.clone(), value_of(plugins, id, &item.key));
            }
        }
    }

    values.insert(
        "enable_enhancements".to_owned(),
        Value::Bool(enabled_in(plugins, ISLAND_ID)),
    );
    values.insert(
        "autopickup_enabled".to_owned(),
        Value::Bool(enabled_in(plugins, AUTOPICKUP_ID)),
    );
    values.insert(
        "using_touch_screen".to_owned(),
        Value::Bool(settings.using_touch_screen),
    );

    // 后台限帧：工具箱根据前台进程换算最终写入的目标帧率，插件无需知道前台窗口逻辑。
    let fps_enabled = bool_of(plugins, ISLAND_ID, "fps_enabled");
    let background_enabled = bool_of(plugins, ISLAND_ID, "background_fps_enabled");
    let target_fps = int_of(plugins, ISLAND_ID, "target_fps");
    let background_fps = int_of(plugins, ISLAND_ID, "background_fps");
    let mut effective_fps = target_fps;
    if fps_enabled && background_enabled && (1..=2000).contains(&background_fps) && game_process_id > 0
    {
        let foreground = system::foreground_process_id();
        if foreground != 0 && foreground != game_process_id {
            effective_fps = background_fps;
        }
    }
    values.insert("target_fps".to_owned(), Value::from(effective_fps));

    Value::Object(values)
}

/// 把外部 INI 插件的配置项写入 `<dir>/config.ini`。
pub fn write_external_ini(
    manifest: &PluginManifest,
    plugins: &PluginMap,
    dir: &Path,
) -> Result<()> {
    let PluginBind::ExternalIni {
        dll,
        display_name,
        description,
        developer,
        version,
        game_version,
        ..
    } = &manifest.bind
    else {
        return Ok(());
    };

    let mut out = String::new();
    out.push_str("[General]\n");
    let header_name = if display_name.trim().is_empty() {
        manifest.name.as_str()
    } else {
        display_name.as_str()
    };
    let header_description = if description.trim().is_empty() {
        manifest.description.as_str()
    } else {
        description.as_str()
    };
    let header_developer = if developer.trim().is_empty() {
        manifest.author.as_str()
    } else {
        developer.as_str()
    };
    out.push_str(&format!("Name = {header_name}\n"));
    out.push_str(&format!("Description = {header_description}\n"));
    out.push_str(&format!("Developer = {header_developer}\n"));
    out.push_str(&format!("File = {dll}\n"));
    out.push_str(&format!("Version = {version}\n"));
    out.push_str(&format!("GameVersion = {game_version}\n"));

    for item in &manifest.items {
        let Some(section) = &item.ini_section else {
            continue;
        };
        if !item_visible_with(manifest, plugins, item) {
            continue;
        }
        let value = match item.kind {
            ItemKind::Bool => {
                if bool_of(plugins, &manifest.id, &item.key) {
                    "1".to_owned()
                } else {
                    "0".to_owned()
                }
            }
            _ => str_of(plugins, &manifest.id, &item.key),
        };
        let kind = match item.kind {
            ItemKind::Bool => "bool",
            ItemKind::Number => "number",
            _ => "string",
        };
        out.push('\n');
        out.push_str(&format!("[{section}]\n"));
        out.push_str(&format!("Name = {}\n", item.label));
        out.push_str(&format!("Type = {kind}\n"));
        out.push_str(&format!("Value = {value}\n"));
    }

    fs::create_dir_all(dir)
        .with_context(|| format!("创建插件配置目录失败: {}", dir.display()))?;
    let path = dir.join("config.ini");
    let tmp = path.with_extension("ini.tmp");
    fs::write(&tmp, out).with_context(|| format!("写入 {} 失败", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).with_context(|| format!("替换 {} 失败", path.display()))?;
    Ok(())
}

/// 将原生 JSON 插件的配置项写入 `<dir>/<config_file>`。
///
/// 文件结构为 `{"values": {键名: 值}}`，与 CitlaliIsland 的 `island-config.json` 一致。
/// 若目标文件已存在，保留其中未在清单声明的键与其余顶层字段。
pub fn write_external_json(
    manifest: &PluginManifest,
    plugins: &PluginMap,
    dir: &Path,
) -> Result<()> {
    let PluginBind::ExternalJson { config_file, .. } = &manifest.bind else {
        return Ok(());
    };
    let file_name = if config_file.trim().is_empty() {
        "config.json"
    } else {
        config_file.trim()
    };
    if file_name.contains(['/', '\\']) || file_name.contains("..") {
        anyhow::bail!("无效的 JSON 配置文件名: {file_name}");
    }
    fs::create_dir_all(dir)
        .with_context(|| format!("创建插件配置目录失败: {}", dir.display()))?;
    let path = dir.join(file_name);
    let existing = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value.as_object().cloned());
    // 既有配置使用 `{"values": {...}}` 时只更新 values；扁平配置则原地更新顶层键。
    let nested = existing
        .as_ref()
        .map(|root| root.get("values").map(Value::is_object).unwrap_or(false))
        .unwrap_or(true);
    let mut root = existing.unwrap_or_default();
    if nested {
        let mut values = root
            .get("values")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for item in &manifest.items {
            values.insert(item.key.clone(), value_of(plugins, &manifest.id, &item.key));
        }
        root.insert("values".to_owned(), Value::Object(values));
    } else {
        for item in &manifest.items {
            root.insert(item.key.clone(), value_of(plugins, &manifest.id, &item.key));
        }
    }
    let text = serde_json::to_string_pretty(&Value::Object(root))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).with_context(|| format!("写入 {} 失败", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).with_context(|| format!("替换 {} 失败", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_manifests_parse() {
        let reg = registry();
        let ids: Vec<&str> = reg.manifests().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["island", "autopickup", "displaycd"]);
        for manifest in reg.manifests() {
            assert!(!manifest.items.is_empty(), "插件 {} 没有配置项", manifest.id);
            for item in &manifest.items {
                assert!(
                    manifest.item(&item.key).is_some(),
                    "{} 的配置项 {} 无法回查",
                    manifest.id,
                    item.key
                );
                if let Some(group) = &item.group {
                    assert!(
                        manifest.groups.iter().any(|g| &g.id == group),
                        "{} 的配置项 {} 引用了未知分组 {}",
                        manifest.id,
                        item.key,
                        group
                    );
                }
            }
        }
    }

    #[test]
    fn loads_override_manifest_from_data_dir() {
        let root = std::env::temp_dir().join(format!(
            "citlali-manifest-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or_default()
        ));
        let island_dir = root.join("plugins").join("island");
        std::fs::create_dir_all(&island_dir).unwrap();
        std::fs::write(
            island_dir.join("plugin.json"),
            r#"{"id":"island","name":"游戏增强 Pro","items":[{"key":"extra_toggle","label":"新开关","type":"bool","default":true}]}"#,
        )
        .unwrap();

        let registry = PluginRegistry::load(&root);
        let island = registry.get("island").expect("island manifest");
        assert_eq!(island.name, "游戏增强 Pro");
        assert!(island.item("extra_toggle").is_some());
        // 未提供覆盖清单的插件仍使用内置清单
        let autopickup = registry.get("autopickup").expect("autopickup manifest");
        assert!(autopickup.item("autopickup_star1").is_some());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_defaults_and_visible_rules() {
        let mut plugins = PluginMap::new();
        plugins.insert(
            "autopickup".to_owned(),
            PluginConfig {
                enabled: false,
                values: serde_json::json!({ "autopickup_preset": "2" })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
            },
        );
        let manifest = manifest("autopickup").expect("autopickup manifest");
        assert_eq!(str_of(&plugins, "autopickup", "autopickup_preset"), "2");
        assert!(bool_of(&plugins, "autopickup", "autopickup_star1"));
        let blacklist1 = manifest.item("autopickup_blacklist1").unwrap();
        let blacklist2 = manifest.item("autopickup_blacklist2").unwrap();
        assert!(!item_visible_with(manifest, &plugins, blacklist1));
        assert!(item_visible_with(manifest, &plugins, blacklist2));
    }

    #[test]
    fn island_values_merge_manifests_and_switches() {
        let mut plugins = PluginMap::new();
        let mut island_values = Map::new();
        island_values.insert("fov_enabled".to_owned(), Value::Bool(true));
        island_values.insert("target_fov".to_owned(), Value::from(60.0));
        island_values.insert("fps_enabled".to_owned(), Value::Bool(true));
        island_values.insert("target_fps".to_owned(), Value::from(120));
        island_values.insert("background_fps_enabled".to_owned(), Value::Bool(true));
        island_values.insert("background_fps".to_owned(), Value::from(15));
        plugins.insert(
            "island".to_owned(),
            PluginConfig {
                enabled: true,
                values: island_values,
            },
        );
        let mut pickup_values = Map::new();
        pickup_values.insert("autopickup_star1".to_owned(), Value::Bool(false));
        pickup_values.insert("autopickup_preset".to_owned(), Value::String("2".to_owned()));
        pickup_values.insert(
            "autopickup_blacklist2".to_owned(),
            Value::String("异界生命核 混沌炉心".to_owned()),
        );
        plugins.insert(
            "autopickup".to_owned(),
            PluginConfig {
                enabled: true,
                values: pickup_values,
            },
        );
        let mut settings = LaunchSettings::default();
        settings.using_touch_screen = true;
        let values = island_config_values(&settings, &plugins, 0);
        assert_eq!(values["enable_enhancements"], Value::Bool(true));
        assert_eq!(values["autopickup_enabled"], Value::Bool(true));
        assert_eq!(values["using_touch_screen"], Value::Bool(true));
        assert_eq!(values["fov_enabled"], Value::Bool(true));
        assert_eq!(values["target_fov"], Value::from(60.0));
        // game_process_id == 0 时不进入后台帧率判断
        assert_eq!(values["target_fps"], Value::from(120));
        assert_eq!(values["autopickup_star1"], Value::Bool(false));
        assert_eq!(values["autopickup_preset"], Value::String("2".to_owned()));
        assert_eq!(
            values["autopickup_blacklist2"],
            Value::String("异界生命核 混沌炉心".to_owned())
        );
        // 清单默认值自动补齐
        assert_eq!(values["resin_original"], Value::Bool(true));
    }
}
