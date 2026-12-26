use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub game_path: String,
    pub data_dir: String,
    pub theme: String,
    pub advanced_start_program: String,
    pub advanced_start_enabled: bool,
    pub delayed_on_game_launch: bool,
    pub delayed_programs: Vec<DelayedProgram>,
    pub launch: LaunchSettings,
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
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            game_path: String::new(),
            data_dir: String::new(),
            theme: "dark".to_owned(),
            advanced_start_program: String::new(),
            advanced_start_enabled: false,
            delayed_on_game_launch: false,
            delayed_programs: Vec::new(),
            launch: LaunchSettings::default(),
            users: Vec::new(),
            selected_mid: String::new(),
            selected_game_uid: String::new(),
            auto_sign_in: true,
            sign_in_completed: HashMap::new(),
            sign_in_last_failure: HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = paths::config_path();
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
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
    /// 启用自动拾取插件（来自芙芙启动器插件商店，作者：花生）
    pub autopickup_enabled: bool,
    pub autopickup_star1: bool,
    pub autopickup_star2: bool,
    pub autopickup_star3: bool,
    pub autopickup_star4: bool,
    pub autopickup_artifact: bool,
    pub autopickup_collectible: bool,
    /// 黑名单预设 1/2/3
    pub autopickup_preset: i32,
    pub autopickup_blacklist1: String,
    pub autopickup_blacklist2: String,
    pub autopickup_blacklist3: String,
    /// 启用显示全队技能 CD 插件（来自芙芙启动器，作者：风间千雪）
    pub skill_cd_enabled: bool,
    pub skill_cd_skill: bool,
    pub skill_cd_burst: bool,
    pub skill_cd_charge: bool,
    pub skill_cd_energy: bool,
    pub skill_cd_always_icon: bool,

    // 基础启动参数
    pub fullscreen: bool,
    pub borderless: bool,
    pub exclusive: bool,
    pub width_enabled: bool,
    pub screen_width: i32,
    pub height_enabled: bool,
    pub screen_height: i32,
    pub monitor_enabled: bool,
    pub monitor: i32,
    pub platform_enabled: bool,
    pub platform_type: String,
    pub using_touch_screen: bool,

    // Island 注入
    pub island_enabled: bool,
    pub fov_enabled: bool,
    pub target_fov: f32,
    pub disable_player_perspective: bool,
    pub disable_player_dive_mosaic: bool,
    pub disable_fog: bool,
    pub fps_enabled: bool,
    pub target_fps: i32,
    pub background_fps_enabled: bool,
    pub background_fps: i32,
    pub remove_open_team_progress: bool,
    pub enable_in_level_clock_page_speed_up: bool,
    pub hide_quest_banner: bool,
    pub disable_event_camera_move: bool,
    pub disable_show_damage_text: bool,
    pub gamepad_hot_switch_enabled: bool,
    pub redirect_combine_entry: bool,
    pub combine_menu_hotkey: i32,
    pub artifact_lock_hotkey: i32,
    pub weak_map_check: bool,
    pub display_paimon: bool,
    pub debug_mode: bool,
    pub hide_player_info: bool,
    pub hide_grass: bool,
    pub fast_skip_talk: bool,
    pub redirect_catherine: bool,
    pub legacy_paimon_menu: bool,
    pub resin_original: bool,
    pub resin_primogem: bool,
    pub resin_fragile: bool,
    pub resin_transient: bool,
    pub resin_condensed: bool,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            scheme: String::new(),
            use_hoyolab_account: false,
            bettergi_enabled: false,
            bettergi_path: String::new(),
            autopickup_enabled: false,
            autopickup_star1: true,
            autopickup_star2: true,
            autopickup_star3: true,
            autopickup_star4: true,
            autopickup_artifact: true,
            autopickup_collectible: true,
            autopickup_preset: 1,
            autopickup_blacklist1: String::new(),
            autopickup_blacklist2: String::new(),
            autopickup_blacklist3: String::new(),
            skill_cd_enabled: false,
            skill_cd_skill: true,
            skill_cd_burst: true,
            skill_cd_charge: true,
            skill_cd_energy: true,
            skill_cd_always_icon: false,
            fullscreen: true,
            borderless: false,
            exclusive: false,
            width_enabled: true,
            screen_width: 1920,
            height_enabled: true,
            screen_height: 1080,
            monitor_enabled: true,
            monitor: 1,
            platform_enabled: false,
            platform_type: "PC".to_owned(),
            using_touch_screen: false,

            island_enabled: false,
            fov_enabled: true,
            target_fov: 45.0,
            disable_player_perspective: true,
            disable_player_dive_mosaic: false,
            disable_fog: false,
            fps_enabled: true,
            target_fps: 60,
            background_fps_enabled: false,
            background_fps: 3,
            remove_open_team_progress: false,
            enable_in_level_clock_page_speed_up: false,
            hide_quest_banner: false,
            disable_event_camera_move: false,
            disable_show_damage_text: false,
            gamepad_hot_switch_enabled: false,
            redirect_combine_entry: false,
            combine_menu_hotkey: 0,
            artifact_lock_hotkey: 0,
            weak_map_check: false,
            display_paimon: false,
            debug_mode: false,
            hide_player_info: false,
            hide_grass: false,
            fast_skip_talk: false,
            redirect_catherine: false,
            legacy_paimon_menu: false,
            resin_original: true,
            resin_primogem: true,
            resin_fragile: true,
            resin_transient: true,
            resin_condensed: true,
        }
    }
}
