use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::gacha::metadata::Metadata;
use crate::home::HomeData;
use crate::redeem::{self, RedeemCode};
use crate::win::game;
use crate::win::game_install;
use crate::win::game_update::{self, GameUpdateCheck, ProgressSnapshot};
use crate::win::system;
use crate::win::video::VideoHandle;

use super::theme::{gradient, Palette};
use super::widgets::*;
use super::{AppView, Page};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HomeNewsTab {
    Activity,
    Announce,
    Info,
}

impl Default for HomeNewsTab {
    fn default() -> Self {
        Self::Activity
    }
}

impl HomeNewsTab {
    fn kind(self) -> &'static str {
        match self {
            Self::Activity => "activity",
            Self::Announce => "announce",
            Self::Info => "info",
        }
    }
}

const HOME_SLIDE_INTERVAL: Duration = Duration::from_secs(8);
const HOME_SLIDE_FADE_MS: u64 = 500;

pub(super) struct HomeState {
    pub(super) data: Option<HomeData>,
    /// 已解码的每张轮播封面，避免切换页面或重启后重新解码造成黑屏闪烁
    pub(super) covers: Vec<Option<Arc<RenderImage>>>,
    pub(super) loading: bool,
    pub(super) error: String,
    pub(super) banner_index: usize,
    pub(super) news_tab: HomeNewsTab,
    pub(super) slide_index: usize,
    pub(super) slide_playing: bool,
    pub(super) slide_changed_at: Option<Instant>,
    pub(super) transition_from: Option<usize>,
    pub(super) transition_started: Option<Instant>,
    pub(super) transition_serial: u64,
    pub(super) window_visible: bool,
    pub(super) window_active: bool,
    pub(super) video: Option<VideoHandle>,
    pub(super) video_slide: Option<usize>,
    pub(super) video_frame: Option<Arc<RenderImage>>,
    pub(super) video_seen_version: u64,
    pub(super) video_generation: u64,
    pub(super) video_failed_path: Option<String>,
    /// 最近一次游戏更新检查结果
    pub(super) game_update: Option<GameUpdateCheck>,
    pub(super) game_update_checking: bool,
    /// 是否正在执行预下载 / 更新 / 合并任务（界面侧立即置位，避免重复点击）
    pub(super) game_update_action: bool,
    pub(super) game_update_progress: ProgressSnapshot,
    /// 安装游戏状态与进度
    pub(super) install_action: bool,
    pub(super) install_progress: ProgressSnapshot,
    /// 首页「新兑换码」提示（与已确认指纹不同且尚未关闭）
    pub(super) new_redeem_codes: Vec<RedeemCode>,
    pub(super) new_redeem_fingerprint: String,
    pub(super) redeem_notice_checking: bool,
    pub(super) redeem_notice_last_attempt: Option<Instant>,
}

impl Default for HomeState {
    fn default() -> Self {
        Self {
            data: None,
            covers: Vec::new(),
            loading: false,
            error: String::new(),
            banner_index: 0,
            news_tab: HomeNewsTab::default(),
            slide_index: 0,
            slide_playing: true,
            slide_changed_at: None,
            transition_from: None,
            transition_started: None,
            transition_serial: 0,
            window_visible: true,
            window_active: true,
            video: None,
            video_slide: None,
            video_frame: None,
            video_seen_version: 0,
            video_generation: 0,
            video_failed_path: None,
            game_update: None,
            game_update_checking: false,
            game_update_action: false,
            game_update_progress: ProgressSnapshot::default(),
            install_action: false,
            install_progress: ProgressSnapshot::default(),
            new_redeem_codes: Vec::new(),
            new_redeem_fingerprint: String::new(),
            redeem_notice_checking: false,
            redeem_notice_last_attempt: None,
        }
    }
}

impl HomeState {
    fn background_count(&self) -> usize {
        self.data
            .as_ref()
            .map(|data| data.backgrounds.len())
            .unwrap_or(0)
    }

    fn effective_playing(&self) -> bool {
        self.slide_playing && self.window_visible && self.window_active
    }

    pub(super) fn apply_video_playing(&self) {
        if let Some(video) = &self.video {
            video.set_playing(self.effective_playing());
        }
    }

    fn stop_video(&mut self) {
        self.video = None;
        self.video_slide = None;
        self.video_frame = None;
        self.video_seen_version = 0;
        self.video_generation = self.video_generation.wrapping_add(1);
    }
}

struct HeroInfo {
    version: String,
    title: String,
    subtitle: String,
}

fn hero_info(metadata: &Metadata) -> HeroInfo {
    let Some(latest) = metadata.gacha_events.iter().max_by_key(|event| event.from) else {
        return HeroInfo {
            version: "—".to_owned(),
            title: "原神".to_owned(),
            subtitle: "欢迎使用茜特拉莉工具箱".to_owned(),
        };
    };
    let version = latest.version.clone();
    let mut events: Vec<_> = metadata
        .gacha_events
        .iter()
        .filter(|event| {
            event.version == version && matches!(event.gacha_type, 301 | 400)
        })
        .collect();
    events.sort_by_key(|event| (event.gacha_type != 301, event.from));
    let title = events
        .iter()
        .find(|event| event.gacha_type == 301)
        .or_else(|| events.first())
        .map(|event| event.name.clone())
        .unwrap_or_else(|| "原神".to_owned());
    let mut names: Vec<String> = Vec::new();
    for event in &events {
        for item_id in &event.up_orange {
            if let Some(info) = metadata.item(*item_id) {
                if info.is_avatar && !names.iter().any(|name| name == &info.name) {
                    names.push(info.name.clone());
                }
            }
        }
    }
    let subtitle = if names.is_empty() {
        format!("版本 {version} 现已开启")
    } else {
        format!("{} 祈愿限时开启", names.join(" + "))
    };
    HeroInfo {
        version,
        title,
        subtitle,
    }
}

impl AppView {
    pub(super) fn enter_home(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Home;
        self.home.window_visible = true;
        self.home.slide_changed_at = Some(Instant::now());
        if self.home.data.is_none() && !self.home.loading {
            self.load_home_content(cx);
        } else {
            self.start_home_video(cx);
        }
    }

