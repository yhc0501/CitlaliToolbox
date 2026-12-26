//! CitlaliIsland（同级独立项目）的共享内存环境结构，字段布局与插件侧 `IslandEnvironment` 保持一致。

use crate::config::LaunchSettings;
use crate::win::system::{foreground_process_id, SharedMapping};

pub const ISLAND_SHM_NAME: &str = "4F3E8543-40F7-4808-82DC-21E48A6037A7";
pub const ISLAND_SHM_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct IslandEnvironmentView {
    pub size: u32,
    pub state: u32,
    pub last_error: u32,
    pub uid: u32,
}

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct IslandEnvironment {
    pub view: IslandEnvironmentView,
    pub is_oversea: i32,
    pub provide_offsets: i32,
    pub enable_set_field_of_view: i32,
    pub field_of_view: f32,
    pub disable_player_perspective: i32,
    pub disable_fog: i32,
    pub enable_set_target_frame_rate: i32,
    pub target_frame_rate: i32,
    pub remove_open_team_progress: i32,
    pub hide_quest_banner: i32,
    pub disable_event_camera_move: i32,
    pub disable_show_damage_text: i32,
    pub using_touch_screen: i32,
    pub redirect_combine_entry: i32,
    pub resin_000106_allowed: i32,
    pub resin_000201_allowed: i32,
    pub resin_107009_allowed: i32,
    pub resin_107012_allowed: i32,
    pub resin_220007_allowed: i32,
    pub display_paimon: i32,
    pub debug_mode: i32,
    pub hide_player_info: i32,
    pub hide_grass: i32,
    pub gamepad_hot_switch_enabled: i32,
    pub enable_in_level_clock_page_speed_up: i32,
    pub combine_hotkey: i32,
    pub weak_map_check: i32,
    pub disable_player_dive_mosaic: i32,
    pub fast_skip_talk: i32,
    pub redirect_catherine: i32,
    pub legacy_paimon_menu: i32,
    pub artifact_lock_hotkey: i32,
}

const _: () = assert!(std::mem::size_of::<IslandEnvironment>() == 144);

impl IslandEnvironment {
    pub fn init(settings: &LaunchSettings, is_oversea: bool) -> Self {
        let mut env = Self {
            is_oversea: is_oversea as i32,
            provide_offsets: 0,
            using_touch_screen: settings.using_touch_screen as i32,
            ..Default::default()
        };
        env.update(settings, 0);
        env
    }

    pub fn update(&mut self, settings: &LaunchSettings, game_process_id: u32) {
        self.provide_offsets = 0;
        self.enable_set_field_of_view = settings.fov_enabled as i32;
        self.field_of_view = settings.target_fov;
        self.disable_player_perspective = settings.disable_player_perspective as i32;
        self.disable_player_dive_mosaic = settings.disable_player_dive_mosaic as i32;
        self.disable_fog = settings.disable_fog as i32;

        let frame_rate_enabled = settings.fps_enabled;
        let background_enabled = settings.background_fps_enabled;
        let mut foreground_pid = 0u32;
        if frame_rate_enabled && background_enabled && game_process_id > 0 {
            foreground_pid = foreground_process_id();
        }

        let target_fps = if frame_rate_enabled
            && background_enabled
            && (1..=2000).contains(&settings.background_fps)
            && game_process_id > 0
            && foreground_pid != 0
            && foreground_pid != game_process_id
        {
            settings.background_fps
        } else {
            settings.target_fps
        };

        self.enable_set_target_frame_rate = frame_rate_enabled as i32;
        self.target_frame_rate = target_fps;
        self.remove_open_team_progress = settings.remove_open_team_progress as i32;
        self.hide_quest_banner = settings.hide_quest_banner as i32;
        self.disable_event_camera_move = settings.disable_event_camera_move as i32;
        self.disable_show_damage_text = settings.disable_show_damage_text as i32;
        self.redirect_combine_entry = settings.redirect_combine_entry as i32;
        self.gamepad_hot_switch_enabled = settings.gamepad_hot_switch_enabled as i32;
        self.enable_in_level_clock_page_speed_up = settings.enable_in_level_clock_page_speed_up as i32;
        self.combine_hotkey = settings.combine_menu_hotkey;
        self.weak_map_check = settings.weak_map_check as i32;
        self.display_paimon = settings.display_paimon as i32;
        self.debug_mode = settings.debug_mode as i32;
        self.hide_player_info = settings.hide_player_info as i32;
        self.hide_grass = settings.hide_grass as i32;
        self.fast_skip_talk = settings.fast_skip_talk as i32;
        self.redirect_catherine = settings.redirect_catherine as i32;
        self.legacy_paimon_menu = settings.legacy_paimon_menu as i32;
        self.artifact_lock_hotkey = settings.artifact_lock_hotkey;

        self.resin_000106_allowed = settings.resin_original as i32;
        self.resin_000201_allowed = settings.resin_primogem as i32;
        self.resin_107009_allowed = settings.resin_fragile as i32;
        self.resin_107012_allowed = settings.resin_transient as i32;
        self.resin_220007_allowed = settings.resin_condensed as i32;
    }
}

/// 持有共享内存并让监听线程可以在其上轮询。
pub struct IslandShared {
    mapping: SharedMapping,
}

unsafe impl Send for IslandShared {}

impl IslandShared {
    pub fn create(env: IslandEnvironment) -> anyhow::Result<Self> {
        let mapping = SharedMapping::create(ISLAND_SHM_NAME, ISLAND_SHM_SIZE)?;
        let shared = Self { mapping };
        unsafe {
            *(shared.mapping.as_mut_ptr::<IslandEnvironment>()) = env;
        }
        Ok(shared)
    }

    pub fn update(&self, settings: &LaunchSettings, game_process_id: u32) {
        unsafe {
            let env = &mut *self.mapping.as_mut_ptr::<IslandEnvironment>();
            env.update(settings, game_process_id);
        }
    }

    pub fn view(&self) -> IslandEnvironmentView {
        unsafe { (*self.mapping.as_mut_ptr::<IslandEnvironment>()).view }
    }
}
