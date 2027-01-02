use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub game_path: String,
    pub data_dir: String,
    pub theme: String,
    /// 自定义主题色（#RRGGBB）；为空或无效时使用内置主题色
    pub theme_color: String,
    /// 左侧导航栏是否折叠为仅图标模式
    pub sidebar_collapsed: bool,
    /// 非主页页面自定义背景图的本地缓存路径（为空表示使用默认渐变背景）
    pub custom_background_image: String,
    /// 自定义背景遮罩强度（百分比，0-90）
    pub custom_background_overlay: u8,
    pub advanced_start_program: String,
    pub advanced_start_enabled: bool,
    pub delayed_on_game_launch: bool,
    pub delayed_programs: Vec<DelayedProgram>,
    pub launch: LaunchSettings,
    /// 插件配置：键为插件 ID，值包含启用状态与配置项键值
    pub plugins: HashMap<String, PluginConfig>,
    /// 已登录的米游社账号（含凭据与角色列表）
    pub users: Vec<HostedUser>,
    pub selected_mid: String,
    pub selected_game_uid: String,
    /// 打开程序时自动为已登录账号签到
    pub auto_sign_in: bool,
    /// 每个角色已完成签到的服务器日期（key: mid:uid:region）
    pub sign_in_completed: HashMap<String, String>,
    /// 每个角色最近一次签到失败的时间戳（Unix 秒）
    pub sign_in_last_failure: HashMap<String, i64>,
    /// 打开程序时自动进行米游社社区签到
    pub auto_community_sign_in: bool,
    /// 每个米游社账号已完成社区签到的北京时间日期（key: mid:aid）
    pub community_sign_in_completed: HashMap<String, String>,
    /// 每个米游社账号最近一次社区签到失败的时间戳（Unix 秒）
    pub community_sign_in_last_failure: HashMap<String, i64>,
    /// 停留在实时便笺页面时自动定时刷新
    pub daily_note_auto_refresh: bool,
    /// 上次已确认的兑换码指纹（用于检测新兑换码并在首页提示）
    pub redeem_seen_fingerprint: String,
    /// 关闭主窗口时的默认操作：true 最小化到托盘，false 退出程序（未启用询问时生效）
    pub minimize_to_tray: bool,
    /// 关闭主窗口时弹出选项（最小化到托盘 / 退出程序）；勾选「不再提醒」后为 false
    pub close_prompt: bool,
    /// 安装游戏目标目录
    pub install_dir: String,
    /// 安装游戏使用的区服方案 ID
    pub install_scheme: String,
    /// 安装游戏选择的语音语言
    pub install_language: String,
    /// 隐藏的调试模式：在设置页底部版本号上连续点击 5 次开启，开启后侧边栏显示「插件诊断」
    pub debug_mode: bool,
    /// 米游社设备指纹信息（用于社区签到与兑换中心）
    pub miyoushe_device: crate::miyoushe::MiyousheDevice,
    /// 到点自动兑换计划
    pub shop_plans: Vec<crate::miyoushe::ShopPlan>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            game_path: String::new(),
            data_dir: String::new(),
            theme: "dark".to_owned(),
            theme_color: String::new(),
            sidebar_collapsed: true,
            custom_background_image: String::new(),
            custom_background_overlay: crate::background::DEFAULT_OVERLAY,
            advanced_start_program: String::new(),
            advanced_start_enabled: false,
            delayed_on_game_launch: false,
            delayed_programs: Vec::new(),
            launch: LaunchSettings::default(),
            plugins: HashMap::new(),
            users: Vec::new(),
            selected_mid: String::new(),
            selected_game_uid: String::new(),
            auto_sign_in: true,
            sign_in_completed: HashMap::new(),
            sign_in_last_failure: HashMap::new(),
            auto_community_sign_in: true,
            community_sign_in_completed: HashMap::new(),
            community_sign_in_last_failure: HashMap::new(),
            daily_note_auto_refresh: true,
            redeem_seen_fingerprint: String::new(),
            minimize_to_tray: true,
            close_prompt: true,
            install_dir: String::new(),
            install_scheme: "cn-official".to_owned(),
            install_language: "zh-cn".to_owned(),
            debug_mode: false,
            miyoushe_device: crate::miyoushe::MiyousheDevice::default(),
            shop_plans: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = paths::config_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let raw: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let mut config: Self = serde_json::from_value(raw.clone()).unwrap_or_default();
        if migrate_legacy_plugins(&mut config, &raw) {
            let _ = config.save();
        }
        config
    }

    pub fn save(&self) -> Result<()> {
        let path = paths::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, text)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path).with_context(|| format!("写入配置失败: {}", path.display()))?;
        Ok(())
    }

    pub fn resolved_data_dir(&self) -> std::path::PathBuf {
        paths::data_dir_selected(&self.data_dir)
    }

    pub fn set_data_dir(&mut self, path: &Path) {
        self.data_dir = path.to_string_lossy().into_owned();
    }

    // ---- 插件配置辅助 ----

    pub fn plugin_state_mut(&mut self, id: &str) -> &mut PluginConfig {
        if !self.plugins.contains_key(id) {
            let default_enabled = crate::plugins::manifest(id)
                .map(|manifest| manifest.default_enabled)
                .unwrap_or(false);
            self.plugins.insert(
                id.to_owned(),
                PluginConfig {
                    enabled: default_enabled,
                    values: Map::new(),
                },
            );
        }
        self.plugins
            .get_mut(id)
            .expect("plugin state must exist after insert")
    }

    pub fn plugin_enabled(&self, id: &str) -> bool {
        crate::plugins::enabled_in(&self.plugins, id)
    }

    pub fn plugin_value(&self, id: &str, key: &str) -> Value {
        crate::plugins::value_of(&self.plugins, id, key)
    }

    pub fn plugin_bool(&self, id: &str, key: &str) -> bool {
        crate::plugins::bool_of(&self.plugins, id, key)
    }

    pub fn plugin_number(&self, id: &str, key: &str) -> f64 {
        crate::plugins::number_of(&self.plugins, id, key)
    }

    pub fn plugin_i64(&self, id: &str, key: &str) -> i64 {
        crate::plugins::int_of(&self.plugins, id, key)
    }

    pub fn plugin_str(&self, id: &str, key: &str) -> String {
        crate::plugins::str_of(&self.plugins, id, key)
    }

    pub fn set_plugin_enabled(&mut self, id: &str, enabled: bool) {
        self.plugin_state_mut(id).enabled = enabled;
    }

    pub fn set_plugin_value(&mut self, id: &str, key: &str, value: Value) {
        self.plugin_state_mut(id).values.insert(key.to_owned(), value);
    }

    pub fn selected_user(&self) -> Option<&HostedUser> {
        self.users
            .iter()
            .find(|user| user.mid == self.selected_mid)
            .or_else(|| self.users.first())
    }

    pub fn selected_role(&self) -> Option<&GameRole> {
        let user = self.selected_user()?;
        user.roles
            .iter()
            .find(|role| role.game_uid == self.selected_game_uid)
            .or_else(|| user.roles.iter().find(|role| role.is_chosen))
            .or_else(|| user.roles.first())
    }

    /// 添加或更新米游社账号，并默认选中该账号及其首个角色。
    pub fn upsert_user(&mut self, user: HostedUser) {
        let first_role = user
            .roles
            .iter()
            .find(|role| role.is_chosen)
            .or_else(|| user.roles.first())
            .map(|role| role.game_uid.clone())
            .unwrap_or_default();
        if let Some(existing) = self.users.iter_mut().find(|item| item.mid == user.mid) {
            *existing = user.clone();
        } else {
            self.users.push(user.clone());
        }
        self.selected_mid = user.mid;
        self.selected_game_uid = first_role;
    }

    pub fn remove_selected_user(&mut self) {
        if let Some(index) = self
            .users
            .iter()
            .position(|user| user.mid == self.selected_mid)
        {
            self.users.remove(index);
        }
        if let Some(next) = self.users.first() {
            self.selected_mid = next.mid.clone();
            self.selected_game_uid = next
                .roles
                .iter()
                .find(|role| role.is_chosen)
                .or_else(|| next.roles.first())
                .map(|role| role.game_uid.clone())
                .unwrap_or_default();
        } else {
            self.selected_mid.clear();
            self.selected_game_uid.clear();
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginConfig {
    pub enabled: bool,
    pub values: Map<String, Value>,
}

/// 把旧版 `LaunchSettings` 中的插件字段迁移到 `plugins` 键值配置。
/// 仅当配置文件中没有 `plugins` 且存在旧字段时执行一次。
fn migrate_legacy_plugins(config: &mut AppConfig, raw: &Value) -> bool {
    let Some(launch) = raw.get("launch") else {
        return false;
    };
    if raw.get("plugins").map(Value::is_object).unwrap_or(false) {
        return false;
    }

    let mut changed = false;

    // 插件总开关
    for (field, plugin) in [
        ("island_enabled", "island"),
        ("autopickup_enabled", "autopickup"),
        ("skill_cd_enabled", "displaycd"),
    ] {
        if let Some(value) = launch.get(field).and_then(Value::as_bool) {
            config.set_plugin_enabled(plugin, value);
            changed = true;
        }
    }

    // 布尔配置项（第一列为旧版 LaunchSettings 字段名，第三列为新配置键）
    const BOOL_FIELDS: &[(&str, &str, &str)] = &[
        ("fov_enabled", "island", "fov_enabled"),
        ("disable_player_perspective", "island", "disable_player_perspective"),
        ("disable_player_dive_mosaic", "island", "disable_player_dive_mosaic"),
        ("disable_fog", "island", "disable_fog"),
        ("hide_grass", "island", "hide_grass"),
        ("disable_show_damage_text", "island", "disable_show_damage_text"),
        ("disable_event_camera_move", "island", "disable_event_camera_move"),
        ("fps_enabled", "island", "fps_enabled"),
        ("background_fps_enabled", "island", "background_fps_enabled"),
        ("remove_open_team_progress", "island", "remove_open_team_progress"),
        ("hide_quest_banner", "island", "hide_quest_banner"),
        ("display_paimon", "island", "display_paimon"),
        ("hide_player_info", "island", "hide_player_info"),
        ("fast_skip_talk", "island", "fast_skip_talk"),
        ("enable_in_level_clock_page_speed_up", "island", "enable_in_level_clock_page_speed_up"),
        ("gamepad_hot_switch_enabled", "island", "gamepad_hot_switch_enabled"),
        ("redirect_combine_entry", "island", "redirect_combine_entry"),
        ("redirect_catherine", "island", "redirect_catherine"),
        ("weak_map_check", "island", "weak_map_check"),
        ("legacy_paimon_menu", "island", "legacy_paimon_menu"),
        ("debug_mode", "island", "debug_mode"),
        ("resin_original", "island", "resin_original"),
        ("resin_primogem", "island", "resin_primogem"),
        ("resin_fragile", "island", "resin_fragile"),
        ("resin_transient", "island", "resin_transient"),
        ("resin_condensed", "island", "resin_condensed"),
        ("autopickup_star1", "autopickup", "autopickup_star1"),
        ("autopickup_star2", "autopickup", "autopickup_star2"),
        ("autopickup_star3", "autopickup", "autopickup_star3"),
        ("autopickup_star4", "autopickup", "autopickup_star4"),
        ("autopickup_artifact", "autopickup", "autopickup_artifact"),
        ("autopickup_collectible", "autopickup", "autopickup_collectible"),
        ("skill_cd_skill", "displaycd", "skill_cd_skill"),
        ("skill_cd_burst", "displaycd", "skill_cd_burst"),
        ("skill_cd_charge", "displaycd", "skill_cd_charge"),
        ("skill_cd_energy", "displaycd", "skill_cd_energy"),
        ("skill_cd_always_icon", "displaycd", "skill_cd_always_icon"),
    ];
    for (field, plugin, key) in BOOL_FIELDS {
        if let Some(value) = launch.get(*field).and_then(Value::as_bool) {
            config.set_plugin_value(plugin, key, Value::Bool(value));
            changed = true;
        }
    }

    // 数值配置项
    const NUMBER_FIELDS: &[(&str, &str, &str)] = &[
        ("target_fov", "island", "target_fov"),
        ("target_fps", "island", "target_fps"),
        ("background_fps", "island", "background_fps"),
        ("combine_menu_hotkey", "island", "combine_menu_hotkey"),
        ("artifact_lock_hotkey", "island", "artifact_lock_hotkey"),
    ];
    for (field, plugin, key) in NUMBER_FIELDS {
        if let Some(number) = launch.get(*field).and_then(Value::as_f64) {
            let value = if *key == "target_fov" {
                Value::from(number)
            } else {
                Value::from(number.round() as i64)
            };
            config.set_plugin_value(plugin, key, value);
            changed = true;
        }
    }

    // 自动拾取黑名单预设（旧版为 1..=3 的整数）
    if let Some(preset) = launch.get("autopickup_preset").and_then(Value::as_i64) {
        config.set_plugin_value(
            "autopickup",
            "autopickup_preset",
            Value::String(preset.clamp(1, 3).to_string()),
        );
        changed = true;
    }

    // 字符串配置项
    for (field, plugin, key) in [
        ("autopickup_blacklist1", "autopickup", "autopickup_blacklist1"),
        ("autopickup_blacklist2", "autopickup", "autopickup_blacklist2"),
        ("autopickup_blacklist3", "autopickup", "autopickup_blacklist3"),
    ] {
        if let Some(text) = launch.get(field).and_then(Value::as_str) {
            config.set_plugin_value(plugin, key, Value::String(text.to_owned()));
            changed = true;
        }
    }

    changed
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HostedUser {
    pub mid: String,
    pub aid: String,
    pub stoken: String,
    pub ltoken: String,
    pub cookie_token: String,
    pub nickname: String,
    pub is_oversea: bool,
    pub roles: Vec<GameRole>,
}

impl HostedUser {
    /// 是否持有可用于签发游戏登录票据的 SToken。
    ///
    /// 米游社扫码登录与含 `stoken` 的 Cookie 登录会保存 SToken；网页登录只返回
    /// `cookie_token`/`ltoken`，无法用于创建 `login_auth_ticket`。
    pub fn has_stoken(&self) -> bool {
        !self.stoken.trim().is_empty()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRole {
    pub game_uid: String,
    pub region: String,
    pub nickname: String,
    pub level: i32,
    pub region_name: String,
    pub is_chosen: bool,
    pub game_biz: String,
}

impl GameRole {
    pub fn is_oversea(&self) -> bool {
        self.region.starts_with("os_")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DelayedProgram {
    pub name: String,
    pub path: String,
    pub delay_seconds: u32,
}

impl Default for DelayedProgram {
    fn default() -> Self {
        Self {
            name: String::new(),
            path: String::new(),
            delay_seconds: 0,
        }
    }
}

/// 与具体插件无关的启动设置；插件相关的开关和配置项保存在 `AppConfig.plugins`。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchSettings {
    /// 目标区服方案 ID；为空表示跟随游戏 config.ini 当前配置
    pub scheme: String,
    /// 使用米游社账号登录游戏（通过 login_auth_ticket 参数）
    pub use_hoyolab_account: bool,
    /// 启动游戏后同时启动 BetterGI
    pub bettergi_enabled: bool,
    /// BetterGI 可执行文件路径；为空时通过 bettergi://start 启动
    pub bettergi_path: String,

    // 基础启动参数
    pub fullscreen: bool,
    pub borderless: bool,
    pub exclusive: bool,
    pub width_enabled: bool,
    pub screen_width: i32,
    pub height_enabled: bool,
    pub screen_height: i32,
    /// 历史分辨率记录，格式为 "宽x高"，最近使用的排在最前
    pub resolution_history: Vec<String>,
    pub monitor_enabled: bool,
    pub monitor: i32,
    pub platform_enabled: bool,
    pub platform_type: String,
    pub using_touch_screen: bool,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            scheme: String::new(),
            use_hoyolab_account: false,
            bettergi_enabled: false,
            bettergi_path: String::new(),
            fullscreen: true,
            borderless: false,
            exclusive: false,
            width_enabled: true,
            screen_width: 1920,
            height_enabled: true,
            screen_height: 1080,
            resolution_history: Vec::new(),
            monitor_enabled: true,
            monitor: 1,
            platform_enabled: false,
            platform_type: "PC".to_owned(),
            using_touch_screen: false,
        }
    }
}

impl LaunchSettings {
    pub fn current_resolution_label(&self) -> String {
        format!("{}x{}", self.screen_width, self.screen_height)
    }

    /// 记录当前分辨率到历史列表顶部，去重并最多保留 10 条。
    pub fn remember_resolution(&mut self) {
        let label = self.current_resolution_label();
        self.resolution_history.retain(|item| item != &label);
        self.resolution_history.insert(0, label);
        self.resolution_history.truncate(10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_launch_plugins() {
        let raw: Value = serde_json::json!({
            "launch": {
                "island_enabled": true,
                "autopickup_enabled": true,
                "skill_cd_enabled": false,
                "target_fov": 60.0,
                "target_fps": 120,
                "background_fps": 15,
                "combine_menu_hotkey": 0x70,
                "autopickup_preset": 2,
                "autopickup_star1": false,
                "autopickup_blacklist2": "异界生命核 混沌炉心",
                "skill_cd_burst": false
            }
        });
        let mut config: AppConfig = serde_json::from_value(raw.clone()).unwrap_or_default();
        assert!(migrate_legacy_plugins(&mut config, &raw));
        assert!(config.plugin_enabled("island"));
        assert!(config.plugin_enabled("autopickup"));
        assert!(!config.plugin_enabled("displaycd"));
        assert_eq!(config.plugin_number("island", "target_fov"), 60.0);
        assert_eq!(config.plugin_i64("island", "target_fps"), 120);
        assert_eq!(config.plugin_i64("island", "background_fps"), 15);
        assert_eq!(config.plugin_i64("island", "combine_menu_hotkey"), 0x70);
        assert_eq!(config.plugin_str("autopickup", "autopickup_preset"), "2");
        assert!(!config.plugin_bool("autopickup", "autopickup_star1"));
        assert_eq!(
            config.plugin_str("autopickup", "autopickup_blacklist2"),
            "异界生命核 混沌炉心"
        );
        assert!(!config.plugin_bool("displaycd", "skill_cd_burst"));

        // 新格式配置已包含 plugins 时不再迁移
        let raw_new: Value = serde_json::json!({ "plugins": { "island": { "enabled": false } }, "launch": { "island_enabled": true } });
        let mut config_new: AppConfig = serde_json::from_value(raw_new.clone()).unwrap_or_default();
        assert!(!migrate_legacy_plugins(&mut config_new, &raw_new));
        assert!(!config_new.plugin_enabled("island"));
    }

    #[test]
    fn remembers_recent_resolutions_without_duplicates() {
        let mut launch = LaunchSettings::default();
        launch.screen_width = 1280;
        launch.screen_height = 720;
        launch.remember_resolution();
        launch.screen_width = 1920;
        launch.screen_height = 1080;
        launch.remember_resolution();
        launch.remember_resolution();
        assert_eq!(launch.resolution_history, vec!["1920x1080", "1280x720"]);
        for width in 0..12 {
            launch.screen_width = 1000 + width;
            launch.remember_resolution();
        }
        assert_eq!(launch.resolution_history.len(), 10);
        assert_eq!(launch.resolution_history[0], "1011x1080");
    }
}