    pub(super) fn load_home_content(&mut self, cx: &mut Context<Self>) {
        if self.home.loading {
            return;
        }
        let data_dir = self.data_dir();
        let fetch_dir = data_dir.clone();
        self.home.loading = true;
        self.home.error.clear();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { crate::home::fetch(&fetch_dir) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.home.loading = false;
                match result {
                    Ok(data) => {
                        let banner_count = data.banners.len();
                        let background_count = data.backgrounds.len();
                        let covers: Vec<Option<Arc<RenderImage>>> = data
                            .backgrounds
                            .iter()
                            .map(|background| {
                                if background.cover_image.is_empty() {
                                    None
                                } else {
                                    crate::home::load_background_image(Path::new(
                                        &background.cover_image,
                                    ))
                                }
                            })
                            .collect();
                        let missing_video_urls: Vec<String> = data
                            .backgrounds
                            .iter()
                            .filter(|background| {
                                !background.video_url.is_empty()
                                    && (background.video_file.is_empty()
                                        || !Path::new(&background.video_file).is_file())
                            })
                            .map(|background| background.video_url.clone())
                            .collect();
                        this.home.data = Some(data);
                        this.home.covers = covers;
                        if background_count == 0 {
                            this.home.slide_index = 0;
                            this.home.transition_from = None;
                            this.home.transition_started = None;
                        } else if this.home.slide_index >= background_count {
                            this.home.slide_index = 0;
                            this.home.transition_from = None;
                            this.home.transition_started = None;
                        }
                        if banner_count == 0 {
                            this.home.banner_index = 0;
                        } else if this.home.banner_index >= banner_count {
                            this.home.banner_index = 0;
                        }
                        this.home.video_failed_path = None;
                        this.home.slide_changed_at = Some(Instant::now());
                        this.home.error.clear();
                        if this.page == Page::Home {
                            this.start_home_video(cx);
                        }
                        if !missing_video_urls.is_empty() {
                            let video_dir = crate::home::cache_dir(&data_dir);
                            let save_dir = data_dir.clone();
                            cx.spawn(async move |this, cx| {
                                let updates = cx
                                    .background_spawn(async move {
                                        let mut updates = Vec::new();
                                        for url in missing_video_urls {
                                            if let Ok(path) =
                                                crate::home::download_image(&url, &video_dir)
                                            {
                                                updates.push((
                                                    url,
                                                    path.to_string_lossy().into_owned(),
                                                ));
                                            }
                                        }
                                        updates
                                    })
                                    .await;
                                if updates.is_empty() {
                                    return;
                                }
                                let _ = this.update(cx, |this, cx| {
                                    let mut changed = false;
                                    if let Some(data) = this.home.data.as_mut() {
                                        for (url, path) in updates {
                                            if let Some(background) = data
                                                .backgrounds
                                                .iter_mut()
                                                .find(|background| background.video_url == url)
                                            {
                                                background.video_file = path;
                                                changed = true;
                                            }
                                        }
                                        if changed {
                                            let _ = crate::home::save_cached(&save_dir, data);
                                        }
                                    }
                                    if changed {
                                        this.home.video_failed_path = None;
                                        if this.page == Page::Home {
                                            this.start_home_video(cx);
                                        }
                                        cx.notify();
                                    }
                                });
                            })
                            .detach();
                        }
                    }
                    Err(error) => {
                        this.home.error = format!("{error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 切换到指定轮播页，并按需延迟启动该页的视频解码。
    pub(super) fn set_home_slide(
        &mut self,
        index: usize,
        animate: bool,
        cx: &mut Context<Self>,
    ) {
        let count = self.home.background_count();
        if count == 0 {
            return;
        }
        let index = index % count;
        let old = self.home.slide_index.min(count - 1);
        if old != index {
            if animate && !cx.reduce_motion() {
                self.home.transition_from = Some(old);
                self.home.transition_started = Some(Instant::now());
            } else {
                self.home.transition_from = None;
                self.home.transition_started = None;
            }
            self.home.transition_serial = self.home.transition_serial.wrapping_add(1);
            self.home.slide_index = index;
        }
        self.home.slide_changed_at = Some(Instant::now());
        self.start_home_video(cx);
        cx.notify();
    }

    pub(super) fn toggle_home_slide_playing(&mut self, cx: &mut Context<Self>) {
        self.home.slide_playing = !self.home.slide_playing;
        self.home.slide_changed_at = Some(Instant::now());
        self.home.apply_video_playing();
        if self.home.slide_playing && self.home.video.is_none() {
            self.start_home_video(cx);
        }
        cx.notify();
    }

    /// 每次轮询推进主页轮播计时，并在窗口隐藏/离开主页时暂停视频。
    pub(super) fn tick_home_carousel(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Home {
            if self.home.video.is_some() || self.home.video_slide.is_some() {
                self.home.stop_video();
                cx.notify();
            }
            return;
        }
        let count = self.home.background_count();
        if count == 0 {
            return;
        }
        if self.home.slide_index >= count {
            self.home.slide_index = 0;
        }
        let mut changed = false;
        if let Some(started) = self.home.transition_started {
            if started.elapsed() >= Duration::from_millis(HOME_SLIDE_FADE_MS + 120) {
                self.home.transition_from = None;
                self.home.transition_started = None;
                changed = true;
            }
        }
        self.home.apply_video_playing();
        if self.home.effective_playing() {
            let started = *self
                .home
                .slide_changed_at
                .get_or_insert_with(Instant::now);
            if started.elapsed() >= HOME_SLIDE_INTERVAL {
                let next = (self.home.slide_index + 1) % count;
                self.set_home_slide(next, true, cx);
                return;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// 为当前轮播页启动（或重建）视频解码线程，并启动逐帧刷新任务。
    pub(super) fn start_home_video(&mut self, cx: &mut Context<Self>) {
        self.home.stop_video();
        if self.page != Page::Home {
            return;
        }
        let Some(data) = self.home.data.as_ref() else {
            return;
        };
        let index = self.home.slide_index;
        let Some(background) = data.backgrounds.get(index) else {
            return;
        };
        let path = background.video_file.clone();
        if path.is_empty() || !Path::new(&path).is_file() {
            return;
        }
        if self.home.video_failed_path.as_deref() == Some(path.as_str()) {
            return;
        }
        let Some(video) = VideoHandle::spawn(Path::new(&path), self.home.effective_playing())
        else {
            self.home.video_failed_path = Some(path);
            return;
        };
        self.home.video = Some(video);
        self.home.video_slide = Some(index);
        let generation = self.home.video_generation;
        cx.spawn(async move |this, cx| {
            let mut interval_ms = 16u64;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(interval_ms))
                    .await;
                let next = this.update(cx, |this, cx| {
                    if this.home.video_generation != generation {
                        return None;
                    }
                    let Some(video) = &this.home.video else {
                        return None;
                    };
                    if video.is_failed() {
                        let failed_path = this
                            .home
                            .data
                            .as_ref()
                            .and_then(|data| data.backgrounds.get(this.home.slide_index))
                            .map(|background| background.video_file.clone())
                            .unwrap_or_default();
                        this.home.video = None;
                        this.home.video_slide = None;
                        this.home.video_frame = None;
                        if !failed_path.is_empty() {
                            this.home.video_failed_path = Some(failed_path);
                        }
                        cx.notify();
                        return None;
                    }
                    let (version, frame) = video.latest();
                    let mut changed = false;
                    if version != this.home.video_seen_version {
                        this.home.video_seen_version = version;
                        if let Some(frame) = frame {
                            this.home.video_frame = Some(frame);
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                    Some(if this.home.effective_playing() { 16 } else { 80 })
                });
                match next {
                    Ok(Some(next_interval)) => interval_ms = next_interval,
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// 主窗口从托盘恢复显示后调用。
    pub(super) fn show_home_window(&mut self, cx: &mut Context<Self>) {
        if !self.home.window_visible {
            self.home.window_visible = true;
            self.home.slide_changed_at = Some(Instant::now());
            self.home.apply_video_playing();
            if self.page == Page::Home
                && self.home.slide_playing
                && self.home.video.is_none()
            {
                self.start_home_video(cx);
            }
            cx.notify();
        }
    }

    /// 检查官方正式版与预下载版本；`manual` 为真时会通过状态栏反馈检查结果。
    pub(super) fn check_game_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.home.game_update_checking {
            if manual {
                self.notice = "正在检查游戏更新…".to_owned();
                cx.notify();
            }
            return;
        }
        if self.home.game_update_action || game_update::is_busy() {
            if manual {
                self.notice = "游戏更新任务进行中，请稍候".to_owned();
                cx.notify();
            }
            return;
        }
        let Some(info) = self.launch.game_info.clone() else {
            if manual {
                self.notice = "请先设置有效的游戏路径".to_owned();
                cx.notify();
            }
            return;
        };
        let data_dir = self.data_dir();
        if self.home.game_update.is_none() {
            self.home.game_update = game_update::load_cached_check(&data_dir, &info);
        }
        self.home.game_update_checking = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { game_update::check(&data_dir, &info) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.home.game_update_checking = false;
                match result {
                    Ok(check) => {
                        let has_offer = check.update_available
                            || check.preview_target.is_some()
                            || (check.cache_ready && check.cached_target.is_some());
                        if manual && !has_offer {
                            this.notice =
                                format!("游戏当前已是最新版本（{}）", check.local_version);
                        }
                        this.home.game_update = Some(check);
                    }
                    Err(error) => {
                        if manual {
                            this.notice = format!("检查游戏更新失败: {error}");
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 将可用的预下载版本下载到游戏目录的区块缓存。
    pub(super) fn start_predownload(&mut self, cx: &mut Context<Self>) {
        let Some(info) = self.launch.game_info.clone() else {
            self.notice = "请先设置有效的游戏路径".to_owned();
            cx.notify();
            return;
        };
        if self.home.game_update_action || game_update::is_busy() {
            self.notice = "已有游戏更新任务正在进行中".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        self.home.game_update_action = true;
        self.home.game_update_progress = ProgressSnapshot {
            busy: true,
            stage: "预下载".to_owned(),
            message: "正在准备…".to_owned(),
            ..Default::default()
        };
        self.notice = "正在预下载游戏更新…".to_owned();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { game_update::predownload(&data_dir, &info) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.home.game_update_action = false;
                this.home.game_update_progress = game_update::progress();
                match result {
                    Ok(Some(version)) => {
                        this.notice = format!("预下载 v{version} 已完成，可在主页合并安装");
                    }
                    Ok(None) => {
                        this.notice = "当前没有可用的预下载".to_owned();
                    }
                    Err(error) => {
                        this.notice = format!("预下载失败: {error}");
                    }
                }
                this.check_game_update(false, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 安装正式版更新；`allow_preview` 为真时允许提前合并已缓存的预下载版本。
    pub(super) fn start_install_game_update(
        &mut self,
        allow_preview: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.elevated {
            self.notice = "请先在「设置」中以管理员权限重启程序".to_owned();
            cx.notify();
            return;
        }
        let Some(info) = self.launch.game_info.clone() else {
            self.notice = "请先设置有效的游戏路径".to_owned();
            cx.notify();
            return;
        };
        if self.launch.game_status.running || game_update::game_process_running(&info) {
            self.notice = "检测到游戏正在运行，请先关闭游戏后再更新".to_owned();
            cx.notify();
            return;
        }
        if self.home.game_update_action || game_update::is_busy() {
            self.notice = "已有游戏更新任务正在进行中".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        self.home.game_update_action = true;
        self.home.game_update_progress = ProgressSnapshot {
            busy: true,
            stage: if allow_preview {
                "合并预下载".to_owned()
            } else {
                "更新游戏".to_owned()
            },
            message: "正在准备…".to_owned(),
            ..Default::default()
        };
        self.notice = if allow_preview {
            "正在合并预下载…".to_owned()
        } else {
            "正在更新游戏…".to_owned()
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    game_update::install(&data_dir, &info, allow_preview)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.home.game_update_action = false;
                this.home.game_update_progress = game_update::progress();
                this.refresh_game_info();
                this.launch.game_status = game::status();
                match result {
                    Ok(Some(version)) => {
                        this.notice = if allow_preview {
                            format!("预下载已合并，游戏版本已更新为 {version}")
                        } else {
                            format!("游戏已更新到版本 {version}")
                        };
                    }
                    Ok(None) => {
                        this.notice = "当前没有可安装的更新".to_owned();
                    }
                    Err(error) => {
                        this.notice = format!("更新失败: {error}");
                    }
                }
                this.check_game_update(false, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// 定时轮询后台更新进度，返回界面是否需要刷新。
    pub(super) fn sync_game_update_progress(&mut self) -> bool {
        let mut changed = false;
        let snapshot = game_update::progress();
        if snapshot != self.home.game_update_progress {
            self.home.game_update_progress = snapshot;
            changed = true;
        }
        let install = game_install::progress();
        if install != self.home.install_progress {
            self.home.install_progress = install;
            changed = true;
        }
        changed
    }

    pub(super) fn open_external_link(&mut self, url: &str, cx: &mut Context<Self>) {
        let url = url.trim().to_owned();
        if url.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { system::shell_open(&url, "", "") })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.notice = format!("打开链接失败: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open_screenshot_folder(&mut self, cx: &mut Context<Self>) {
        let game_path = self.config.game_path.trim().to_owned();
        let mut target = None;
        if !game_path.is_empty() {
            if let Some(dir) = Path::new(&game_path).parent() {
                let screenshot_dir = dir.join("ScreenShot");
                if screenshot_dir.is_dir() {
                    target = Some(screenshot_dir.to_string_lossy().into_owned());
                }
            }
        }
        let Some(target) = target else {
            self.notice = "未找到游戏截图文件夹，请确认游戏路径设置正确".to_owned();
            cx.notify();
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { system::shell_open(&target, "", "") })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.notice = format!("打开截图文件夹失败: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn home_slide_source(&self, index: usize) -> Option<ImageSource> {
        let data = self.home.data.as_ref()?;
        let background = data.backgrounds.get(index)?;
        if self.home.video_slide == Some(index) {
            if let Some(frame) = self.home.video_frame.as_ref() {
                return Some(ImageSource::Render(frame.clone()));
            }
        }
        if let Some(Some(image)) = self.home.covers.get(index) {
            return Some(ImageSource::Render(image.clone()));
        }
        if !background.cover_image.is_empty() && Path::new(&background.cover_image).is_file() {
            return Some(ImageSource::from(PathBuf::from(&background.cover_image)));
        }
        None
    }

    /// 主页整窗背景：四张背景轮播 + 切换淡入 + 中性暗色遮罩。
    pub(super) fn render_home_background(&self) -> AnyElement {
        let mut layer = div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .overflow_hidden();
        let count = self.home.background_count();
        if count == 0 {
            return layer.into_any_element();
        }
        let current = self.home.slide_index.min(count - 1);
        let old = self
            .home
            .transition_from
            .filter(|index| *index < count && *index != current);
        if let Some(old_index) = old {
            if let Some(source) = self.home_slide_source(old_index) {
                layer = layer.child(home_slide_layer(source));
            }
        }
        if let Some(source) = self.home_slide_source(current) {
            if old.is_some() {
                let serial = self.home.transition_serial;
                let animation = Animation::new(Duration::from_millis(HOME_SLIDE_FADE_MS))
                    .with_easing(|t| 1.0 - (1.0 - t) * (1.0 - t));
                layer = layer.child(
                    div()
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .size_full()
                        .child(
                            img(source)
                                .absolute()
                                .top(px(0.))
                                .left(px(0.))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .with_animation(("home-slide-fade", serial), animation, |el, t| {
                            el.opacity(t)
                        }),
                );
            } else {
                layer = layer.child(home_slide_layer(source));
            }
        }
        layer
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .bottom(px(0.))
                    .w(px(680.))
                    .bg(gradient(
                        90.,
                        rgba(0x0B1322E6),
                        rgba(0x0B132200),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .h(px(320.))
                    .bg(gradient(
                        180.,
                        rgba(0x05080F00),
                        rgba(0x05080F99),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(110.))
                    .bg(gradient(
                        180.,
                        rgba(0x05080F59),
                        rgba(0x05080F00),
                    )),
            )
            .into_any_element()
    }

    /// 后台检查兑换码是否有更新，用于首页提示。
    pub(super) fn check_redeem_notice(&mut self, cx: &mut Context<Self>) {
        if self.home.redeem_notice_checking {
            return;
        }
        self.home.redeem_notice_checking = true;
        self.home.redeem_notice_last_attempt = Some(Instant::now());
        let oversea = self.is_oversea_game();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { redeem::fetch(oversea) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.home.redeem_notice_checking = false;
                if let Ok(codes) = result {
                    this.apply_redeem_codes(&codes);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 定时器调用：每 30 分钟检查一次是否有新兑换码。
    pub(super) fn auto_check_redeem_notice(&mut self, cx: &mut Context<Self>) {
        if self.home.redeem_notice_checking {
            return;
        }
        let due = self
            .home
            .redeem_notice_last_attempt
            .map(|last| last.elapsed() >= Duration::from_secs(30 * 60))
            .unwrap_or(true);
        if due {
            self.check_redeem_notice(cx);
        }
    }

    /// 根据最新拉取的兑换码更新首页提示。
    pub(super) fn apply_redeem_codes(&mut self, codes: &[RedeemCode]) {
        let today = chrono::Local::now().date_naive();
        let active: Vec<RedeemCode> = codes
            .iter()
            .filter(|item| !redeem::is_expired(item, today))
            .cloned()
            .collect();
        if active.is_empty() {
            self.home.new_redeem_codes.clear();
            self.home.new_redeem_fingerprint.clear();
            return;
        }
        let fingerprint = redeem::fingerprint(&active);
        if self.config.redeem_seen_fingerprint.is_empty() {
            // 首次运行只记录基线，不把已有兑换码当成“新兑换码”提示
            self.config.redeem_seen_fingerprint = fingerprint;
            self.save_config();
            self.home.new_redeem_codes.clear();
            self.home.new_redeem_fingerprint.clear();
            return;
        }
        if fingerprint == self.config.redeem_seen_fingerprint {
            self.home.new_redeem_codes.clear();
            self.home.new_redeem_fingerprint.clear();
            return;
        }
        self.home.new_redeem_codes = active;
        self.home.new_redeem_fingerprint = fingerprint;
    }

    /// 用户点击「知道了」或「查看详情」后，记录当前指纹并关闭首页提示。
    pub(super) fn mark_redeem_notice_seen(&mut self) {
        if !self.home.new_redeem_fingerprint.is_empty() {
            self.config.redeem_seen_fingerprint = self.home.new_redeem_fingerprint.clone();
            self.save_config();
        }
        self.home.new_redeem_codes.clear();
        self.home.new_redeem_fingerprint.clear();
    }

    /// 主页左上角的新兑换码提示卡片。
    fn render_home_redeem_notice_card(&self, view: &Entity<AppView>) -> Option<AnyElement> {
        if self.home.new_redeem_codes.is_empty() {
            return None;
        }
        let today = chrono::Local::now().date_naive();
        let mut card = v_flex()
            .w_full()
            .rounded(px(10.))
            .bg(rgba(0x0B132299))
            .border_1()
            .border_color(rgba(0xFFFFFF1F))
            .p(px(14.))
            .gap(px(8.))
            .shadow(vec![
                BoxShadow::new(px(0.), px(12.), rgba(0x00000080).into()).blur_radius(px(28.))
            ]);

        card = card.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(icon_tile(
                    IconName::Ticket,
                    rgba(0xFFFFFF22),
                    rgb(0xFFE3AE),
                    30.,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child("新兑换码"),
                )
                .child(chip(
                    format!("{} 个", self.home.new_redeem_codes.len()),
                    rgba(0xFFFFFF1F),
                    rgba(0xFFFFFFB8),
                )),
        );

        for item in self.home.new_redeem_codes.iter().take(3) {
            let codes = item
                .codes
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("  ");
            let mut row = h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(rgba(0xFFFFFF0F));
            row = row.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(0xFFFFFFE6))
                    .child(codes),
            );
            if let Some(validity) = redeem::remaining_text(item, today) {
                row = row.child(chip(validity, rgba(0xFFFFFF1F), rgb(0xFFE3AE)));
            }
            card = card.child(row);
        }
        if self.home.new_redeem_codes.len() > 3 {
            card = card.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgba(0xFFFFFF99))
                    .child(format!(
                        "……以及另外 {} 个兑换码",
                        self.home.new_redeem_codes.len() - 3
                    )),
            );
        }

        let view_detail = view.clone();
        let view_dismiss = view.clone();
        card = card.child(
            h_flex()
                .w_full()
                .gap(px(8.))
                .child(
                    Button::new("home-redeem-view")
                        .label("查看详情")
                        .icon(IconName::ArrowRight)
                        .outline()
                        .compact()
                        .on_click(move |_, _, cx| {
                            view_detail.update(cx, |this, cx| {
                                this.mark_redeem_notice_seen();
                                this.enter_daily_note(cx);
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("home-redeem-dismiss")
                        .label("知道了")
                        .ghost()
                        .compact()
                        .on_click(move |_, _, cx| {
                            view_dismiss.update(cx, |this, cx| {
                                this.mark_redeem_notice_seen();
                                cx.notify();
                            });
                        }),
                ),
        );
        Some(card.into_any_element())
    }

    pub(super) fn render_home(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let hero = hero_info(&self.metadata);
        let mut root = v_flex().relative().size_full().overflow_hidden();
        let count = self.home.background_count();
        let current_background_link = self
            .home
            .data
            .as_ref()
            .and_then(|data| data.backgrounds.get(self.home.slide_index))
            .map(|background| background.link.clone())
            .filter(|link| !link.is_empty());
        let hot_link = current_background_link.or_else(|| {
            self.home
                .data
                .as_ref()
                .and_then(|data| data.banners.first())
                .map(|banner| banner.link.clone())
                .filter(|link| !link.is_empty())
        });

        // 顶部居中轮播圆点
        if count > 1 {
            let current = self.home.slide_index.min(count - 1);
            let mut dots = h_flex().items_center().gap(px(10.));
            for index in 0..count {
                let active = index == current;
                let view_dot = view.clone();
                dots = dots.child(
                    h_flex()
                        .id(("home-slide-dot", index))
                        .size(px(18.))
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .when(active, |el| el.bg(rgba(0xFFFFFF24)))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            view_dot.update(cx, |this, cx| {
                                this.set_home_slide(index, true, cx);
                            });
                        })
                        .child(
                            div()
                                .rounded(px(999.))
                                .size(px(if active { 8. } else { 6. }))
                                .bg(if active {
                                    rgb(0xFFFFFF)
                                } else {
                                    rgba(0xFFFFFF73)
                                }),
                        ),
                );
            }
            root = root.child(
                h_flex()
                    .id("home-slide-dots")
                    .absolute()
                    .top(px(6.))
                    .left(px(0.))
                    .right(px(0.))
                    .justify_center()
                    .child(
                        h_flex()
                            .items_center()
                            .px(px(14.))
                            .py(px(7.))
                            .rounded(px(999.))
                            .bg(rgba(0x05080F59))
                            .child(dots),
                    ),
            );
        }

        let mut hero_actions = h_flex().pt(px(14.)).items_center().gap(px(10.));
        if let Some(link) = hot_link {
            let view_hot = view.clone();
            hero_actions = hero_actions.child(
                h_flex()
                    .id("home-version-hot")
                    .px(px(16.))
                    .py(px(8.))
                    .rounded(px(999.))
                    .bg(rgba(0x00000073))
                    .border_1()
                    .border_color(rgba(0xFFFFFF33))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgba(0x00000099)))
                    .on_click(move |_, _, cx| {
                        let link = link.clone();
                        view_hot.update(cx, |this, cx| {
                            this.open_external_link(&link, cx);
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xFFFFFF))
                            .child("版本热点"),
                    ),
            );
        }
        let view_pause = view.clone();
        let playing = self.home.slide_playing;
        let pause_glyph: AnyElement = if playing {
            h_flex()
                .gap(px(4.))
                .child(div().w(px(4.)).h(px(14.)).rounded(px(1.)).bg(rgb(0xFFFFFF)))
                .child(div().w(px(4.)).h(px(14.)).rounded(px(1.)).bg(rgb(0xFFFFFF)))
                .into_any_element()
        } else {
            icon(IconName::Play, 14., rgb(0xFFFFFF)).into_any_element()
        };
        hero_actions = hero_actions.child(
            h_flex()
                .id("home-slide-toggle")
                .size(px(36.))
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .bg(rgba(0x00000073))
                .border_1()
                .border_color(rgba(0xFFFFFF33))
                .cursor_pointer()
                .hover(|style| style.bg(rgba(0x00000099)))
                .on_click(move |_, _, cx| {
                    view_pause.update(cx, |this, cx| {
                        this.toggle_home_slide_playing(cx);
                    });
                })
                .child(pause_glyph),
        );

        let hero_block = v_flex()
            .w_full()
            .gap(px(4.))
            .child(
                h_flex().w_full().child(
                    h_flex()
                        .items_center()
                        .px(px(16.))
                        .py(px(8.))
                        .rounded(px(999.))
                        .bg(rgba(0x0B1322A6))
                        .border_1()
                        .border_color(rgba(0xFFFFFF33))
                        .shadow(vec![BoxShadow::new(
                            px(0.),
                            px(4.),
                            rgba(0x00000040).into(),
                        )
                        .blur_radius(px(12.))])
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child("茜特拉莉工具箱"),
                        ),
                ),
            )
            .child(
                div()
                    .pt(px(12.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(0xFFFFFFCC))
                    .child(format!("VERSION {}", hero.version)),
            )
            .child(
                div()
                    .text_size(px(44.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xFFFFFF))
                    .child(hero.title.clone()),
            )
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xFFE3AE))
                    .child(hero.subtitle.clone()),
            )
            .child(hero_actions);

        let mut left = v_flex()
            .id("home-left-scroll")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .bottom(px(0.))
            .w(px(416.))
            .p(px(26.))
            .pt(px(20.))
            .gap(px(12.))
            .overflow_y_scroll()
            .child(hero_block)
            .child(div().flex_1().min_h(px(10.)));
        if let Some(card) = self.render_home_redeem_notice_card(view) {
            left = left.child(card);
        }
        if let Some(card) = self.render_home_game_update_card(view) {
            left = left.child(card);
        }
        left = left.child(self.render_home_info_card(view));
        left = left.child(self.render_home_sign_card(view, p));
        root = root.child(left);

        // 右侧悬浮快捷栏
        let mut rail = v_flex()
            .absolute()
            .right(px(22.))
            .top(px(120.))
            .gap(px(4.))
            .p(px(6.))
            .rounded(px(999.))
            .bg(rgba(0x0B132280))
            .border_1()
            .border_color(rgba(0xFFFFFF1F))
            .shadow(vec![
                BoxShadow::new(px(0.), px(8.), rgba(0x0000004D).into()).blur_radius(px(18.))
            ]);
        {
            let view_check = view.clone();
            rail = rail.child(home_rail_button(
                "home-rail-game-update",
                IconName::Download,
                move |cx| {
                    view_check.update(cx, |this, cx| {
                        this.check_game_update(true, cx);
                    });
                },
            ));
        }
        {
            let view_refresh = view.clone();
            rail = rail.child(home_rail_button(
                "home-rail-refresh",
                IconName::Bell,
                move |cx| {
                    view_refresh.update(cx, |this, cx| this.load_home_content(cx));
                },
            ));
        }
        {
            let view_note = view.clone();
            rail = rail.child(home_rail_button(
                "home-rail-note",
                IconName::Clock,
                move |cx| {
                    view_note.update(cx, |this, cx| {
                        this.enter_daily_note(cx);
                        cx.notify();
                    });
                },
            ));
        }
        {
            let view_folder = view.clone();
            rail = rail.child(home_rail_button(
                "home-rail-screenshot",
                IconName::FolderOpen,
                move |cx| {
                    view_folder.update(cx, |this, cx| {
                        this.open_screenshot_folder(cx);
                        cx.notify();
                    });
                },
            ));
        }
        {
            let view_settings = view.clone();
            rail = rail.child(home_rail_button(
                "home-rail-settings",
                IconName::Settings,
                move |cx| {
                    view_settings.update(cx, |this, cx| {
                        this.page = Page::Settings;
                        cx.notify();
                    });
                },
            ));
        }
        root = root.child(rail);

        // 右下角启动按钮
        let running = self.launch.game_status.running;
        let launching = self.launch.launching;
        let view_launch = view.clone();
        let launch_label = if launching {
            "正在启动…"
        } else if running {
            "游戏运行中"
        } else {
            "开始游戏"
        };
        let launch_button = h_flex()
            .id("home-launch")
            .items_center()
            .justify_center()
            .gap(px(10.))
            .min_w(px(208.))
            .px(px(40.))
            .py(px(16.))
            .rounded(px(999.))
            .bg(rgb(0xF2C94C))
            .shadow(vec![
                BoxShadow::new(px(0.), px(10.), rgba(0x00000059).into()).blur_radius(px(24.))
            ])
            .when(!launching && !running, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(rgb(0xFFD966)))
            })
            .child(icon(IconName::Play, 18., rgb(0x17130A)))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0x17130A))
                    .child(launch_label),
            )
            .on_click(move |_, _, cx| {
                view_launch.update(cx, |this, cx| {
                    if !this.launch.launching && !this.launch.game_status.running {
                        this.do_launch(cx);
                        cx.notify();
                    }
                });
            });

        let mut launch_area = v_flex()
            .absolute()
            .right(px(34.))
            .bottom(px(30.))
            .items_end()
            .gap(px(8.));
        if running {
            let view_kill = view.clone();
            launch_area = launch_area.child(
                h_flex()
                    .id("home-kill")
                    .items_center()
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(7.))
                    .rounded(px(999.))
                    .bg(rgba(0x0B1322CC))
                    .border_1()
                    .border_color(rgba(0xFFFFFF33))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgba(0xFFFFFF22)))
                    .on_click(move |_, _, cx| {
                        view_kill.update(cx, |this, cx| {
                            this.kill_game();
                            cx.notify();
                        });
                    })
                    .child(icon(IconName::Square, 12., rgb(0xFFFFFF)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(0xFFFFFF))
                            .child("结束游戏"),
                    ),
            );
        }
        launch_area = launch_area.child(launch_button);
        root = root.child(launch_area);

        root.into_any_element()
    }

    /// 主页左上角的游戏更新 / 预下载卡片，仅在有可操作内容或任务进行中时显示。
    fn render_home_game_update_card(&self, view: &Entity<AppView>) -> Option<AnyElement> {
        let progress = &self.home.game_update_progress;
        let check = self.home.game_update.as_ref();
        let busy = self.home.game_update_action || progress.busy;
        let update_available = check.map(|item| item.update_available).unwrap_or(false);
        let preview_target = check.and_then(|item| item.preview_target.clone());
        let cache_ready = check.map(|item| item.cache_ready).unwrap_or(false);
        let cached_target = check.and_then(|item| item.cached_target.clone());
        let cache_hint = cache_ready && cached_target.is_some();
        let has_merge_target = update_available
            && cache_ready
            && cached_target.as_deref() == check.and_then(|item| item.release_version.as_deref());
        let has_preview_merge = preview_target.is_some()
            && cache_ready
            && cached_target.as_deref() == preview_target.as_deref();

        if !(busy || update_available || preview_target.is_some() || cache_hint) {
            return None;
        }

        let local_version = check
            .map(|item| item.local_version.clone())
            .unwrap_or_default();
        let game_running = self.launch.game_status.running;
        let can_apply = self.elevated && !game_running && !busy;
        let can_download = self.elevated && !busy;

        let mut card = v_flex()
            .w_full()
            .rounded(px(10.))
            .bg(rgba(0x0B132299))
            .border_1()
            .border_color(rgba(0xFFFFFF1F))
            .p(px(14.))
            .gap(px(10.))
            .shadow(vec![
                BoxShadow::new(px(0.), px(12.), rgba(0x00000080).into()).blur_radius(px(28.))
            ]);

        // 标题行
        card = card.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(icon_tile(
                    IconName::Download,
                    rgba(0xFFFFFF22),
                    rgb(0xFFE3AE),
                    30.,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child("游戏更新"),
                )
                .when(!local_version.is_empty(), |el| {
                    el.child(chip(
                        format!("当前 {local_version}"),
                        rgba(0xFFFFFF1F),
                        rgba(0xFFFFFFB8),
                    ))
                }),
        );

        if busy {
            let percent = progress.percent.unwrap_or(0);
            let bar_width = (336.0 * percent as f32 / 100.0).max(2.0);
            let heading = if progress.stage.is_empty() {
                "正在处理…".to_owned()
            } else {
                progress.stage.clone()
            };
            let message = if progress.message.is_empty() {
                "正在准备…".to_owned()
            } else {
                progress.message.clone()
            };
            card = card.child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(rgba(0xFFFFFF0F))
                    .border_1()
                    .border_color(rgba(0xFFFFFF1F))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgba(0xFFFFFFE6))
                                    .child(heading),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgba(0xFFFFFFB3))
                                    .child(format!("{percent}%")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(0xFFFFFFB3))
                            .child(message),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.))
                            .rounded(px(999.))
                            .bg(rgba(0xFFFFFF26))
                            .child(
                                div()
                                    .w(px(bar_width))
                                    .h(px(6.))
                                    .rounded(px(999.))
                                    .bg(gradient(90., rgb(0x45A4EF), rgb(0x9BD4FF))),
                            ),
                    )
                    .when(progress.total_bytes > 0, |el| {
                        el.child(
                            div()
                                .text_size(px(10.5))
                                .text_color(rgba(0xFFFFFF99))
                                .child(format!(
                                    "{:.1} MB / {:.1} MB",
                                    progress.done_bytes as f64 / 1_048_576.0,
                                    progress.total_bytes as f64 / 1_048_576.0
                                )),
                        )
                    }),
            );
        } else {
            if update_available {
                let target = check
                    .and_then(|item| item.release_version.clone())
                    .unwrap_or_default();
                let subtitle = if has_merge_target {
                    format!("当前 {local_version} → {target}，已有预下载缓存，更新将替换游戏文件，请先关闭游戏")
                } else {
                    format!("当前 {local_version} → {target}，更新将替换游戏文件，请先关闭游戏")
                };
                card = card.child(
                    v_flex()
                        .w_full()
                        .gap(px(6.))
                        .p(px(10.))
                        .rounded(px(12.))
                        .bg(rgba(0xFFFFFF0F))
                        .border_1()
                        .border_color(rgba(0xFFFFFF1F))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    v_flex()
                                        .gap(px(2.))
                                        .flex_1()
                                        .min_w(px(0.))
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .child(format!("发现新版本 v{target}")),
                                                )
                                                .when(has_merge_target, |el| {
                                                    el.child(chip(
                                                        "缓存已就绪",
                                                        rgba(0x3FA36B38),
                                                        rgb(0xB6F5D0),
                                                    ))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(rgba(0xFFFFFFB3))
                                                .child(subtitle),
                                        ),
                                )
                                .child(home_update_pill(
                                    "home-game-update-install",
                                    "更新游戏".to_owned(),
                                    IconName::Download,
                                    true,
                                    can_apply,
                                    view,
                                    |this, cx| this.start_install_game_update(false, cx),
                                )),
                        ),
                );
            }

            if let Some(preview) = preview_target.clone() {
                let ready_for_preview = has_preview_merge;
                let (title, subtitle, label, icon, is_merge) = if ready_for_preview {
                    (
                        format!("预下载 v{preview} 缓存齐全"),
                        "合并将替换游戏文件，请先关闭游戏；提前合并可能导致暂时无法进入游戏".to_owned(),
                        "合并预下载".to_owned(),
                        IconName::CircleCheck,
                        true,
                    )
                } else {
                    (
                        format!("预下载 v{preview} 可用"),
                        "边玩边下，只写入游戏目录的 chunk 缓存，不影响当前游戏".to_owned(),
                        "开始预下载".to_owned(),
                        IconName::Download,
                        false,
                    )
                };
                let id = if ready_for_preview {
                    "home-game-update-merge"
                } else {
                    "home-game-update-predownload"
                };
                let primary = !ready_for_preview;
                let enabled = if is_merge { can_apply } else { can_download };
                card = card.child(
                    v_flex()
                        .w_full()
                        .gap(px(6.))
                        .p(px(10.))
                        .rounded(px(12.))
                        .bg(rgba(0xFFFFFF0F))
                        .border_1()
                        .border_color(rgba(0xFFFFFF1F))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    v_flex()
                                        .gap(px(2.))
                                        .flex_1()
                                        .min_w(px(0.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(rgba(0xFFFFFFB3))
                                                .child(subtitle),
                                        ),
                                )
                                .child(home_update_pill(
                                    id,
                                    label,
                                    icon,
                                    primary,
                                    enabled,
                                    view,
                                    move |this, cx| {
                                        if is_merge {
                                            this.start_install_game_update(true, cx);
                                        } else {
                                            this.start_predownload(cx);
                                        }
                                    },
                                )),
                        ),
                );
            }

            if !self.elevated {
                card = card.child(
                    h_flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon(IconName::TriangleAlert, 12., rgb(0xFFC98A)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0xFFC98A))
                                .child("需要管理员权限才能下载或安装更新"),
                        ),
                );
            } else if game_running && (update_available || has_preview_merge) {
                card = card.child(
                    h_flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon(IconName::TriangleAlert, 12., rgb(0xFFC98A)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0xFFC98A))
                                .child("游戏运行中，更新或合并前请先关闭游戏"),
                        ),
                );
            }
        }

        Some(animate_enter(card.relative(), "home-game-update-card", 6.0, 220))
    }

    fn render_home_info_card(&self, view: &Entity<AppView>) -> AnyElement {
        let data = self.home.data.as_ref();
        let banners = data.map(|data| data.banners.as_slice()).unwrap_or(&[]);
        let banner = if banners.is_empty() {
            None
        } else {
            banners
                .get(self.home.banner_index)
                .or_else(|| banners.first())
        };

        let mut image_area = div()
            .relative()
            .w_full()
            .h(px(124.))
            .overflow_hidden()
            .bg(gradient(135., rgb(0x203A5E), rgb(0x2D507E)));
        if let Some(banner) = banner {
            let path = PathBuf::from(&banner.image);
            if path.is_file() {
                image_area = image_area.child(
                    img(path)
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                );
            }
            let link = banner.link.clone();
            let view_click = view.clone();
            image_area = image_area.child(
                div()
                    .id("home-banner-click")
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .size_full()
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let link = link.clone();
                        view_click.update(cx, |this, cx| {
                            this.open_external_link(&link, cx);
                            cx.notify();
                        });
                    }),
            );
            if banners.len() > 1 {
                let count = banners.len();
                let current = self.home.banner_index.min(count - 1);
                let view_prev = view.clone();
                image_area = image_area.child(
                    h_flex()
                        .id("home-banner-prev")
                        .absolute()
                        .left(px(8.))
                        .top(px(47.))
                        .size(px(30.))
                        .occlude()
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .bg(rgba(0x000000A6))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgba(0x000000D9)))
                        .on_click(move |_, _, cx| {
                            view_prev.update(cx, |this, cx| {
                                let count = this.home.data.as_ref().map(|data| data.banners.len()).unwrap_or(0);
                                if count > 0 {
                                    this.home.banner_index =
                                        (this.home.banner_index + count - 1) % count;
                                }
                                cx.notify();
                            });
                        })
                        .child(icon(IconName::ChevronLeft, 16., rgb(0xFFFFFF))),
                );
                let view_next = view.clone();
                image_area = image_area.child(
                    h_flex()
                        .id("home-banner-next")
                        .absolute()
                        .right(px(8.))
                        .top(px(47.))
                        .size(px(30.))
                        .occlude()
                        .items_center()
                        .justify_center()
                        .rounded(px(999.))
                        .bg(rgba(0x000000A6))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgba(0x000000D9)))
                        .on_click(move |_, _, cx| {
                            view_next.update(cx, |this, cx| {
                                let count = this.home.data.as_ref().map(|data| data.banners.len()).unwrap_or(0);
                                if count > 0 {
                                    this.home.banner_index =
                                        (current + 1) % count;
                                }
                                cx.notify();
                            });
                        })
                        .child(icon(IconName::ChevronRight, 16., rgb(0xFFFFFF))),
                );
            }
        } else {
            image_area = image_area.child(
                h_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgba(0xFFFFFFB3))
                            .child(if self.home.loading {
                                "正在获取官方资讯…"
                            } else {
                                "暂无轮播图"
                            }),
                    ),
            );
        }

        let tab_button = |label: &'static str,
                          target: HomeNewsTab,
                          active: bool,
                          index: usize|
         -> AnyElement {
            let view = view.clone();
            v_flex()
                .id(("home-news-tab", index))
                .px(px(2.))
                .gap(px(4.))
                .cursor_pointer()
                .child(
                    div()
                        .text_size(px(13.))
                        .when(active, |el| {
                            el.font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                        })
                        .when(!active, |el| el.text_color(rgba(0xFFFFFF99)))
                        .child(label),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(2.))
                        .rounded(px(2.))
                        .bg(if active {
                            rgb(0x9BD4FF)
                        } else {
                            rgba(0xFFFFFF00)
                        }),
                )
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        this.home.news_tab = target;
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let tabs = h_flex()
            .w_full()
            .items_center()
            .gap(px(18.))
            .px(px(14.))
            .pt(px(10.))
            .pb(px(2.))
            .child(tab_button(
                "活动",
                HomeNewsTab::Activity,
                self.home.news_tab == HomeNewsTab::Activity,
                0,
            ))
            .child(tab_button(
                "公告",
                HomeNewsTab::Announce,
                self.home.news_tab == HomeNewsTab::Announce,
                1,
            ))
            .child(tab_button(
                "资讯",
                HomeNewsTab::Info,
                self.home.news_tab == HomeNewsTab::Info,
                2,
            ));

        let mut posts_el = v_flex().w_full().gap(px(1.)).px(px(8.)).pb(px(8.));
        let posts = data
            .map(|data| data.posts_by_kind(self.home.news_tab.kind()))
            .unwrap_or_default();
        if posts.is_empty() {
            posts_el = posts_el.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(22.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgba(0xFFFFFF80))
                            .child(if self.home.loading {
                                "正在加载…"
                            } else {
                                "( ˘•ω•˘ )"
                            }),
                    ),
            );
        } else {
            for (index, post) in posts.into_iter().take(2).enumerate() {
                let link = post.link.clone();
                let view_post = view.clone();
                posts_el = posts_el.child(
                    h_flex()
                        .id(("home-post", index))
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .px(px(6.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgba(0xFFFFFF14)))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(12.5))
                                .text_color(rgba(0xFFFFFFE6))
                                .truncate()
                                .child(post.title.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(11.))
                                .text_color(rgba(0xFFFFFF80))
                                .child(post.date.clone()),
                        )
                        .on_click(move |_, _, cx| {
                            let link = link.clone();
                            view_post.update(cx, |this, cx| {
                                this.open_external_link(&link, cx);
                                cx.notify();
                            });
                        }),
                );
            }
        }

        let posts_el = animate_enter(
            posts_el.relative(),
            ("home-news-posts", self.home.news_tab as usize),
            6.0,
            180,
        );
        let mut card_el = v_flex()
            .w_full()
            .rounded(px(10.))
            .bg(rgba(0x0B132299))
            .border_1()
            .border_color(rgba(0xFFFFFF1F))
            .overflow_hidden()
            .shadow(vec![
                BoxShadow::new(px(0.), px(12.), rgba(0x00000080).into()).blur_radius(px(28.))
            ])
            .child(image_area)
            .child(tabs)
            .child(posts_el);
        if !self.home.error.is_empty() && data.is_none() {
            card_el = card_el.child(
                div()
                    .px(px(14.))
                    .pb(px(10.))
                    .text_size(px(11.))
                    .text_color(rgba(0xFFB4B4))
                    .child(format!("资讯加载失败：{}", self.home.error)),
            );
        }
        card_el.into_any_element()
    }
}

fn home_update_pill(
    id: &'static str,
    label: String,
    icon_name: IconName,
    primary: bool,
    enabled: bool,
    view: &Entity<AppView>,
    action: impl Fn(&mut AppView, &mut Context<AppView>) + 'static,
) -> AnyElement {
    let view = view.clone();
    let el = h_flex()
        .id(id)
        .items_center()
        .gap(px(6.))
        .px(px(14.))
        .py(px(7.))
        .rounded(px(999.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if primary {
            rgb(0xFFFFFF)
        } else {
            rgba(0xFFFFFFE6)
        })
        .when(primary, |el| {
            el.bg(gradient(135., rgb(0x2D7FD4), rgb(0x45A4EF)))
                .border_1()
                .border_color(rgba(0xFFFFFF4D))
        })
        .when(!primary, |el| {
            el.bg(rgba(0xFFFFFF1A))
                .border_1()
                .border_color(rgba(0xFFFFFF33))
        })
        .child(icon(
            icon_name,
            13.,
            if primary {
                rgb(0xFFFFFF)
            } else {
                rgba(0xFFFFFFE6)
            },
        ))
        .child(div().child(label));
    if enabled {
        el.cursor_pointer()
            .hover(move |style| style.opacity(0.88))
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| {
                    action(this, cx);
                    cx.notify();
                });
            })
            .into_any_element()
    } else {
        el.opacity(0.45).into_any_element()
    }
}

fn home_slide_layer(source: ImageSource) -> AnyElement {
    div()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
        .child(
            img(source)
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .into_any_element()
}

fn home_rail_button(
    id: &'static str,
    icon_name: IconName,
    on_click: impl Fn(&mut App) + 'static,
) -> AnyElement {
    h_flex()
        .id(id)
        .size(px(36.))
        .items_center()
        .justify_center()
        .rounded(px(999.))
        .cursor_pointer()
        .hover(|style| style.bg(rgba(0xFFFFFF22)))
        .on_click(move |_, _, cx| on_click(cx))
        .child(icon(icon_name, 17., rgba(0xFFFFFFE0)))
        .into_any_element()
}
