//! GPUI 界面：启动游戏 / 祈愿记录 / 设置 三个页面。

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    h_flex, v_flex, Disableable as _, Icon, Sizable as _, Theme, ThemeMode, TitleBar,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config::{AppConfig, DelayedProgram, HostedUser, LaunchSettings};
use crate::gacha::api;
use crate::gacha::db::Database;
use crate::gacha::metadata::Metadata;
use crate::gacha::query;
use crate::gacha::stats::{self, CountItem, HistoryWish, Statistics, SummaryItem, WishSummary};
use crate::gacha::uigf;
use crate::hoyolab;
use crate::paths;
use crate::win::game::{self, GameInfo};
use crate::win::system;

#[derive(Clone, Copy, PartialEq, Eq)]
enum HotkeyTarget {
    Combine,
    ArtifactLock,
}

impl HotkeyTarget {
    fn label(self) -> &'static str {
        match self {
            Self::Combine => "合成台快捷键",
            Self::ArtifactLock => "圣遗物锁定快捷键",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Combine => "combine",
            Self::ArtifactLock => "artifact-lock",
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Rgba,
    bg2: Rgba,
    glow: Rgba,
    sidebar: Rgba,
    card: Rgba,
    card_alt: Rgba,
    card_hover: Rgba,
    border: Rgba,
    border_strong: Rgba,
    text: Rgba,
    muted: Rgba,
    faint: Rgba,
    accent: Rgba,
    accent_bright: Rgba,
    accent_soft: Rgba,
    accent2: Rgba,
    orange: Rgba,
    orange_soft: Rgba,
    purple: Rgba,
    blue: Rgba,
    green: Rgba,
    pink: Rgba,
    danger: Rgba,
    input_bg: Rgba,
    chip_bg: Rgba,
    on_accent: Rgba,
    shadow: Rgba,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: rgb(0x0E0B18),
            bg2: rgb(0x171226),
            glow: rgba(0x8B5CF626),
            sidebar: rgb(0x13101F),
            card: rgb(0x1A1629),
            card_alt: rgb(0x211B35),
            card_hover: rgb(0x282041),
            border: rgb(0x2C2444),
            border_strong: rgb(0x443663),
            text: rgb(0xF6F2FF),
            muted: rgb(0xA49BBE),
            faint: rgb(0x746A93),
            accent: rgb(0x8B5CF6),
            accent_bright: rgb(0xB79BFF),
            accent_soft: rgb(0x2C2350),
            accent2: rgb(0xFFD8A8),
            orange: rgb(0xFFB454),
            orange_soft: rgb(0x3D2A14),
            purple: rgb(0xC08CFF),
            blue: rgb(0x72B6FF),
            green: rgb(0x63E0AE),
            pink: rgb(0xF472B6),
            danger: rgb(0xFF7B7B),
            input_bg: rgb(0x120F1F),
            chip_bg: rgb(0x282044),
            on_accent: rgb(0xFFFFFF),
            shadow: rgba(0x00000066),
        }
    } else {
        Palette {
            bg: rgb(0xF4F1FA),
            bg2: rgb(0xEEF0FF),
            glow: rgba(0x8B5CF61A),
            sidebar: rgb(0xFAF8FF),
            card: rgb(0xFFFFFF),
            card_alt: rgb(0xF8F5FE),
            card_hover: rgb(0xEFE8FB),
            border: rgb(0xE6DFF2),
            border_strong: rgb(0xD3C6ED),
            text: rgb(0x20182F),
            muted: rgb(0x695F82),
            faint: rgb(0x968DAD),
            accent: rgb(0x7B4DDF),
            accent_bright: rgb(0x8E5FEA),
            accent_soft: rgb(0xEEE4FF),
            accent2: rgb(0xB26A0C),
            orange: rgb(0xE08A12),
            orange_soft: rgb(0xFFF1DC),
            purple: rgb(0x8B55E8),
            blue: rgb(0x2F7BD8),
            green: rgb(0x1F9A67),
            pink: rgb(0xDB4E97),
            danger: rgb(0xD94B4B),
            input_bg: rgb(0xFBF9FF),
            chip_bg: rgb(0xEFE9FC),
            on_accent: rgb(0xFFFFFF),
            shadow: rgba(0x2E1B5E1F),
        }
    }
}

fn gradient(angle: f32, from: Rgba, to: Rgba) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.0),
        linear_color_stop(to, 1.0),
    )
}

fn icon(name: IconName, size: f32, color: Rgba) -> Icon {
    Icon::new(name).with_size(px(size)).text_color(color)
}

fn icon_tile(name: IconName, bg: Rgba, fg: Rgba, size: f32) -> Div {
    h_flex()
        .size(px(size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.3))
        .bg(bg)
        .child(icon(name, size * 0.5, fg))
}

fn chip(text: impl Into<SharedString>, bg: Rgba, fg: Rgba) -> Div {
    div()
        .px(px(9.))
        .py(px(2.5))
        .rounded(px(999.))
        .bg(bg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(text.into())
}

fn soft_pill(text: impl Into<SharedString>, dot: Rgba, bg: Rgba, fg: Rgba) -> Div {
    h_flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(999.))
        .bg(bg)
        .child(div().size(px(6.)).rounded(px(999.)).bg(dot))
        .child(div().text_size(px(12.)).text_color(fg).child(text.into()))
}

fn ui_font() -> Font {
    Font {
        family: "Microsoft YaHei UI".into(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei".into(),
            "SimSun".into(),
            "Segoe UI".into(),
        ])),
        ..Default::default()
    }
}

fn card(p: Palette) -> Div {
    v_flex()
        .w_full()
        .p(px(18.))
        .gap(px(10.))
        .rounded(px(16.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(vec![
            BoxShadow::new(px(0.), px(8.), p.shadow.into()).blur_radius(px(24.))
        ])
}

fn title(text: impl Into<SharedString>, p: Palette) -> Div {
    h_flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(3.))
                .h(px(14.))
                .rounded(px(2.))
                .bg(gradient(180., p.accent_bright, p.accent)),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(text.into()),
        )
}

fn local_time(time: chrono::DateTime<chrono::Utc>, format: &str) -> String {
    time.with_timezone(&chrono::Local).format(format).to_string()
}

fn muted_text(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(12.))
        .text_color(p.muted)
        .child(text.into())
}

fn page_header(
    eyebrow: &str,
    heading: &str,
    subtitle: &str,
    p: Palette,
    actions: Option<AnyElement>,
) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            v_flex()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent2)
                        .child(eyebrow.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(heading.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(subtitle.to_owned()),
                ),
        )
        .when_some(actions, |el, actions| el.child(actions))
        .into_any_element()
}

fn section_gap() -> Div {
    div().h(px(1.)).w_full().bg(rgb(0x00000000))
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Launch,
    Gacha,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
enum LaunchTab {
    Options,
    Advanced,
    Island,
}

#[derive(Clone, Copy, PartialEq)]
enum GachaTab {
    Overview,
    History,
    Items,
}

#[derive(Clone)]
struct QrLoginUi {
    ticket: String,
    url: String,
    status: String,
    matrix: Vec<bool>,
    width: usize,
}

#[derive(Clone)]
struct SignInfoUi {
    key: String,
    is_sign: bool,
    total_sign_day: i32,
    today: String,
    missed: i32,
    reward: Option<String>,
}

fn server_day(region: &str) -> String {
    chrono::Utc::now()
        .with_timezone(&crate::gacha::metadata::region_fixed_offset(region))
        .format("%Y-%m-%d")
        .to_string()
}

fn sign_state_key(mid: &str, role: &crate::config::GameRole) -> String {
    format!("{}:{}:{}", mid, role.game_uid, role.region)
}

fn build_sign_info(
    key: String,
    info: &hoyolab::SignInfo,
    rewards: &[hoyolab::SignRewardItem],
) -> SignInfoUi {
    let day = info
        .today
        .rsplit('-')
        .next()
        .and_then(|part| part.parse::<usize>().ok())
        .unwrap_or(0);
    let reward = if day >= 1 {
        rewards.get(day - 1).map(|item| {
            if item.count > 1 {
                format!("{} ×{}", item.name, item.count)
            } else {
                item.name.clone()
            }
        })
    } else {
        None
    };
    SignInfoUi {
        key,
        is_sign: info.is_sign,
        total_sign_day: info.total_sign_day,
        today: info.today.clone(),
        missed: info.sign_cnt_missed,
        reward,
    }
}

fn qr_matrix(url: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let width = code.width();
    let matrix = code
        .into_colors()
        .into_iter()
        .map(|color| color == qrcode::types::Color::Dark)
        .collect();
    Some((width, matrix))
}

pub struct AppView {
    config: AppConfig,
    page: Page,
    launch_tab: LaunchTab,
    gacha_tab: GachaTab,
    game_info: Option<GameInfo>,
    game_error: Option<String>,
    game_status: game::GameStatus,
    launching: bool,
    metadata: Metadata,
    archives: Vec<crate::gacha::db::Archive>,
    selected_uid: Option<String>,
    statistics: Statistics,
    gacha_status: String,
    refreshing: bool,
    show_manual: bool,
    aggressive: bool,
    manual_input: Entity<InputState>,
    notice: String,
    elevated: bool,
    qr_login: Option<QrLoginUi>,
    login_status: String,
    login_busy: bool,
    login_epoch: u64,
    show_cookie_input: bool,
    cookie_input: Entity<InputState>,
    bgi_path_input: Entity<InputState>,
    bgi_path_sync: Option<String>,
    autopickup_input1: Entity<InputState>,
    autopickup_input2: Entity<InputState>,
    autopickup_input3: Entity<InputState>,
    hotkey_focus: FocusHandle,
    recording_hotkey: Option<HotkeyTarget>,
    sign_info: Option<SignInfoUi>,
    sign_info_key: String,
    sign_status: String,
    sign_busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(config: AppConfig, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dark = config.theme != "light";
        Theme::change(
            if dark { ThemeMode::Dark } else { ThemeMode::Light },
            None,
            cx,
        );

        let manual_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("粘贴游戏内「祈愿历史记录」页面的链接")
        });
        let cookie_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("粘贴米游社 Cookie（包含 stoken、stuid、mid）")
        });
        let bgi_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("BetterGI 程序路径（留空则通过 bettergi:// 启动）")
                .default_value(config.launch.bettergi_path.clone())
        });
        let autopickup_input1 = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("黑名单预设 1：要排除的物品名，用空格分隔")
                .default_value(config.launch.autopickup_blacklist1.clone())
        });
        let autopickup_input2 = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("黑名单预设 2：要排除的物品名，用空格分隔")
                .default_value(config.launch.autopickup_blacklist2.clone())
        });
        let autopickup_input3 = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("黑名单预设 3：要排除的物品名，用空格分隔")
                .default_value(config.launch.autopickup_blacklist3.clone())
        });
        let hotkey_focus = cx.focus_handle();

        let mut metadata_notice = String::new();
        let metadata = match Metadata::load_bundled() {
            Ok(metadata) => metadata,
            Err(error) => {
                metadata_notice = format!("加载内置元数据失败: {error}");
                Metadata::default()
            }
        };

        let mut this = Self {
            config,
            page: Page::Launch,
            launch_tab: LaunchTab::Options,
            gacha_tab: GachaTab::Overview,
            game_info: None,
            game_error: None,
            game_status: game::GameStatus::default(),
            launching: false,
            metadata,
            archives: Vec::new(),
            selected_uid: None,
            statistics: Statistics::default(),
            gacha_status: String::new(),
            refreshing: false,
            show_manual: false,
            aggressive: false,
            manual_input,
            notice: metadata_notice,
            elevated: system::is_elevated(),
            qr_login: None,
            login_status: String::new(),
            login_busy: false,
            login_epoch: 0,
            show_cookie_input: false,
            cookie_input,
            bgi_path_input,
            bgi_path_sync: None,
            autopickup_input1,
            autopickup_input2,
            autopickup_input3,
            hotkey_focus,
            recording_hotkey: None,
            sign_info: None,
            sign_info_key: String::new(),
            sign_status: String::new(),
            sign_busy: false,
            _subscriptions: Vec::new(),
        };

        let bgi_subscription = cx.subscribe_in(
            &this.bgi_path_input,
            window,
            |this: &mut Self, input, event: &InputEvent, _window, cx| match event {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    if this.config.launch.bettergi_path != text {
                        this.config.launch.bettergi_path = text;
                    }
                }
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    let text = input.read(cx).value().to_string();
                    this.config.launch.bettergi_path = text;
                    this.save_config();
                }
                _ => {}
            },
        );
        this._subscriptions.push(bgi_subscription);

        let autopickup_inputs = [
            (
                this.autopickup_input1.clone(),
                (|s: &mut LaunchSettings| &mut s.autopickup_blacklist1)
                    as fn(&mut LaunchSettings) -> &mut String,
            ),
            (
                this.autopickup_input2.clone(),
                (|s: &mut LaunchSettings| &mut s.autopickup_blacklist2)
                    as fn(&mut LaunchSettings) -> &mut String,
            ),
            (
                this.autopickup_input3.clone(),
                (|s: &mut LaunchSettings| &mut s.autopickup_blacklist3)
                    as fn(&mut LaunchSettings) -> &mut String,
            ),
        ];
        for (input, setter) in autopickup_inputs {
            let subscription = cx.subscribe_in(
                &input,
                window,
                move |this: &mut Self, input, event: &InputEvent, _window, cx| match event {
                    InputEvent::Change => {
                        let text = input.read(cx).value().to_string();
                        *setter(&mut this.config.launch) = text;
                    }
                    InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        let text = input.read(cx).value().to_string();
                        *setter(&mut this.config.launch) = text;
                        this.save_config();
                    }
                    _ => {}
                },
            );
            this._subscriptions.push(subscription);
        }

        let hotkey_blur = cx.on_blur(
            &this.hotkey_focus,
            window,
            |this: &mut Self, _window, cx| {
                if let Some(target) = this.recording_hotkey.take() {
                    this.notice = format!("已取消{}设置", target.label());
                    cx.notify();
                }
            },
        );
        this._subscriptions.push(hotkey_blur);

        if this.notice.is_empty() {
            if !this.elevated {
                this.notice = "尚未获得管理员权限，请前往「设置」以管理员权限重启".to_owned();
            } else if let Err(error) = paths::ensure_data_dir(&this.data_dir()) {
                this.notice = format!("准备数据目录失败: {error}");
            }
        }
        this.init_game_info();
        this.reload_gacha();
        this.game_status = game::status();
        this.auto_sign_in(cx);

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let current = game::status();
            let _ = this.update(cx, |this, cx| {
                if this.game_status.running != current.running
                    || this.game_status.pid != current.pid
                    || this.game_status.island_state != current.island_state
                    || this.game_status.message != current.message
                {
                    this.game_status = current;
                    cx.notify();
                }
            });
        })
        .detach();

        this
    }

    fn data_dir(&self) -> PathBuf {
        self.config.resolved_data_dir()
    }

    fn palette(&self) -> Palette {
        palette(self.config.theme != "light")
    }

    fn save_config(&mut self) {
        game::set_live_settings(&self.config.launch);
        if let Err(error) = self.config.save() {
            self.notice = format!("保存配置失败: {error}");
        }
    }

    fn init_game_info(&mut self) {
        if self.config.game_path.trim().is_empty() {
            if let Some(path) = game::auto_locate_game() {
                self.config.game_path = path.to_string_lossy().into_owned();
                let _ = self.config.save();
            }
        }
        self.refresh_game_info();
    }

    fn refresh_game_info(&mut self) {
        if self.config.game_path.trim().is_empty() {
            self.game_info = None;
            self.game_error = None;
            return;
        }
        match GameInfo::read(std::path::Path::new(self.config.game_path.trim())) {
            Ok(info) => {
                self.game_info = Some(info);
                self.game_error = None;
            }
            Err(error) => {
                self.game_info = None;
                self.game_error = Some(error.to_string());
            }
        }
    }

    fn reload_gacha(&mut self) {
        let result = (|| -> anyhow::Result<(Vec<crate::gacha::db::Archive>, Option<String>, Statistics)> {
            let db = Database::open(&paths::database_path(&self.data_dir()))?;
            let archives = db.archives()?;
            let mut selected = self.selected_uid.clone();
            if let Some(uid) = &selected {
                if !archives.iter().any(|archive| &archive.uid == uid) {
                    selected = None;
                }
            }
            if selected.is_none() {
                selected = archives
                    .iter()
                    .find(|archive| archive.is_selected)
                    .map(|archive| archive.uid.clone())
                    .or_else(|| archives.first().map(|archive| archive.uid.clone()));
            }
            let statistics = if let Some(uid) = &selected {
                if let Some(archive) = archives.iter().find(|archive| &archive.uid == uid) {
                    let items = db.items(&archive.inner_id)?;
                    stats::compute(&self.metadata, &items)
                } else {
                    Statistics::default()
                }
            } else {
                Statistics::default()
            };
            Ok((archives, selected, statistics))
        })();

        match result {
            Ok((archives, selected, statistics)) => {
                self.archives = archives;
                self.selected_uid = selected;
                self.statistics = statistics;
            }
            Err(error) => {
                self.notice = format!("读取祈愿数据库失败: {error}");
            }
        }
    }

    fn select_archive(&mut self, uid: &str) {
        self.selected_uid = Some(uid.to_owned());
        let data_dir = self.data_dir();
        if let Ok(db) = Database::open(&paths::database_path(&data_dir)) {
            if let Ok(Some(archive)) = db.archive_by_uid(uid) {
                let _ = db.set_selected(&archive.inner_id);
            }
        }
        self.reload_gacha();
    }

    fn pick_game_path(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .add_filter("游戏可执行文件", &["exe"])
                        .pick_file()
                })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |this, cx| {
                    this.config.game_path = path.to_string_lossy().into_owned();
                    this.save_config();
                    this.refresh_game_info();
                    this.notice = match &this.game_error {
                        Some(error) => format!("无效的游戏路径: {error}"),
                        None => format!("已设置游戏路径: {}", path.display()),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn auto_locate(&mut self) {
        match game::auto_locate_game() {
            Some(path) => {
                self.config.game_path = path.to_string_lossy().into_owned();
                self.save_config();
                self.refresh_game_info();
                self.notice = format!("已自动找到游戏: {}", path.display());
            }
            None => {
                self.notice = "未能从游戏日志自动定位游戏，请手动选择 YuanShen.exe 或 GenshinImpact.exe".to_owned();
            }
        }
    }

    fn apply_user_login(&mut self, user: HostedUser, cx: &mut Context<Self>) {
        let nickname = user.nickname.clone();
        let role_count = user.roles.len();
        self.config.upsert_user(user);
        self.qr_login = None;
        self.login_busy = false;
        self.show_cookie_input = false;
        self.login_status = if role_count == 0 {
            format!("已登录米游社账号：{nickname}（该账号下未找到原神角色）")
        } else {
            format!("已登录米游社账号：{nickname}")
        };
        self.notice = self.login_status.clone();
        self.save_config();
        self.load_sign_info(cx);
        self.auto_sign_in(cx);
    }

    fn start_qr_login(&mut self, cx: &mut Context<Self>) {
        self.login_epoch += 1;
        let epoch = self.login_epoch;
        self.login_busy = true;
        self.show_cookie_input = false;
        self.qr_login = None;
        self.login_status = "正在获取登录二维码…".to_owned();
        self.notice = self.login_status.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let created = cx
                .background_spawn(async { hoyolab::create_qr_login() })
                .await;
            let (ticket, url) = match created {
                Ok(login) => (login.ticket, login.url),
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.login_epoch == epoch {
                            this.login_busy = false;
                            this.login_status = format!("获取登录二维码失败: {error}");
                            this.notice = this.login_status.clone();
                            cx.notify();
                        }
                    });
                    return;
                }
            };
            let Some((width, matrix)) = qr_matrix(&url) else {
                let _ = this.update(cx, |this, cx| {
                    if this.login_epoch == epoch {
                        this.login_busy = false;
                        this.login_status = "生成登录二维码失败，请重试".to_owned();
                        this.notice = this.login_status.clone();
                        cx.notify();
                    }
                });
                return;
            };
            let shown = this
                .update(cx, |this, cx| {
                    if this.login_epoch != epoch {
                        return false;
                    }
                    let status = "请使用米游社 App 扫码登录".to_owned();
                    this.qr_login = Some(QrLoginUi {
                        ticket: ticket.clone(),
                        url: url.clone(),
                        status: status.clone(),
                        matrix,
                        width,
                    });
                    this.login_status = status;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !shown {
                return;
            }

            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(2))
                    .await;
                let active = this
                    .update(cx, |this, _cx| {
                        this.login_epoch == epoch && this.qr_login.is_some()
                    })
                    .unwrap_or(false);
                if !active {
                    break;
                }
                let poll_ticket = ticket.clone();
                let polled = cx
                    .background_spawn(async move { hoyolab::query_qr_login(&poll_ticket) })
                    .await;
                match polled {
                    Ok(hoyolab::QrQueryResult::Waiting) => {}
                    Ok(hoyolab::QrQueryResult::Scanned) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.login_epoch != epoch {
                                return;
                            }
                            let status = "已扫码，请在手机上确认登录".to_owned();
                            if let Some(qr) = &mut this.qr_login {
                                qr.status = status.clone();
                            }
                            this.login_status = status;
                            cx.notify();
                        });
                    }
                    Ok(hoyolab::QrQueryResult::Expired) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.login_epoch != epoch {
                                return;
                            }
                            this.login_busy = false;
                            this.qr_login = None;
                            this.login_status = "二维码已过期，请重新获取".to_owned();
                            this.notice = this.login_status.clone();
                            cx.notify();
                        });
                        break;
                    }
                    Ok(hoyolab::QrQueryResult::Confirmed {
                        mid,
                        aid,
                        stoken,
                        account_name,
                    }) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.login_epoch != epoch {
                                return;
                            }
                            let status = "已确认登录，正在获取账号信息…".to_owned();
                            if let Some(qr) = &mut this.qr_login {
                                qr.status = status.clone();
                            }
                            this.login_status = status;
                            cx.notify();
                        });
                        let completed = cx
                            .background_spawn(async move {
                                hoyolab::complete_login(mid, aid, stoken, account_name)
                            })
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            if this.login_epoch != epoch {
                                return;
                            }
                            match completed {
                                Ok(user) => this.apply_user_login(user, cx),
                                Err(error) => {
                                    this.login_busy = false;
                                    this.login_status = format!("登录失败: {error}");
                                    this.notice = this.login_status.clone();
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(error) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.login_epoch != epoch {
                                return;
                            }
                            this.login_busy = false;
                            this.qr_login = None;
                            this.login_status = format!("查询登录状态失败: {error}");
                            this.notice = this.login_status.clone();
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn cancel_qr_login(&mut self, cx: &mut Context<Self>) {
        self.login_epoch += 1;
        self.login_busy = false;
        self.qr_login = None;
        self.login_status = "已取消登录".to_owned();
        self.notice = self.login_status.clone();
        cx.notify();
    }

    fn submit_cookie_login(&mut self, cx: &mut Context<Self>) {
        let input = self.cookie_input.read(cx).value().to_string();
        if input.trim().is_empty() {
            self.notice = "请先粘贴米游社 Cookie".to_owned();
            cx.notify();
            return;
        }
        self.login_epoch += 1;
        let epoch = self.login_epoch;
        self.login_busy = true;
        self.qr_login = None;
        self.login_status = "正在校验账号信息…".to_owned();
        self.notice = self.login_status.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { hoyolab::login_from_cookie(&input) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.login_epoch != epoch {
                    return;
                }
                match result {
                    Ok(user) => this.apply_user_login(user, cx),
                    Err(error) => {
                        this.login_busy = false;
                        this.login_status = format!("登录失败: {error}");
                        this.notice = this.login_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn logout_selected_user(&mut self, cx: &mut Context<Self>) {
        let name = self
            .config
            .selected_user()
            .map(|user| user.nickname.clone())
            .unwrap_or_default();
        self.config.remove_selected_user();
        self.sign_info = None;
        self.sign_info_key.clear();
        self.sign_status.clear();
        self.login_status = if name.is_empty() {
            "已退出米游社账号".to_owned()
        } else {
            format!("已退出账号：{name}")
        };
        self.notice = self.login_status.clone();
        self.save_config();
        self.load_sign_info(cx);
    }

    fn select_account_user(&mut self, mid: &str, cx: &mut Context<Self>) {
        let role_uid = self
            .config
            .users
            .iter()
            .find(|user| user.mid == mid)
            .and_then(|user| {
                user.roles
                    .iter()
                    .find(|role| role.is_chosen)
                    .or_else(|| user.roles.first())
            })
            .map(|role| role.game_uid.clone())
            .unwrap_or_default();
        self.config.selected_mid = mid.to_owned();
        self.config.selected_game_uid = role_uid;
        self.sign_info = None;
        self.sign_info_key.clear();
        self.save_config();
        self.load_sign_info(cx);
    }

    fn select_account_role(&mut self, game_uid: &str, cx: &mut Context<Self>) {
        self.config.selected_game_uid = game_uid.to_owned();
        self.sign_info = None;
        self.sign_info_key.clear();
        self.save_config();
        self.load_sign_info(cx);
    }

    fn enter_gacha(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Gacha;
        self.load_sign_info(cx);
    }

    fn load_sign_info(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.config.selected_user().cloned() else {
            self.sign_info = None;
            self.sign_info_key.clear();
            self.sign_status.clear();
            return;
        };
        let Some(role) = self.config.selected_role().cloned() else {
            self.sign_info = None;
            self.sign_info_key.clear();
            self.sign_status = "所选账号下没有原神角色".to_owned();
            return;
        };
        let key = format!("{}:{}", user.mid, role.game_uid);
        self.sign_info_key = key.clone();
        self.sign_info = None;
        if role.is_oversea() {
            self.sign_status = "暂不支持国际服米游社签到".to_owned();
            return;
        }
        self.sign_busy = true;
        self.sign_status = "正在查询签到状态…".to_owned();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bg_user = user.clone();
            let bg_role = role.clone();
            let result = cx
                .background_spawn(async move {
                    let token = hoyolab::ensure_cookie_token(&bg_user)?;
                    let mut signed_user = bg_user.clone();
                    signed_user.cookie_token = token.clone();
                    let info = hoyolab::sign_in_info(&signed_user, &bg_role)?;
                    let rewards = hoyolab::sign_in_rewards(&signed_user).unwrap_or_default();
                    Ok::<(String, hoyolab::SignInfo, Vec<hoyolab::SignRewardItem>), anyhow::Error>(
                        (token, info, rewards),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.sign_info_key != key {
                    return;
                }
                this.sign_busy = false;
                match result {
                    Ok((token, info, rewards)) => {
                        if let Some(user) = this
                            .config
                            .users
                            .iter_mut()
                            .find(|item| item.mid == user.mid)
                        {
                            if !token.is_empty() && user.cookie_token != token {
                                user.cookie_token = token;
                                this.save_config();
                            }
                        }
                        let ui_info = build_sign_info(key.clone(), &info, &rewards);
                        this.sign_status = if info.is_sign {
                            format!("今日已签到 · 本月累计 {} 天", info.total_sign_day)
                        } else {
                            format!("今日未签到 · 本月累计 {} 天", info.total_sign_day)
                        };
                        this.sign_info = Some(ui_info);
                        if info.is_sign {
                            let state_key = sign_state_key(&user.mid, &role);
                            let value = format!("{}:{}", role.region, info.today);
                            this.config.sign_in_completed.insert(state_key.clone(), value);
                            this.config.sign_in_last_failure.remove(&state_key);
                            this.save_config();
                        }
                    }
                    Err(error) => {
                        this.sign_status = format!("查询签到状态失败: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn do_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.sign_busy {
            return;
        }
        let Some(user) = self.config.selected_user().cloned() else {
            self.notice = "请先登录米游社账号".to_owned();
            cx.notify();
            return;
        };
        let Some(role) = self.config.selected_role().cloned() else {
            self.notice = "所选米游社账号下没有可用的原神角色".to_owned();
            cx.notify();
            return;
        };
        if role.is_oversea() {
            self.notice = "暂不支持国际服米游社签到".to_owned();
            cx.notify();
            return;
        }
        let key = format!("{}:{}", user.mid, role.game_uid);
        self.sign_busy = true;
        self.sign_status = "正在签到…".to_owned();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bg_user = user.clone();
            let bg_role = role.clone();
            let result = cx
                .background_spawn(async move {
                    let token = hoyolab::ensure_cookie_token(&bg_user)?;
                    let mut signed_user = bg_user.clone();
                    signed_user.cookie_token = token.clone();
                    let outcome = hoyolab::sign_in(&signed_user, &bg_role)?;
                    let info = hoyolab::sign_in_info(&signed_user, &bg_role)?;
                    let rewards = hoyolab::sign_in_rewards(&signed_user).unwrap_or_default();
                    Ok::<
                        (
                            String,
                            hoyolab::SignInOutcome,
                            hoyolab::SignInfo,
                            Vec<hoyolab::SignRewardItem>,
                        ),
                        anyhow::Error,
                    >((token, outcome, info, rewards))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.sign_info_key != key {
                    return;
                }
                this.sign_busy = false;
                match result {
                    Ok((token, outcome, info, rewards)) => {
                        if let Some(user) = this
                            .config
                            .users
                            .iter_mut()
                            .find(|item| item.mid == user.mid)
                        {
                            if !token.is_empty() && user.cookie_token != token {
                                user.cookie_token = token;
                            }
                        }
                        let ui_info = build_sign_info(key.clone(), &info, &rewards);
                        let prefix = match outcome {
                            hoyolab::SignInOutcome::Signed => "签到成功",
                            hoyolab::SignInOutcome::AlreadySigned => "今日已签到",
                        };
                        this.sign_status =
                            format!("{prefix} · 本月累计 {} 天", info.total_sign_day);
                        this.notice = this.sign_status.clone();
                        this.sign_info = Some(ui_info);
                        let state_key = sign_state_key(&user.mid, &role);
                        let value = format!("{}:{}", role.region, info.today);
                        this.config.sign_in_completed.insert(state_key.clone(), value);
                        this.config.sign_in_last_failure.remove(&state_key);
                        this.save_config();
                    }
                    Err(error) => {
                        this.sign_status = format!("签到失败: {error}");
                        this.notice = this.sign_status.clone();
                        let state_key = sign_state_key(&user.mid, &role);
                        this.config
                            .sign_in_last_failure
                            .insert(state_key, chrono::Utc::now().timestamp());
                        this.save_config();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 打开程序或登录账号后，自动为所有已登录账号的国服角色签到。
    fn auto_sign_in(&mut self, cx: &mut Context<Self>) {
        if !self.config.auto_sign_in || self.config.users.is_empty() {
            return;
        }
        let mut jobs: Vec<(HostedUser, crate::config::GameRole)> = Vec::new();
        for user in &self.config.users {
            for role in &user.roles {
                if role.is_oversea() {
                    continue;
                }
                let state_key = sign_state_key(&user.mid, role);
                let today = server_day(&role.region);
                let completed = self
                    .config
                    .sign_in_completed
                    .get(&state_key)
                    .map(|value| value == &format!("{}:{}", role.region, today))
                    .unwrap_or(false);
                if completed {
                    continue;
                }
                if let Some(timestamp) = self.config.sign_in_last_failure.get(&state_key) {
                    if chrono::Utc::now().timestamp() - *timestamp < 600 {
                        continue;
                    }
                }
                jobs.push((user.clone(), role.clone()));
            }
        }
        if jobs.is_empty() {
            return;
        }

        self.sign_busy = true;
        self.sign_status = format!("正在自动签到（{} 个角色）…", jobs.len());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let results = cx
                .background_spawn(async move {
                    let mut results = Vec::new();
                    for (user, role) in jobs {
                        let outcome = (|| -> anyhow::Result<(String, hoyolab::SignInOutcome)> {
                            let token = hoyolab::ensure_cookie_token(&user)?;
                            let mut signed_user = user.clone();
                            signed_user.cookie_token = token.clone();
                            let outcome = hoyolab::sign_in(&signed_user, &role)?;
                            Ok((token, outcome))
                        })();
                        results.push((user.mid.clone(), role, outcome));
                    }
                    results
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let mut signed = 0usize;
                let mut already = 0usize;
                let mut failed = 0usize;
                let mut last_error = String::new();
                for (mid, role, result) in results {
                    let state_key = sign_state_key(&mid, &role);
                    match result {
                        Ok((token, outcome)) => {
                            if let Some(user) = this
                                .config
                                .users
                                .iter_mut()
                                .find(|item| item.mid == mid)
                            {
                                if !token.is_empty() {
                                    user.cookie_token = token;
                                }
                            }
                            let today = server_day(&role.region);
                            this.config.sign_in_completed.insert(
                                state_key.clone(),
                                format!("{}:{}", role.region, today),
                            );
                            this.config.sign_in_last_failure.remove(&state_key);
                            match outcome {
                                hoyolab::SignInOutcome::Signed => signed += 1,
                                hoyolab::SignInOutcome::AlreadySigned => already += 1,
                            }
                        }
                        Err(error) => {
                            failed += 1;
                            last_error = format!("{error}");
                            this.config.sign_in_last_failure.insert(
                                state_key,
                                chrono::Utc::now().timestamp(),
                            );
                        }
                    }
                }
                let mut parts = Vec::new();
                if signed > 0 {
                    parts.push(format!("成功 {signed}"));
                }
                if already > 0 {
                    parts.push(format!("已签到 {already}"));
                }
                if failed > 0 {
                    parts.push(format!("失败 {failed}"));
                }
                let summary = format!("自动签到完成：{}", parts.join(" · "));
                this.sign_status = if failed > 0 && !last_error.is_empty() {
                    format!("{summary}（{last_error}）")
                } else {
                    summary.clone()
                };
                this.notice = summary;
                this.sign_busy = false;
                this.save_config();
                if this.page == Page::Gacha {
                    this.load_sign_info(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_stoken(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        let Some(user) = self.config.selected_user().cloned() else {
            self.notice = "请先登录米游社账号".to_owned();
            cx.notify();
            return;
        };
        let Some(role) = self.config.selected_role().cloned() else {
            self.notice = "所选米游社账号下没有可用的原神角色".to_owned();
            cx.notify();
            return;
        };
        if role.is_oversea() {
            self.notice = "国际服账号暂不支持通过米游社账号刷新，请使用游戏内刷新或手动链接".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.aggressive;
        self.refreshing = true;
        self.gacha_status = "正在通过米游社账号刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = hoyolab::gacha_query_for_role(&user, &role)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha_status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha_status = format!("刷新失败: {error}");
                        this.notice = this.gacha_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_bgi_path(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .add_filter("BetterGI", &["exe"])
                        .pick_file()
                })
                .await;
            if let Some(path) = picked {
                let text = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |this, cx| {
                    this.config.launch.bettergi_path = text.clone();
                    this.bgi_path_sync = Some(text);
                    this.save_config();
                    this.notice = format!("已设置 BetterGI 路径: {}", path.display());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn clear_bgi_path(&mut self) {
        self.config.launch.bettergi_path.clear();
        self.bgi_path_sync = Some(String::new());
        self.save_config();
        self.notice = "已清除 BetterGI 路径（将通过 bettergi:// 启动）".to_owned();
    }

    fn do_launch(&mut self, cx: &mut Context<Self>) {
        if self.launching {
            return;
        }
        if !self.elevated {
            self.notice = "请先在「设置」中以管理员权限重启程序".to_owned();
            return;
        }
        if self.game_status.running {
            self.notice = "游戏已经在运行中".to_owned();
            return;
        }
        let Some(info) = self.game_info.clone() else {
            self.notice = match &self.game_error {
                Some(error) => format!("游戏路径无效: {error}"),
                None => "请先设置游戏路径".to_owned(),
            };
            return;
        };

        let settings = self.config.launch.clone();
        let scheme = game::scheme_by_id(settings.scheme.trim());
        let game_dir = info.game_dir.clone();

        let target_oversea = scheme.map(|s| s.is_oversea).unwrap_or(info.is_oversea);
        let target_bilibili = scheme.map(|s| s.channel == 14).unwrap_or(info.channel == 14);
        let account = if settings.use_hoyolab_account && !target_bilibili {
            let Some(user) = self.config.selected_user().cloned() else {
                self.notice = "请先登录米游社账号，或关闭「使用米游社账号登录游戏」".to_owned();
                return;
            };
            let Some(role) = self.config.selected_role().cloned() else {
                self.notice = "所选米游社账号下没有可用的原神角色".to_owned();
                return;
            };
            if role.is_oversea() != target_oversea {
                self.notice = "所选米游社角色与当前区服不匹配，请切换角色或区服".to_owned();
                return;
            }
            Some((user, role))
        } else {
            None
        };

        let data_dir = self.data_dir();
        let advanced_enabled = self.config.advanced_start_enabled;
        let advanced_program = self.config.advanced_start_program.clone();
        let delayed = if self.config.delayed_on_game_launch {
            self.config.delayed_programs.clone()
        } else {
            Vec::new()
        };
        self.save_config();

        let with_account = account.is_some();
        self.launching = true;
        self.notice = if with_account {
            "正在启动游戏并登录米游社账号…".to_owned()
        } else if settings.island_enabled
            && (settings.autopickup_enabled || settings.skill_cd_enabled)
        {
            "正在启动游戏并启用增强功能与插件…".to_owned()
        } else if settings.island_enabled {
            "正在启动游戏并启用增强功能…".to_owned()
        } else if settings.autopickup_enabled || settings.skill_cd_enabled {
            "正在启动游戏并启用插件…".to_owned()
        } else {
            "正在启动游戏…".to_owned()
        };

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let ticket = match account {
                        Some((user, role)) => {
                            Some(hoyolab::create_auth_ticket(&user, &role)?)
                        }
                        None => None,
                    };
                    game::launch_game(
                        &data_dir,
                        &settings,
                        &info.exe_path,
                        advanced_enabled,
                        &advanced_program,
                        &delayed,
                        ticket.as_deref(),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.launching = false;
                if let Some(scheme) = scheme {
                    let candidate = game::target_exe_path(&game_dir, scheme);
                    if candidate.is_file() {
                        let candidate = candidate.to_string_lossy().into_owned();
                        if this.config.game_path != candidate {
                            this.config.game_path = candidate;
                            this.save_config();
                        }
                    }
                }
                this.refresh_game_info();
                this.game_status = game::status();
                match result {
                    Ok(_pid) => {
                        this.notice = "游戏已启动".to_owned();
                    }
                    Err(error) => {
                        this.notice = format!("启动失败: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn kill_game(&mut self) {
        game::kill_game();
        self.game_status = game::status();
        self.notice = "已请求结束游戏进程".to_owned();
    }

    fn refresh_webcache(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        let Some(info) = self.game_info.clone() else {
            self.notice = "请先设置有效的游戏路径".to_owned();
            return;
        };
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.aggressive;
        self.refreshing = true;
        self.gacha_status = "正在读取游戏记录并刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = query::webcache_query(&info.exe_path)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha_status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha_status = format!("刷新失败: {error}");
                        this.notice = this.gacha_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_manual(&mut self, url: String, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        if url.trim().is_empty() {
            self.notice = "请先粘贴祈愿历史记录页面的链接".to_owned();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.aggressive;
        self.refreshing = true;
        self.gacha_status = "正在使用链接刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = query::manual_query(&url)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha_status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha_status = format!("刷新失败: {error}");
                        this.notice = this.gacha_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_uigf(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        let data_dir = self.data_dir();
        self.refreshing = true;
        self.gacha_status = "正在导入记录文件…".to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .add_filter("记录文件", &["json"])
                        .pick_file()
                    else {
                        return Ok(None);
                    };
                    let text = std::fs::read_to_string(&path)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let summary = uigf::import_uigf(&mut db, &text)?;
                    Ok::<Option<uigf::ImportSummary>, anyhow::Error>(Some(summary))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(Some(summary)) => {
                        this.gacha_status = summary.message.clone();
                        this.notice = summary.message;
                        this.reload_gacha();
                    }
                    Ok(None) => {
                        this.gacha_status.clear();
                    }
                    Err(error) => {
                        this.gacha_status = format!("导入失败: {error}");
                        this.notice = this.gacha_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn export_uigf(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        if self.archives.is_empty() {
            self.notice = "没有可导出的祈愿档案，请先刷新或导入记录".to_owned();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let uids: Vec<String> = self.archives.iter().map(|archive| archive.uid.clone()).collect();
        self.refreshing = true;
        self.gacha_status = "正在导出记录文件…".to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let default_name = format!(
                        "祈愿记录_{}.json",
                        chrono::Local::now().format("%Y%m%d_%H%M%S")
                    );
                    let Some(path) = rfd::FileDialog::new()
                        .set_file_name(default_name)
                        .add_filter("记录文件", &["json"])
                        .save_file()
                    else {
                        return Ok(None);
                    };
                    let db = Database::open(&paths::database_path(&data_dir))?;
                    let json = uigf::export_uigf_v4(&db, &metadata, &uids)?;
                    std::fs::write(&path, json)?;
                    Ok::<Option<PathBuf>, anyhow::Error>(Some(path))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(Some(path)) => {
                        this.gacha_status = format!("已导出到 {}", path.display());
                        this.notice = this.gacha_status.clone();
                    }
                    Ok(None) => {
                        this.gacha_status.clear();
                    }
                    Err(error) => {
                        this.gacha_status = format!("导出失败: {error}");
                        this.notice = this.gacha_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_data_dir(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async { rfd::FileDialog::new().pick_folder() })
                .await;
            if let Some(path) = picked {
                let _ = this.update(cx, |this, cx| {
                    this.config.data_dir = path.to_string_lossy().into_owned();
                    this.save_config();
                    if let Err(error) = paths::ensure_data_dir(&path) {
                        this.notice = format!("创建数据目录失败: {error}");
                    } else {
                        this.selected_uid = None;
                        this.reload_gacha();
                        this.notice = format!("数据目录已切换为: {}", path.display());
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn reset_data_dir(&mut self) {
        self.config.data_dir.clear();
        self.save_config();
        self.selected_uid = None;
        let data_dir = self.data_dir();
        let _ = paths::ensure_data_dir(&data_dir);
        self.reload_gacha();
        self.notice = format!("数据目录已恢复默认: {}", data_dir.display());
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.config.theme != "light";
        self.config.theme = if dark { "light".to_owned() } else { "dark".to_owned() };
        self.save_config();
        Theme::change(
            if dark { ThemeMode::Light } else { ThemeMode::Dark },
            Some(window),
            cx,
        );
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// 交互辅助
// ---------------------------------------------------------------------------

type LaunchBoolSetter = fn(&mut LaunchSettings) -> &mut bool;
type LaunchStep = fn(&mut LaunchSettings, i32);
type ConfigBoolSetter = fn(&mut AppConfig) -> &mut bool;

fn setting_row(p: Palette) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(12.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .hover(move |style| style.bg(p.card_hover).border_color(p.border_strong))
}

fn launch_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    checked: bool,
    view: &Entity<AppView>,
    setter: LaunchBoolSetter,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let desc = desc.into();
    let view = view.clone();
    setting_row(p)
        .child(
            v_flex()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(div().text_size(px(14.)).text_color(p.text).child(label))
                .when(!desc.is_empty(), |el| {
                    el.child(div().text_size(px(11.5)).text_color(p.muted).child(desc))
                }),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .on_click(move |value, _window, cx| {
                    let value = *value;
                    view.update(cx, |this, cx| {
                        *setter(&mut this.config.launch) = value;
                        this.save_config();
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

fn config_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    checked: bool,
    view: &Entity<AppView>,
    setter: ConfigBoolSetter,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let desc = desc.into();
    let view = view.clone();
    setting_row(p)
        .child(
            v_flex()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(div().text_size(px(14.)).text_color(p.text).child(label))
                .when(!desc.is_empty(), |el| {
                    el.child(div().text_size(px(11.5)).text_color(p.muted).child(desc))
                }),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .on_click(move |value, _window, cx| {
                    let value = *value;
                    view.update(cx, |this, cx| {
                        *setter(&mut this.config) = value;
                        this.save_config();
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

fn launch_stepper(
    id_prefix: &'static str,
    label: impl Into<SharedString>,
    value: String,
    view: &Entity<AppView>,
    step: LaunchStep,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let view_dec = view.clone();
    let view_inc = view.clone();
    let dec_id = format!("{id_prefix}-dec");
    let inc_id = format!("{id_prefix}-inc");
    setting_row(p)
        .child(
            div()
                .text_size(px(14.))
                .text_color(p.text)
                .child(label),
        )
        .child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(
                    Button::new(dec_id)
                        .label("−")
                        .compact()
                        .outline()
                        .on_click(move |_, _, cx| {
                            view_dec.update(cx, |this, cx| {
                                step(&mut this.config.launch, -1);
                                this.save_config();
                                cx.notify();
                            });
                        }),
                )
                .child(
                    div()
                        .w(px(84.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(p.chip_bg)
                        .text_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent2)
                        .child(value),
                )
                .child(
                    Button::new(inc_id)
                        .label("+")
                        .compact()
                        .outline()
                        .on_click(move |_, _, cx| {
                            view_inc.update(cx, |this, cx| {
                                step(&mut this.config.launch, 1);
                                this.save_config();
                                cx.notify();
                            });
                        }),
                ),
        )
        .into_any_element()
}

/// 紧凑开关行：仅保留标题与开关，用于一屏展示大量增强选项。
fn compact_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    checked: bool,
    view: &Entity<AppView>,
    setter: LaunchBoolSetter,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let view = view.clone();
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(4.))
        .px(px(6.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(p.card_alt)
        .hover(move |style| style.bg(p.card_hover))
        .child(div().text_size(px(11.5)).text_color(p.text).child(label))
        .child(
            Switch::new(id)
                .small()
                .checked(checked)
                .on_click(move |value, _window, cx| {
                    let value = *value;
                    view.update(cx, |this, cx| {
                        *setter(&mut this.config.launch) = value;
                        this.save_config();
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

fn compact_stepper(
    id_prefix: &'static str,
    label: impl Into<SharedString>,
    value: String,
    view: &Entity<AppView>,
    step: LaunchStep,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let view_dec = view.clone();
    let view_inc = view.clone();
    let dec_id = format!("{id_prefix}-dec");
    let inc_id = format!("{id_prefix}-inc");
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(4.))
        .px(px(6.))
        .py(px(1.))
        .rounded(px(6.))
        .bg(p.card_alt)
        .child(div().text_size(px(11.5)).text_color(p.text).child(label))
        .child(
            h_flex()
                .items_center()
                .gap(px(4.))
                .child(
                    Button::new(dec_id)
                        .label("−")
                        .compact()
                        .outline()
                        .on_click(move |_, _, cx| {
                            view_dec.update(cx, |this, cx| {
                                step(&mut this.config.launch, -1);
                                this.save_config();
                                cx.notify();
                            });
                        }),
                )
                .child(
                    div()
                        .w(px(62.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.chip_bg)
                        .text_center()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent2)
                        .child(value),
                )
                .child(
                    Button::new(inc_id)
                        .label("+")
                        .compact()
                        .outline()
                        .on_click(move |_, _, cx| {
                            view_inc.update(cx, |this, cx| {
                                step(&mut this.config.launch, 1);
                                this.save_config();
                                cx.notify();
                            });
                        }),
                ),
        )
        .into_any_element()
}

fn step_width(settings: &mut LaunchSettings, delta: i32) {
    settings.screen_width = (settings.screen_width + delta * 128).clamp(640, 7680);
}
fn step_height(settings: &mut LaunchSettings, delta: i32) {
    settings.screen_height = (settings.screen_height + delta * 72).clamp(360, 4320);
}
fn step_monitor(settings: &mut LaunchSettings, delta: i32) {
    settings.monitor = (settings.monitor + delta).clamp(1, 16);
}
fn step_fov(settings: &mut LaunchSettings, delta: i32) {
    settings.target_fov = (settings.target_fov + delta as f32 * 5.0).clamp(20.0, 120.0);
}
fn step_fps(settings: &mut LaunchSettings, delta: i32) {
    settings.target_fps = (settings.target_fps + delta * 5).clamp(1, 1000);
}
fn step_bg_fps(settings: &mut LaunchSettings, delta: i32) {
    settings.background_fps = (settings.background_fps + delta).clamp(1, 120);
}

fn is_modifier_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "control"
            | "ctrl"
            | "shift"
            | "alt"
            | "menu"
            | "super"
            | "win"
            | "logo"
            | "command"
            | "cmd"
            | "fn"
    )
}

/// 将 GPUI 的按键名转换为 Windows 虚拟键码（与 `VIRTUAL_KEY` 一致）。
fn vk_from_gpui_key(key: &str, key_char: Option<&str>) -> Option<u16> {
    let lower = key.to_ascii_lowercase();
    if lower.len() == 1 {
        let ch = lower.chars().next()?;
        if ch.is_ascii_alphabetic() {
            return Some(0x41 + (ch as u16 - b'a' as u16));
        }
        if ch.is_ascii_digit() {
            return Some(0x30 + (ch as u16 - b'0' as u16));
        }
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(number) = rest.parse::<u16>() {
            if (1..=24).contains(&number) {
                return Some(0x70 + number - 1);
            }
        }
    }
    let vk = match lower.as_str() {
        "space" => 0x20,
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" => 0x0D,
        "capslock" => 0x14,
        "escape" => 0x1B,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "printscreen" | "print" => 0x2C,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "pause" => 0x13,
        "scrolllock" => 0x91,
        "numlock" => 0x90,
        "numpadadd" | "add" => 0x6B,
        "numpadsubtract" | "subtract" => 0x6D,
        "numpadmultiply" | "multiply" => 0x6A,
        "numpaddivide" | "divide" => 0x6F,
        "numpaddecimal" | "decimal" => 0x6E,
        "numpadenter" => 0x0D,
        "`" | "~" => 0xC0,
        "-" | "_" => 0xBD,
        "=" | "+" => 0xBB,
        "[" | "{" => 0xDB,
        "]" | "}" => 0xDD,
        "\\" | "|" => 0xDC,
        ";" | ":" => 0xBA,
        "'" | "\"" => 0xDE,
        "," | "<" => 0xBC,
        "." | ">" => 0xBE,
        "/" | "?" => 0xBF,
        "!" => 0x31,
        "@" => 0x32,
        "#" => 0x33,
        "$" => 0x34,
        "%" => 0x35,
        "^" => 0x36,
        "&" => 0x37,
        "*" => 0x38,
        "(" => 0x39,
        ")" => 0x30,
        _ => {
            if let Some(rest) = lower.strip_prefix("numpad") {
                if let Ok(number) = rest.parse::<u16>() {
                    if number <= 9 {
                        return Some(0x60 + number);
                    }
                }
            }
            if let Some(ch) = key_char.and_then(|text| text.chars().next()) {
                if ch.is_ascii_alphabetic() || ch.is_ascii_digit() || ch.is_ascii_punctuation() {
                    let mapped = ch.to_ascii_lowercase().to_string();
                    if mapped != lower {
                        return vk_from_gpui_key(&mapped, None);
                    }
                }
            }
            return None;
        }
    };
    Some(vk)
}

fn vk_display_name(vk: i32) -> String {
    match vk {
        0 => "未设置".to_owned(),
        0x08 => "Backspace".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Enter".to_owned(),
        0x10 => "Shift".to_owned(),
        0x11 => "Ctrl".to_owned(),
        0x12 => "Alt".to_owned(),
        0x13 => "Pause".to_owned(),
        0x14 => "Caps Lock".to_owned(),
        0x1B => "Esc".to_owned(),
        0x20 => "Space".to_owned(),
        0x21 => "Page Up".to_owned(),
        0x22 => "Page Down".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        0x25 => "Left".to_owned(),
        0x26 => "Up".to_owned(),
        0x27 => "Right".to_owned(),
        0x28 => "Down".to_owned(),
        0x2C => "Print Screen".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x30..=0x39 => ((b'0' + (vk - 0x30) as u8) as char).to_string(),
        0x41..=0x5A => ((b'A' + (vk - 0x41) as u8) as char).to_string(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x6A => "Num *".to_owned(),
        0x6B => "Num +".to_owned(),
        0x6D => "Num -".to_owned(),
        0x6E => "Num .".to_owned(),
        0x6F => "Num /".to_owned(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x90 => "Num Lock".to_owned(),
        0x91 => "Scroll Lock".to_owned(),
        0xBA => ";".to_owned(),
        0xBB => "=".to_owned(),
        0xBC => ",".to_owned(),
        0xBD => "-".to_owned(),
        0xBE => ".".to_owned(),
        0xBF => "/".to_owned(),
        0xC0 => "`".to_owned(),
        0xDB => "[".to_owned(),
        0xDC => "\\".to_owned(),
        0xDD => "]".to_owned(),
        0xDE => "'".to_owned(),
        other => format!("VK 0x{other:02X}"),
    }
}

// ---------------------------------------------------------------------------
// Render
// ---------------------------------------------------------------------------

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(path) = self.bgi_path_sync.take() {
            self.bgi_path_input.update(cx, |input, cx| {
                input.set_value(path, _window, cx);
            });
        }
        let p = self.palette();
        let view = cx.entity();

        let content = match self.page {
            Page::Launch => self.render_launch(&view, p, cx),
            Page::Gacha => self.render_gacha(&view, p, cx),
            Page::Settings => self.render_settings(&view, p, cx),
        };

        v_flex()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(gradient(155., p.bg, p.bg2))
            .text_color(p.text)
            .font(ui_font())
            .child(
                div()
                    .absolute()
                    .top(px(-280.))
                    .right(px(-180.))
                    .size(px(640.))
                    .rounded(px(999.))
                    .bg(gradient(150., p.glow, rgba(0x8B5CF600)))
                    .child(div()),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(-320.))
                    .left(px(-220.))
                    .size(px(560.))
                    .rounded(px(999.))
                    .bg(gradient(30., rgba(0x8B5CF600), p.glow))
                    .child(div()),
            )
            .child(
                TitleBar::new().child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon_tile(IconName::Sparkles, p.accent_soft, p.accent_bright, 22.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("茜特拉莉工具箱"),
                        ),
                ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.render_sidebar(&view, p))
                    .child(
                        v_flex()
                            .flex_1()
                            .h_full()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .child(content)
                            .child(self.render_status_bar(p)),
                    ),
            )
            .into_any_element()
    }
}

impl AppView {
    fn render_sidebar(&self, view: &Entity<AppView>, p: Palette) -> Div {
        let nav = |label: &'static str,
                   target: Page,
                   active: bool,
                   id: &'static str,
                   icon_name: IconName|
         -> AnyElement {
            let view = view.clone();
            h_flex()
                .id(id)
                .relative()
                .w_full()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(12.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(p.accent_soft)
                        .border_1()
                        .border_color(p.border_strong)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active, |el| el.text_color(p.muted))
                .hover(move |style| {
                    if active {
                        style
                    } else {
                        style.bg(p.card_hover).text_color(p.text)
                    }
                })
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        if target == Page::Gacha {
                            this.enter_gacha(cx);
                        } else {
                            this.page = target;
                        }
                        cx.notify();
                    });
                })
                .child(icon(
                    icon_name,
                    17.,
                    if active { p.accent_bright } else { p.muted },
                ))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(if active { p.text } else { p.muted })
                        .child(label),
                )
                .when(active, |el| {
                    el.child(div().flex_1()).child(
                        div()
                            .size(px(6.))
                            .rounded(px(999.))
                            .bg(p.accent),
                    )
                })
                .into_any_element()
        };

        let view_theme = view.clone();
        let dark = self.config.theme != "light";
        let running = self.game_status.running;
        let status_text = if running {
            "游戏运行中".to_owned()
        } else {
            "游戏未运行".to_owned()
        };

        v_flex()
            .w(px(212.))
            .h_full()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .p(px(12.))
            .gap(px(4.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(6.))
                    .pt(px(8.))
                    .pb(px(14.))
                    .child(
                        h_flex()
                            .size(px(38.))
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .rounded(px(12.))
                            .bg(gradient(135., p.accent, p.pink))
                            .shadow(vec![BoxShadow::new(px(0.), px(6.), p.shadow.into())
                                .blur_radius(px(16.))])
                            .child(icon(IconName::Sparkles, 20., p.on_accent)),
                    )
                    .child(
                        v_flex()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("茜特拉莉"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(p.muted)
                                    .child("工具箱"),
                            ),
                    ),
            )
            .child(
                div()
                    .px(px(10.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.faint)
                    .child("导航"),
            )
            .child(nav("启动游戏", Page::Launch, self.page == Page::Launch, "nav-launch", IconName::Gamepad2))
            .child(nav("祈愿记录", Page::Gacha, self.page == Page::Gacha, "nav-gacha", IconName::ScrollText))
            .child(nav("设置", Page::Settings, self.page == Page::Settings, "nav-settings", IconName::Settings))
            .child(div().flex_1())
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .p(px(12.))
                    .mb(px(8.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded(px(999.))
                                    .bg(if running { p.green } else { p.faint }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(if running { p.text } else { p.muted })
                                    .child(status_text),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if self.elevated { p.faint } else { p.danger })
                            .child(if !self.elevated {
                                "需要管理员权限"
                            } else if self.config.launch.island_enabled {
                                "游戏增强已开启"
                            } else if self.config.launch.autopickup_enabled
                                || self.config.launch.skill_cd_enabled
                            {
                                "游戏插件已开启"
                            } else {
                                "游戏增强未开启"
                            }),
                    ),
            )
            .child(
                Button::new("theme-toggle")
                    .label(if dark { "切换到浅色" } else { "切换到深色" })
                    .icon(if dark { IconName::Sun } else { IconName::Moon })
                    .ghost()
                    .w_full()
                    .on_click(move |_, window, cx| {
                        view_theme.update(cx, |this, cx| this.toggle_theme(window, cx));
                    }),
            )
            .child(
                div()
                    .px(px(8.))
                    .pt(px(4.))
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            )
    }

    fn render_status_bar(&self, p: Palette) -> Div {
        let has_notice = !self.notice.is_empty();
        h_flex()
            .w_full()
            .px(px(22.))
            .py(px(9.))
            .gap(px(8.))
            .items_center()
            .bg(p.sidebar)
            .border_t_1()
            .border_color(p.border)
            .child(
                div()
                    .size(px(6.))
                    .rounded(px(999.))
                    .bg(if has_notice { p.accent2 } else { p.green }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(if has_notice { p.text } else { p.muted })
                    .child(if has_notice {
                        self.notice.clone()
                    } else {
                        "就绪".to_owned()
                    }),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child("设置更改会自动保存"),
            )
    }

    fn render_launch(&self, view: &Entity<AppView>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let tab = |label: &'static str,
                   target: LaunchTab,
                   active: bool,
                   id: &'static str,
                   icon_name: IconName|
         -> AnyElement {
            let view = view.clone();
            h_flex()
                .id(id)
                .flex_1()
                .justify_center()
                .items_center()
                .gap(px(8.))
                .px(px(14.))
                .py(px(9.))
                .rounded(px(11.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(gradient(135., p.accent, p.accent_bright))
                        .text_color(p.on_accent)
                        .shadow(vec![BoxShadow::new(px(0.), px(5.), p.shadow.into())
                            .blur_radius(px(14.))])
                })
                .when(!active, |el| el.text_color(p.muted))
                .hover(move |style| {
                    if active {
                        style
                    } else {
                        style.text_color(p.text).bg(p.card_hover)
                    }
                })
                .child(icon(
                    icon_name,
                    16.,
                    if active { p.on_accent } else { p.muted },
                ))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        this.launch_tab = target;
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let tab_bar = h_flex()
            .w_full()
            .gap(px(4.))
            .p(px(5.))
            .rounded(px(16.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(vec![BoxShadow::new(px(0.), px(4.), p.shadow.into())
                .blur_radius(px(14.))])
            .child(tab("启动选项", LaunchTab::Options, self.launch_tab == LaunchTab::Options, "launch-tab-options", IconName::SlidersHorizontal))
            .child(tab("高级启动", LaunchTab::Advanced, self.launch_tab == LaunchTab::Advanced, "launch-tab-advanced", IconName::Rocket))
            .child(tab("游戏增强", LaunchTab::Island, self.launch_tab == LaunchTab::Island, "launch-tab-island", IconName::Zap));

        let content = match self.launch_tab {
            LaunchTab::Options => self.render_launch_options(view, p),
            LaunchTab::Advanced => self.render_launch_advanced(view, p),
            LaunchTab::Island => self.render_launch_island(view, p),
        };

        v_flex()
            .id("launch-scroll")
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px(px(24.))
            .pt(px(16.))
            .pb(px(16.))
            .gap(px(12.))
            .child(page_header(
                "启动中心",
                "启动游戏",
                "配置启动参数、高级启动与游戏增强",
                p,
                Some(
                    h_flex()
                        .gap(px(8.))
                        .child(
                            Button::new("pick-game")
                                .label("选择游戏")
                                .icon(IconName::FolderOpen)
                                .outline()
                                .on_click({
                                    let view = view.clone();
                                    move |_, _, cx| {
                                        view.update(cx, |this, cx| this.pick_game_path(cx));
                                    }
                                }),
                        )
                        .child(
                            Button::new("auto-game")
                                .label("自动查找")
                                .icon(IconName::Search)
                                .on_click({
                                    let view = view.clone();
                                    move |_, _, cx| {
                                        view.update(cx, |this, cx| {
                                            this.auto_locate();
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .into_any_element(),
                ),
            ))
            .child(self.render_game_card(view, p))
            .child(tab_bar)
            .child(content)
            .into_any_element()
    }

    fn render_game_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let game_path_text = if self.config.game_path.trim().is_empty() {
            "尚未设置游戏路径".to_owned()
        } else {
            self.config.game_path.clone()
        };
        let (scheme, version) = match &self.game_info {
            Some(info) => (info.scheme_label(), info.version_label()),
            None => ("—".to_owned(), "—".to_owned()),
        };

        let status = &self.game_status;
        let running = status.running;
        let status_color = if running {
            p.green
        } else if self.launching {
            p.orange
        } else {
            p.faint
        };
        let auto_pickup = self.config.launch.autopickup_enabled;
        let skill_cd = self.config.launch.skill_cd_enabled;
        let plugin_enabled = auto_pickup || skill_cd;
        let island_text = if !self.config.launch.island_enabled {
            match (auto_pickup, skill_cd) {
                (true, true) => "自动拾取与技能CD已开启".to_owned(),
                (true, false) => "自动拾取已开启".to_owned(),
                (false, true) => "技能CD显示已开启".to_owned(),
                (false, false) => "游戏增强未启用".to_owned(),
            }
        } else if !status.running {
            "等待启动".to_owned()
        } else {
            match status.island_state {
                2 => {
                    if plugin_enabled {
                        "增强功能与插件已生效".to_owned()
                    } else {
                        "增强功能已生效".to_owned()
                    }
                }
                1 => "增强功能启动失败".to_owned(),
                3 => "增强功能已停止".to_owned(),
                _ => "增强功能正在初始化".to_owned(),
            }
        };
        let running_text = if status.running {
            "游戏运行中".to_owned()
        } else if self.launching {
            "正在启动…".to_owned()
        } else {
            "游戏未运行".to_owned()
        };
        let has_game = !self.config.game_path.trim().is_empty() && self.game_error.is_none();

        card(p)
            .p(px(16.))
            .gap(px(10.))
            .bg(gradient(135., p.card, p.card_alt))
            .border_color(p.border_strong)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(14.))
                            .min_w(px(0.))
                            .flex_1()
                            .child(
                                h_flex()
                                    .size(px(54.))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(16.))
                                    .bg(gradient(135., p.accent_soft, p.chip_bg))
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .child(icon(IconName::Gamepad2, 26., p.accent_bright)),
                            )
                            .child(
                                v_flex()
                                    .gap(px(5.))
                                    .min_w(px(0.))
                                    .flex_1()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_size(px(15.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.text)
                                                    .child("当前游戏"),
                                            )
                                            .when(has_game, |el| {
                                                el.child(chip(format!("渠道 {scheme}"), p.accent_soft, p.accent_bright))
                                                    .child(chip(format!("版本 {version}"), p.chip_bg, p.muted))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(if has_game { p.text } else { p.muted })
                                            .child(game_path_text),
                                    )
                                    .when_some(self.game_error.clone(), |el, error| {
                                        el.child(
                                            h_flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .child(icon(IconName::CircleAlert, 13., p.danger))
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .text_color(p.danger)
                                                        .child(format!("路径无效: {error}")),
                                                ),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .flex_shrink_0()
                            .gap(px(6.))
                            .child(soft_pill(
                                running_text,
                                status_color,
                                if running { p.card } else { p.card_alt },
                                if running {
                                    p.green
                                } else if self.launching {
                                    p.orange
                                } else {
                                    p.muted
                                },
                            ))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .size(px(5.))
                                            .rounded(px(999.))
                                            .bg(if self.config.launch.island_enabled
                                                || auto_pickup
                                                || skill_cd
                                            {
                                                p.accent_bright
                                            } else {
                                                p.faint
                                            }),
                                    )
                                    .child(div().text_size(px(12.)).text_color(p.muted).child(island_text)),
                            ),
                    ),
            )
            .when(!status.message.is_empty(), |el| {
                el.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(7.))
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(10.))
                        .bg(p.accent_soft)
                        .child(icon(IconName::Info, 13., p.accent_bright))
                        .child(div().text_size(px(12.)).text_color(p.accent_bright).child(status.message.clone())),
                )
            })
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .flex_wrap()
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .child(
                                Button::new("launch-game")
                                    .label(if self.config.launch.island_enabled && plugin_enabled
                                    {
                                        "启动游戏（增强 + 插件）"
                                    } else if self.config.launch.island_enabled {
                                        "启动游戏（开启增强）"
                                    } else if auto_pickup && skill_cd {
                                        "启动游戏（自动拾取 + 技能CD）"
                                    } else if auto_pickup {
                                        "启动游戏（自动拾取）"
                                    } else if skill_cd {
                                        "启动游戏（技能CD）"
                                    } else {
                                        "启动游戏"
                                    })
                                    .icon(IconName::Play)
                                    .primary()
                                    .large()
                                    .disabled(self.launching || status.running)
                                    .on_click({
                                        let view = view.clone();
                                        move |_, _, cx| {
                                            view.update(cx, |this, cx| this.do_launch(cx));
                                        }
                                    }),
                            )
                            .child(
                                Button::new("kill-game")
                                    .label("结束游戏")
                                    .icon(IconName::Square)
                                    .danger()
                                    .disabled(!status.running)
                                    .on_click({
                                        let view = view.clone();
                                        move |_, _, cx| {
                                            view.update(cx, |this, cx| {
                                                this.kill_game();
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(chip(
                                if self.config.launch.island_enabled && plugin_enabled {
                                    "增强 + 插件"
                                } else if self.config.launch.island_enabled {
                                    "增强模式"
                                } else if auto_pickup && skill_cd {
                                    "自动拾取 + 技能CD"
                                } else if auto_pickup {
                                    "自动拾取模式"
                                } else if skill_cd {
                                    "技能CD模式"
                                } else {
                                    "普通模式"
                                },
                                if self.config.launch.island_enabled || plugin_enabled {
                                    p.accent_soft
                                } else {
                                    p.chip_bg
                                },
                                if self.config.launch.island_enabled || plugin_enabled {
                                    p.accent_bright
                                } else {
                                    p.muted
                                },
                            )),
                    ),
            )
            .into_any_element()
    }

    fn render_scheme_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let current = self
            .game_info
            .as_ref()
            .map(|info| info.scheme_label())
            .unwrap_or_else(|| "未检测到游戏".to_owned());
        let selected = self.config.launch.scheme.clone();
        let target_label = game::scheme_by_id(selected.trim())
            .map(|scheme| scheme.label.to_owned())
            .unwrap_or_else(|| "跟随当前配置".to_owned());
        let mut options: Vec<(String, String)> =
            vec![(String::new(), "跟随当前配置".to_owned())];
        options.extend(
            game::SCHEMES
                .iter()
                .map(|scheme| (scheme.id.to_owned(), scheme.label.to_owned())),
        );
        let mut chips = h_flex().w_full().gap(px(8.)).flex_wrap().items_center();
        for (idx, (id, label)) in options.into_iter().enumerate() {
            let active = selected == id;
            let click_id = id.clone();
            let view_chip = view.clone();
            chips = chips.child(
                h_flex()
                    .id(("scheme-chip", idx))
                    .px(px(11.))
                    .py(px(6.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .when(active, |el| {
                        el.bg(p.accent_soft)
                            .border_1()
                            .border_color(p.accent)
                            .text_color(p.accent_bright)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |el| {
                        el.bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .text_color(p.muted)
                    })
                    .hover(move |style| style.border_color(p.border_strong).text_color(p.text))
                    .child(label)
                    .on_click(move |_, _, cx| {
                        view_chip.update(cx, |this, cx| {
                            this.config.launch.scheme = click_id.clone();
                            this.save_config();
                            this.notice = if click_id.is_empty() {
                                "启动时将使用游戏当前区服配置".to_owned()
                            } else {
                                "启动时将切换为目标区服（国服/国际服之间会自动转换游戏资源）".to_owned()
                            };
                            cx.notify();
                        });
                    }),
            );
        }

        card(p)
            .child(title("区服切换", p))
            .child(muted_text(
                "选择启动时使用的游戏区服，启动时会将对应区服写入游戏配置；国服与国际服之间切换时会自动转换游戏资源，请保持网络畅通并预留足够磁盘空间。",
                p,
            ))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(10.))
                    .items_center()
                    .flex_wrap()
                    .child(chip(format!("当前配置：{current}"), p.chip_bg, p.muted))
                    .child(chip(
                        format!("目标区服：{target_label}"),
                        p.accent_soft,
                        p.accent_bright,
                    )),
            )
            .child(chips)
            .into_any_element()
    }

    fn render_launch_account_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let s = &self.config.launch;
        let mut el = card(p)
            .child(title("米游社账号", p))
            .child(muted_text(
                "登录米游社账号后，启动游戏时可自动登录所选角色，也可用账号刷新祈愿记录。",
                p,
            ))
            .child(launch_switch(
                "opt-hoyolab-account",
                "使用米游社账号登录游戏",
                "启动时通过账号创建登录凭据并自动登录（B 站区服不生效）",
                s.use_hoyolab_account,
                view,
                |s| &mut s.use_hoyolab_account,
                p,
            ));

        if let (Some(user), Some(role)) =
            (self.config.selected_user(), self.config.selected_role())
        {
            let region = if role.region_name.is_empty() {
                role.region.clone()
            } else {
                role.region_name.clone()
            };
            el = el.child(
                setting_row(p)
                    .child(icon_tile(
                        IconName::UserRound,
                        p.accent_soft,
                        p.accent_bright,
                        32.,
                    ))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .text_color(p.text)
                                    .child(format!("{} · {}", user.nickname, role.nickname)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.muted)
                                    .child(format!(
                                        "UID {} · {} · Lv.{}",
                                        role.game_uid, region, role.level
                                    )),
                            ),
                    )
                    .child(chip(
                        if role.is_oversea() {
                            "国际服角色"
                        } else {
                            "国服角色"
                        },
                        p.chip_bg,
                        p.muted,
                    )),
            );
            if s.use_hoyolab_account {
                let target_oversea = game::scheme_by_id(s.scheme.trim())
                    .map(|scheme| scheme.is_oversea)
                    .or_else(|| self.game_info.as_ref().map(|info| info.is_oversea));
                if let Some(target_oversea) = target_oversea {
                    if target_oversea != role.is_oversea() {
                        el = el.child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap(px(7.))
                                .px(px(10.))
                                .py(px(8.))
                                .rounded(px(10.))
                                .bg(p.orange_soft)
                                .child(icon(IconName::TriangleAlert, 13., p.orange))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.orange)
                                        .child("所选米游社角色与当前目标区服不匹配，请切换角色或区服"),
                                ),
                        );
                    }
                }
            }
            el = el.child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .child(
                        Button::new("launch-manage-account")
                            .label("管理账号与角色")
                            .icon(IconName::UserCog)
                            .outline()
                            .compact()
                            .on_click({
                                let view = view.clone();
                                move |_, _, cx| {
                                    view.update(cx, |this, cx| {
                                        this.enter_gacha(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            );
        } else {
            el = el.child(
                setting_row(p)
                    .child(icon_tile(IconName::UserRound, p.card_hover, p.faint, 32.))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(p.text)
                                    .child("尚未登录米游社账号"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.muted)
                                    .child("前往「祈愿记录」页面扫码登录，或手动输入 Cookie"),
                            ),
                    )
                    .child(
                        Button::new("launch-go-login")
                            .label("前往登录")
                            .icon(IconName::LogIn)
                            .outline()
                            .compact()
                            .on_click({
                                let view = view.clone();
                                move |_, _, cx| {
                                    view.update(cx, |this, cx| {
                                        this.enter_gacha(cx);
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            );
        }
        el.into_any_element()
    }

    fn render_launch_linkage_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let s = &self.config.launch;
        let view_pick = view.clone();
        let view_clear = view.clone();
        card(p)
            .child(title("联动启动", p))
            .child(muted_text(
                "启动游戏后，可在游戏窗口出现时自动启动 BetterGI（自动任务工具）。",
                p,
            ))
            .child(launch_switch(
                "opt-bgi-enabled",
                "同时启动 BetterGI",
                "游戏窗口出现后自动启动 BetterGI",
                s.bettergi_enabled,
                view,
                |s| &mut s.bettergi_enabled,
                p,
            ))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(Input::new(&self.bgi_path_input).w_full()),
                    )
                    .child(
                        Button::new("bgi-pick")
                            .label("选择路径")
                            .icon(IconName::FolderOpen)
                            .outline()
                            .on_click(move |_, _, cx| {
                                view_pick.update(cx, |this, cx| this.pick_bgi_path(cx));
                            }),
                    )
                    .child(
                        Button::new("bgi-clear")
                            .label("清除")
                            .icon(IconName::Trash)
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_clear.update(cx, |this, cx| {
                                    this.clear_bgi_path();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(muted_text(
                "未选择路径时，将通过 bettergi:// 协议启动已安装的 BetterGI。",
                p,
            ))
            .into_any_element()
    }

    fn render_launch_options(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let s = &self.config.launch;
        let view_cycle = view.clone();
        let current = s.platform_type.clone();
        let platform_row = setting_row(p)
            .child(div().text_size(px(14.)).text_color(p.text).child("平台类型"))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(chip(current.clone(), p.chip_bg, p.accent2))
                    .child(
                        Button::new("opt-platform-cycle")
                            .label("切换")
                            .compact()
                            .outline()
                            .on_click(move |_, _, cx| {
                                let view_cycle = view_cycle.clone();
                                view_cycle.update(cx, |this, cx| {
                                    const PLATFORMS: [&str; 5] = ["PC", "ANDROID", "IOS", "PS4", "PS5"];
                                    let index = PLATFORMS
                                        .iter()
                                        .position(|item| *item == this.config.launch.platform_type)
                                        .unwrap_or(0);
                                    this.config.launch.platform_type =
                                        PLATFORMS[(index + 1) % PLATFORMS.len()].to_owned();
                                    this.save_config();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .into_any_element();

        v_flex()
            .w_full()
            .gap(px(16.))
            .child(self.render_scheme_card(view, p))
            .child(self.render_launch_account_card(view, p))
            .child(
                card(p)
                    .child(title("显示设置", p))
                    .child(muted_text("控制游戏启动时的窗口模式与分辨率。", p))
                    .child(launch_switch("opt-fullscreen", "全屏启动", "-screen-fullscreen 1", s.fullscreen, view, |s| &mut s.fullscreen, p))
                    .child(launch_switch("opt-borderless", "无边框窗口", "-popupwindow", s.borderless, view, |s| &mut s.borderless, p))
                    .child(launch_switch("opt-exclusive", "独占全屏", "-window-mode exclusive", s.exclusive, view, |s| &mut s.exclusive, p))
                    .child(div().h(px(1.)).w_full().bg(p.border))
                    .child(launch_switch("opt-width-enabled", "自定义分辨率宽度", "", s.width_enabled, view, |s| &mut s.width_enabled, p))
                    .child(launch_stepper("opt-width", "宽度", format!("{} px", s.screen_width), view, step_width, p))
                    .child(launch_switch("opt-height-enabled", "自定义分辨率高度", "", s.height_enabled, view, |s| &mut s.height_enabled, p))
                    .child(launch_stepper("opt-height", "高度", format!("{} px", s.screen_height), view, step_height, p))
                    .child(launch_switch("opt-monitor-enabled", "指定显示器", "-monitor", s.monitor_enabled, view, |s| &mut s.monitor_enabled, p))
                    .child(launch_stepper("opt-monitor", "显示器序号", format!("{}", s.monitor), view, step_monitor, p)),
            )
            .child(
                card(p)
                    .child(title("平台与输入", p))
                    .child(muted_text("指定平台类型或启用触摸屏相关标记。", p))
                    .child(launch_switch("opt-platform-enabled", "指定平台类型", "-platform_type", s.platform_enabled, view, |s| &mut s.platform_enabled, p))
                    .child(platform_row)
                    .child(launch_switch("opt-touch", "使用触摸输入", "适合平板或触屏设备使用", s.using_touch_screen, view, |s| &mut s.using_touch_screen, p)),
            )
            .child(self.render_launch_linkage_card(view, p))
            .into_any_element()
    }

    fn render_launch_advanced(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let program = self.config.advanced_start_program.clone();
        let program_display = if program.trim().is_empty() {
            "未设置高级启动程序".to_owned()
        } else {
            program.clone()
        };

        let mut root = v_flex().w_full().gap(px(16.)).child(
            card(p)
                .child(title("高级启动程序", p))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(12.))
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .child(icon_tile(IconName::Rocket, p.accent_soft, p.accent_bright, 36.))
                        .child(
                            v_flex()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .flex_1()
                                .child(div().text_size(px(11.)).text_color(p.faint).child("程序路径"))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(if program.trim().is_empty() { p.muted } else { p.text })
                                        .child(program_display),
                                ),
                        ),
                )
                .child(
                    h_flex().gap(px(8.)).flex_wrap().child(
                        Button::new("pick-advanced-program")
                            .label("选择程序")
                            .icon(IconName::FolderOpen)
                            .outline()
                            .on_click({
                                let view = view.clone();
                                move |_, _, cx| {
                                    view.update(cx, |_this, cx| {
                                        cx.spawn(async move |this, cx| {
                                            let picked = cx
                                                .background_spawn(async {
                                                    rfd::FileDialog::new()
                                                        .add_filter("可执行文件", &["exe"])
                                                        .pick_file()
                                                })
                                                .await;
                                            if let Some(path) = picked {
                                                let _ = this.update(cx, |this, cx| {
                                                    this.config.advanced_start_program =
                                                        path.to_string_lossy().into_owned();
                                                    this.save_config();
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .detach();
                                    });
                                }
                            }),
                    )
                    .child(
                        Button::new("run-advanced")
                            .label("立即启动")
                            .icon(IconName::Play)
                            .on_click({
                                let path = self.config.advanced_start_program.clone();
                                move |_, _, cx| {
                                    if path.trim().is_empty() {
                                        return;
                                    }
                                    let _ = system::shell_open(path.trim(), "", "");
                                    let _ = cx;
                                }
                            }),
                    ),
                )
                .child(div().h(px(1.)).w_full().bg(p.border))
                .child(config_switch(
                    "adv-enabled",
                    "启动游戏时同时启动高级启动程序",
                    "例如帧率解锁工具或第三方启动器",
                    self.config.advanced_start_enabled,
                    view,
                    |c| &mut c.advanced_start_enabled,
                    p,
                ))
                .child(config_switch(
                    "adv-delayed-on-game",
                    "启动游戏时运行延时启动列表",
                    "会在游戏启动后按各自延时启动列表中的程序",
                    self.config.delayed_on_game_launch,
                    view,
                    |c| &mut c.delayed_on_game_launch,
                    p,
                )),
        );

        let mut delayed_card = card(p)
            .child(title("延时启动列表", p))
            .child(muted_text("添加可执行文件并设置延时秒数；启动游戏或点击按钮后按延时运行。", p));

        if self.config.delayed_programs.is_empty() {
            delayed_card = delayed_card.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .py(px(22.))
                    .rounded(px(12.))
                    .border_1()
                    .border_dashed()
                    .border_color(p.border_strong)
                    .child(icon(IconName::ListClock, 16., p.faint))
                    .child(div().text_size(px(12.)).text_color(p.muted).child("尚未添加任何程序")),
            );
        }

        for (index, program) in self.config.delayed_programs.iter().enumerate() {
            let view_delay = view.clone();
            let view_remove = view.clone();
            let view_run = view.clone();
            delayed_card = delayed_card.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(10.))
                            .min_w(px(0.))
                            .flex_1()
                            .child(icon_tile(IconName::Clock, p.chip_bg, p.accent2, 30.))
                            .child(
                                v_flex()
                                    .gap(px(2.))
                                    .min_w(px(0.))
                                    .flex_1()
                                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(program.name.clone()))
                                    .child(div().text_size(px(11.)).text_color(p.muted).child(program.path.clone())),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                Button::new(format!("delay-dec-{index}"))
                                    .label("−5s")
                                    .compact()
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        view_delay.update(cx, |this, cx| {
                                            if let Some(entry) = this.config.delayed_programs.get_mut(index) {
                                                entry.delay_seconds = entry.delay_seconds.saturating_sub(5);
                                            }
                                            this.save_config();
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(chip(format!("{}s", program.delay_seconds), p.chip_bg, p.accent2))
                            .child(
                                Button::new(format!("delay-inc-{index}"))
                                    .label("+5s")
                                    .compact()
                                    .outline()
                                    .on_click({
                                        let view = view.clone();
                                        move |_, _, cx| {
                                            view.update(cx, |this, cx| {
                                                if let Some(entry) = this.config.delayed_programs.get_mut(index) {
                                                    entry.delay_seconds = entry.delay_seconds.saturating_add(5);
                                                }
                                                this.save_config();
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new(format!("delay-run-{index}"))
                                    .label("运行")
                                    .compact()
                                    .on_click(move |_, _, cx| {
                                        let path = view_run
                                            .read(cx)
                                            .config
                                            .delayed_programs
                                            .get(index)
                                            .map(|entry| entry.path.clone())
                                            .unwrap_or_default();
                                        let _ = system::shell_open(path.trim(), "", "");
                                    }),
                            )
                            .child(
                                Button::new(format!("delay-remove-{index}"))
                                    .label("移除")
                                    .compact()
                                    .danger()
                                    .on_click(move |_, _, cx| {
                                        view_remove.update(cx, |this, cx| {
                                            if index < this.config.delayed_programs.len() {
                                                this.config.delayed_programs.remove(index);
                                            }
                                            this.save_config();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            );
        }

        delayed_card = delayed_card.child(
            h_flex().gap(px(8.)).pt(px(4.)).child(
                Button::new("add-delayed")
                    .label("添加延时程序")
                    .icon(IconName::Plus)
                    .primary()
                    .on_click({
                        let view = view.clone();
                        move |_, _, cx| {
                            view.update(cx, |_this, cx| {
                                cx.spawn(async move |this, cx| {
                                    let picked = cx
                                        .background_spawn(async {
                                            rfd::FileDialog::new()
                                                .add_filter("可执行文件", &["exe"])
                                                .pick_file()
                                        })
                                        .await;
                                    if let Some(path) = picked {
                                        let name = path
                                            .file_stem()
                                            .map(|value| value.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| "程序".to_owned());
                                        let _ = this.update(cx, |this, cx| {
                                            this.config.delayed_programs.push(DelayedProgram {
                                                name,
                                                path: path.to_string_lossy().into_owned(),
                                                delay_seconds: 0,
                                            });
                                            this.save_config();
                                            cx.notify();
                                        });
                                    }
                                })
                                .detach();
                            });
                        }
                    }),
            ),
        );

        root = root.child(delayed_card);
        root.into_any_element()
    }

    fn render_hotkey_control(
        &self,
        view: &Entity<AppView>,
        target: HotkeyTarget,
        value: i32,
        p: Palette,
    ) -> AnyElement {
        let recording = self.recording_hotkey == Some(target);
        let label = vk_display_name(value);
        let view_start = view.clone();
        let view_clear = view.clone();
        let view_capture = view.clone();
        let capture_id = format!("island-{}-key-capture", target.id());
        let key_id = format!("island-{}-key", target.id());
        let clear_id = format!("island-{}-key-clear", target.id());

        let control = if recording {
            h_flex()
                .id(capture_id)
                .track_focus(&self.hotkey_focus)
                .items_center()
                .justify_center()
                .min_w(px(72.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(8.))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent_bright)
                .child("请按键…")
                .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                    let key = event.keystroke.key.clone();
                    let key_char = event.keystroke.key_char.clone();
                    view_capture.update(cx, |this, cx| {
                        if this.recording_hotkey != Some(target) {
                            return;
                        }
                        if key.eq_ignore_ascii_case("escape") {
                            this.recording_hotkey = None;
                            this.notice = format!("已取消{}设置", target.label());
                            cx.notify();
                            return;
                        }
                        if is_modifier_key(&key) {
                            return;
                        }
                        let Some(vk) = vk_from_gpui_key(&key, key_char.as_deref()) else {
                            this.notice = format!("无法识别该按键：{key}");
                            cx.notify();
                            return;
                        };
                        match target {
                            HotkeyTarget::Combine => {
                                this.config.launch.combine_menu_hotkey = vk as i32;
                            }
                            HotkeyTarget::ArtifactLock => {
                                this.config.launch.artifact_lock_hotkey = vk as i32;
                            }
                        }
                        this.recording_hotkey = None;
                        this.save_config();
                        this.notice = format!(
                            "{}已设置为 {}",
                            target.label(),
                            vk_display_name(vk as i32)
                        );
                        cx.notify();
                    });
                })
                .into_any_element()
        } else {
            h_flex()
                .id(key_id)
                .items_center()
                .justify_center()
                .min_w(px(72.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(8.))
                .bg(p.chip_bg)
                .border_1()
                .border_color(p.border)
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if value == 0 { p.faint } else { p.accent2 })
                .hover(move |style| style.bg(p.card_hover).border_color(p.border_strong))
                .child(label)
                .on_click(move |_, window, cx| {
                    view_start.update(cx, |this, cx| {
                        this.recording_hotkey = Some(target);
                        this.notice = "请按下要绑定的按键（Esc 取消）".to_owned();
                        let focus = this.hotkey_focus.clone();
                        window.focus(&focus, cx);
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .bg(p.card_alt)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(p.text)
                    .child(target.label()),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(4.))
                    .child(control)
                    .when(value != 0, |el| {
                        el.child(
                            Button::new(clear_id)
                                .label("×")
                                .outline()
                                .compact()
                                .disabled(recording)
                                .on_click(move |_, _, cx| {
                                    view_clear.update(cx, |this, cx| {
                                        match target {
                                            HotkeyTarget::Combine => {
                                                this.config.launch.combine_menu_hotkey = 0;
                                            }
                                            HotkeyTarget::ArtifactLock => {
                                                this.config.launch.artifact_lock_hotkey = 0;
                                            }
                                        }
                                        if this.recording_hotkey == Some(target) {
                                            this.recording_hotkey = None;
                                        }
                                        this.save_config();
                                        this.notice = format!("已清除{}", target.label());
                                        cx.notify();
                                    });
                                }),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_launch_island(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let s = &self.config.launch;
        let view_enable = view.clone();

        let enable_card = card(p)
            .p(px(12.))
            .gap(px(0.))
            .bg(gradient(135., p.card, p.card_alt))
            .border_color(p.border_strong)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(icon_tile(IconName::Zap, p.accent_soft, p.accent_bright, 32.))
                    .child(
                        v_flex()
                            .gap(px(1.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("游戏增强"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(p.muted)
                                    .child("启动时启用视野、帧率、界面等增强选项"),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_size(px(12.)).text_color(p.muted).child("启用"))
                            .child(
                                Switch::new("island-enabled")
                                    .small()
                                    .checked(s.island_enabled)
                                    .on_click(move |value, _window, cx| {
                                        let value = *value;
                                        view_enable.update(cx, |this, cx| {
                                            this.config.launch.island_enabled = value;
                                            this.save_config();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            );

        let col1 = v_flex()
            .flex_1()
            .min_w(px(0.))
            .gap(px(10.))
            .child(
                card(p)
                    .p(px(14.))
                    .gap(px(8.))
                    .child(title("渲染", p))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(3.))
                            .child(compact_switch("island-fov", "视野", s.fov_enabled, view, |s| &mut s.fov_enabled, p))
                            .child(compact_stepper("island-fov-value", "调整视野", format!("{:.0}°", s.target_fov), view, step_fov, p))
                            .child(compact_switch("island-perspective", "反角色虚化", s.disable_player_perspective, view, |s| &mut s.disable_player_perspective, p))
                            .child(compact_switch("island-dive", "移除水下马赛克", s.disable_player_dive_mosaic, view, |s| &mut s.disable_player_dive_mosaic, p))
                            .child(compact_switch("island-fog", "移除迷雾", s.disable_fog, view, |s| &mut s.disable_fog, p))
                            .child(compact_switch("island-grass", "隐藏草地", s.hide_grass, view, |s| &mut s.hide_grass, p))
                            .child(compact_switch("island-damage", "移除战斗伤害跳字", s.disable_show_damage_text, view, |s| &mut s.disable_show_damage_text, p))
                            .child(compact_switch("island-camera-move", "移除元素爆发镜头特写", s.disable_event_camera_move, view, |s| &mut s.disable_event_camera_move, p)),
                    ),
            )
            .child(
                card(p)
                    .p(px(14.))
                    .gap(px(8.))
                    .child(title("帧率", p))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(3.))
                            .child(compact_switch("island-fps", "帧率", s.fps_enabled, view, |s| &mut s.fps_enabled, p))
                            .child(compact_stepper("island-fps-value", "目标帧率", format!("{} FPS", s.target_fps), view, step_fps, p))
                            .child(compact_switch("island-bg-fps", "后台限帧", s.background_fps_enabled, view, |s| &mut s.background_fps_enabled, p))
                            .child(compact_stepper("island-bg-fps-value", "后台目标帧率", format!("{} FPS", s.background_fps), view, step_bg_fps, p)),
                    ),
            );

        let col2 = v_flex()
            .flex_1()
            .min_w(px(0.))
            .gap(px(10.))
            .child(
                card(p)
                    .p(px(14.))
                    .gap(px(8.))
                    .child(title("行为", p))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(3.))
                            .child(compact_switch("island-quest", "关闭地图横幅", s.hide_quest_banner, view, |s| &mut s.hide_quest_banner, p))
                            .child(compact_switch("island-paimon", "显示派蒙", s.display_paimon, view, |s| &mut s.display_paimon, p))
                            .child(compact_switch("island-player-info", "隐藏玩家信息", s.hide_player_info, view, |s| &mut s.hide_player_info, p))
                            .child(compact_switch("island-fast-skip", "移除对话跳过冷却", s.fast_skip_talk, view, |s| &mut s.fast_skip_talk, p))
                            .child(compact_switch("island-team-progress", "移除队伍配置进度条", s.remove_open_team_progress, view, |s| &mut s.remove_open_team_progress, p))
                            .child(compact_switch("island-clock-speed", "移除调整时间动画", s.enable_in_level_clock_page_speed_up, view, |s| &mut s.enable_in_level_clock_page_speed_up, p))
                            .child(compact_switch("island-gamepad", "手柄热切换", s.gamepad_hot_switch_enabled, view, |s| &mut s.gamepad_hot_switch_enabled, p))
                            .child(compact_switch("island-combine", "重定向合成", s.redirect_combine_entry, view, |s| &mut s.redirect_combine_entry, p))
                            .child(self.render_hotkey_control(view, HotkeyTarget::Combine, s.combine_menu_hotkey, p))
                            .child(self.render_hotkey_control(view, HotkeyTarget::ArtifactLock, s.artifact_lock_hotkey, p))
                            .child(compact_switch("island-catherine", "凯瑟琳重定向", s.redirect_catherine, view, |s| &mut s.redirect_catherine, p))
                            .child(compact_switch("island-weakmap", "允许在秘境中打开地图", s.weak_map_check, view, |s| &mut s.weak_map_check, p))
                            .child(compact_switch("island-legacy-paimon", "旧版派蒙菜单", s.legacy_paimon_menu, view, |s| &mut s.legacy_paimon_menu, p))
                            .child(compact_switch("island-debug", "调试模式", s.debug_mode, view, |s| &mut s.debug_mode, p)),
                    ),
            );

        let preset = s.autopickup_preset.clamp(1, 3);
        let preset_input = match preset {
            2 => &self.autopickup_input2,
            3 => &self.autopickup_input3,
            _ => &self.autopickup_input1,
        };
        let preset_tab = |target: i32| -> AnyElement {
            let active = preset == target;
            let view_btn = view.clone();
            h_flex()
                .id(("autopickup-preset", target as usize))
                .px(px(7.))
                .py(px(2.))
                .rounded(px(7.))
                .cursor_pointer()
                .text_size(px(11.))
                .when(active, |el| {
                    el.bg(p.accent_soft)
                        .border_1()
                        .border_color(p.accent)
                        .text_color(p.accent_bright)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active, |el| {
                    el.bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .text_color(p.muted)
                })
                .hover(move |style| style.border_color(p.border_strong).text_color(p.text))
                .child(format!("{target}"))
                .on_click(move |_, _, cx| {
                    view_btn.update(cx, |this, cx| {
                        this.config.launch.autopickup_preset = target;
                        this.save_config();
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let col3 = v_flex()
            .flex_1()
            .min_w(px(0.))
            .gap(px(10.))
            .child(
                card(p)
                    .p(px(14.))
                    .gap(px(8.))
                    .child(title("副本奖励", p))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(3.))
                            .child(compact_switch("island-resin-original", "使用原粹树脂领取奖励", s.resin_original, view, |s| &mut s.resin_original, p))
                            .child(compact_switch("island-resin-primogem", "使用原石领取奖励", s.resin_primogem, view, |s| &mut s.resin_primogem, p))
                            .child(compact_switch("island-resin-fragile", "使用脆弱树脂领取奖励", s.resin_fragile, view, |s| &mut s.resin_fragile, p))
                            .child(compact_switch("island-resin-transient", "使用须臾树脂领取奖励", s.resin_transient, view, |s| &mut s.resin_transient, p))
                            .child(compact_switch("island-resin-condensed", "使用浓缩树脂领取奖励", s.resin_condensed, view, |s| &mut s.resin_condensed, p)),
                    ),
            )
            .child(
                card(p)
                    .p(px(14.))
                    .gap(px(7.))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(px(6.))
                            .flex_wrap()
                            .child(title("自动拾取", p))
                            .child(chip("第三方 · 花生", p.chip_bg, p.muted)),
                    )
                    .child(compact_switch("autopickup-enabled", "启用自动拾取", s.autopickup_enabled, view, |s| &mut s.autopickup_enabled, p))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(4.))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-star1", "1星掉落物", s.autopickup_star1, view, |s| &mut s.autopickup_star1, p)))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-star2", "2星掉落物", s.autopickup_star2, view, |s| &mut s.autopickup_star2, p))),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(4.))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-star3", "3星掉落物", s.autopickup_star3, view, |s| &mut s.autopickup_star3, p)))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-star4", "4星掉落物", s.autopickup_star4, view, |s| &mut s.autopickup_star4, p))),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(4.))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-artifact", "圣遗物", s.autopickup_artifact, view, |s| &mut s.autopickup_artifact, p)))
                            .child(div().flex_1().min_w(px(0.)).child(compact_switch("autopickup-collectible", "采集物品", s.autopickup_collectible, view, |s| &mut s.autopickup_collectible, p))),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(div().text_size(px(11.)).text_color(p.muted).child("黑名单预设"))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(preset_tab(1))
                                    .child(preset_tab(2))
                                    .child(preset_tab(3)),
                            ),
                    )
                    .child(Input::new(preset_input).w_full())
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(p.faint)
                            .child("物品名用空格分隔，留空不拦截；第三方插件，风险自负"),
                    ),
            );

        v_flex()
            .w_full()
            .gap(px(12.))
            .child(enable_card)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(12.))
                    .child(col1)
                    .child(col2)
                    .child(col3),
            )
            .child({
                let view_cd = view.clone();
                card(p)
                    .p(px(12.))
                    .gap(px(7.))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(px(8.))
                            .flex_wrap()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(title("显示全队技能CD", p))
                                    .child(chip("第三方 · 风间千雪", p.chip_bg, p.muted)),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().text_size(px(11.)).text_color(p.muted).child("启用"))
                                    .child(
                                        Switch::new("skill-cd-enabled")
                                            .small()
                                            .checked(s.skill_cd_enabled)
                                            .on_click(move |value, _window, cx| {
                                                let value = *value;
                                                view_cd.update(cx, |this, cx| {
                                                    this.config.launch.skill_cd_enabled = value;
                                                    this.save_config();
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(6.))
                            .flex_wrap()
                            .child(
                                div()
                                    .min_w(px(150.))
                                    .flex_1()
                                    .child(compact_switch("skill-cd-skill", "显示元素战技CD", s.skill_cd_skill, view, |s| &mut s.skill_cd_skill, p)),
                            )
                            .child(
                                div()
                                    .min_w(px(150.))
                                    .flex_1()
                                    .child(compact_switch("skill-cd-burst", "显示元素爆发CD", s.skill_cd_burst, view, |s| &mut s.skill_cd_burst, p)),
                            )
                            .child(
                                div()
                                    .min_w(px(150.))
                                    .flex_1()
                                    .child(compact_switch("skill-cd-charge", "显示战技充能次数", s.skill_cd_charge, view, |s| &mut s.skill_cd_charge, p)),
                            )
                            .child(
                                div()
                                    .min_w(px(150.))
                                    .flex_1()
                                    .child(compact_switch("skill-cd-energy", "显示元素爆发充能", s.skill_cd_energy, view, |s| &mut s.skill_cd_energy, p)),
                            )
                            .child(
                                div()
                                    .min_w(px(150.))
                                    .flex_1()
                                    .child(compact_switch(
                                        "skill-cd-always-icon",
                                        "始终显示元素爆发图标",
                                        s.skill_cd_always_icon,
                                        view,
                                        |s| &mut s.skill_cd_always_icon,
                                        p,
                                    )),
                            ),
                    )
            })
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // 祈愿记录
    // -----------------------------------------------------------------------

    fn render_gacha_account_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let mut el = card(p).child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(12.))
                .child(icon_tile(
                    IconName::UserRound,
                    p.accent_soft,
                    p.accent_bright,
                    36.,
                ))
                .child(
                    v_flex()
                        .gap(px(2.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(title("米游社账号", p))
                        .child(muted_text(
                            "登录米游社账号后，可直接刷新国服祈愿记录，并在启动游戏时自动登录。",
                            p,
                        )),
                )
                .when(self.login_busy, |el| {
                    el.child(chip("处理中…", p.accent_soft, p.accent_bright))
                }),
        );

        if let Some(qr) = &self.qr_login {
            let mut grid = v_flex().gap(px(0.));
            for row in 0..qr.width {
                let mut row_el = h_flex().gap(px(0.));
                for col in 0..qr.width {
                    let dark = qr
                        .matrix
                        .get(row * qr.width + col)
                        .copied()
                        .unwrap_or(false);
                    row_el = row_el.child(div().size(px(5.)).bg(if dark {
                        rgb(0x111111)
                    } else {
                        rgb(0xFFFFFF)
                    }));
                }
                grid = grid.child(row_el);
            }
            let view_cancel = view.clone();
            let view_refresh = view.clone();
            el = el.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(18.))
                    .flex_wrap()
                    .child(
                        v_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .p(px(10.))
                                    .rounded(px(12.))
                                    .bg(rgb(0xFFFFFF))
                                    .border_1()
                                    .border_color(p.border)
                                    .child(grid),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(qr.status.clone()),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap(px(8.))
                            .child(
                                Button::new("qr-refresh")
                                    .label("刷新二维码")
                                    .icon(IconName::RefreshCw)
                                    .outline()
                                    .compact()
                                    .on_click(move |_, _, cx| {
                                        view_refresh
                                            .update(cx, |this, cx| this.start_qr_login(cx));
                                    }),
                            )
                            .child(
                                Button::new("qr-cancel")
                                    .label("取消登录")
                                    .icon(IconName::X)
                                    .outline()
                                    .compact()
                                    .on_click(move |_, _, cx| {
                                        view_cancel.update(cx, |this, cx| {
                                            this.cancel_qr_login(cx);
                                        });
                                    }),
                            ),
                    ),
            );
        }

        if !self.config.users.is_empty() {
            let mut user_chips = h_flex().w_full().gap(px(8.)).flex_wrap().items_center();
            for (idx, user) in self.config.users.iter().enumerate() {
                let active = self
                    .config
                    .selected_user()
                    .map(|selected| selected.mid == user.mid)
                    .unwrap_or(false);
                let mid = user.mid.clone();
                let nickname = user.nickname.clone();
                let view_user = view.clone();
                user_chips = user_chips.child(
                    h_flex()
                        .id(("account-user-chip", idx))
                        .px(px(11.))
                        .py(px(6.))
                        .rounded(px(10.))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .when(active, |el| {
                            el.bg(p.accent_soft)
                                .border_1()
                                .border_color(p.accent)
                                .text_color(p.accent_bright)
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |el| {
                            el.bg(p.card_alt)
                                .border_1()
                                .border_color(p.border)
                                .text_color(p.muted)
                        })
                        .hover(move |style| style.border_color(p.border_strong).text_color(p.text))
                        .child(user.nickname.clone())
                        .on_click(move |_, _, cx| {
                            view_user.update(cx, |this, cx| {
                                this.select_account_user(&mid, cx);
                                this.login_status = format!("已切换账号：{nickname}");
                                cx.notify();
                            });
                        }),
                );
            }
            el = el.child(user_chips);

            if let Some(user) = self.config.selected_user() {
                let nickname = user.nickname.clone();
                let mid = user.mid.clone();
                let view_add = view.clone();
                let view_logout = view.clone();
                el = el.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.))
                        .flex_wrap()
                        .child(
                            v_flex()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(nickname),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(p.faint)
                                        .child(format!("米游社 ID {mid}")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .child(
                                    Button::new("account-add")
                                        .label("添加账号")
                                        .icon(IconName::QrCode)
                                        .outline()
                                        .compact()
                                        .disabled(self.login_busy)
                                        .on_click(move |_, _, cx| {
                                            view_add.update(cx, |this, cx| {
                                                this.start_qr_login(cx);
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("account-logout")
                                        .label("退出账号")
                                        .icon(IconName::LogOut)
                                        .outline()
                                        .danger()
                                        .compact()
                                        .on_click(move |_, _, cx| {
                                            view_logout.update(cx, |this, cx| {
                                                this.logout_selected_user(cx);
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                );

                if user.roles.is_empty() {
                    el = el.child(muted_text("该账号下没有找到原神角色。", p));
                } else {
                    let current_uid = self
                        .config
                        .selected_role()
                        .map(|role| role.game_uid.clone())
                        .unwrap_or_default();
                    let mut role_chips = h_flex().w_full().gap(px(8.)).flex_wrap().items_center();
                    for (idx, role) in user.roles.iter().enumerate() {
                        let active = current_uid == role.game_uid;
                        let region = if role.region_name.is_empty() {
                            role.region.clone()
                        } else {
                            role.region_name.clone()
                        };
                        let label = format!(
                            "{} · {} · Lv.{}",
                            role.nickname, region, role.level
                        );
                        let game_uid = role.game_uid.clone();
                        let view_role = view.clone();
                        role_chips = role_chips.child(
                            h_flex()
                                .id(("account-role-chip", idx))
                                .px(px(11.))
                                .py(px(6.))
                                .rounded(px(10.))
                                .cursor_pointer()
                                .text_size(px(12.))
                                .when(active, |el| {
                                    el.bg(p.accent_soft)
                                        .border_1()
                                        .border_color(p.accent)
                                        .text_color(p.accent_bright)
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(!active, |el| {
                                    el.bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_color(p.muted)
                                })
                                .hover(move |style| {
                                    style.border_color(p.border_strong).text_color(p.text)
                                })
                                .child(label)
                                .on_click(move |_, _, cx| {
                                    view_role.update(cx, |this, cx| {
                                        this.select_account_role(&game_uid, cx);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    el = el
                        .child(muted_text("选择用于刷新祈愿记录与启动游戏的游戏角色。", p))
                        .child(role_chips);
                }
            }
        }

        if let (Some(user), Some(role)) =
            (self.config.selected_user(), self.config.selected_role())
        {
            let key = format!("{}:{}", user.mid, role.game_uid);
            let info = self
                .sign_info
                .as_ref()
                .filter(|info| info.key == key)
                .cloned();
            let signed = info.as_ref().map(|info| info.is_sign).unwrap_or(false);
            let detail = if role.is_oversea() {
                "暂不支持国际服米游社签到".to_owned()
            } else if let Some(info) = &info {
                format!(
                    "{} · 本月累计 {} 天{}",
                    if info.is_sign {
                        "今日已签到"
                    } else {
                        "今日未签到"
                    },
                    info.total_sign_day,
                    if info.missed > 0 {
                        format!(" · 漏签 {} 天", info.missed)
                    } else {
                        String::new()
                    }
                )
            } else {
                "登录后每天自动签到，也可手动立即签到。".to_owned()
            };
            let view_sign = view.clone();
            let mut sign_box = v_flex()
                .w_full()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.))
                        .flex_wrap()
                        .child(
                            v_flex()
                                .gap(px(2.))
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child("米游社签到"),
                                        )
                                        .child(chip(
                                            if signed { "已签到" } else { "未签到" },
                                            if signed { p.accent_soft } else { p.orange_soft },
                                            if signed { p.accent_bright } else { p.orange },
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(p.muted)
                                        .child(detail),
                                ),
                        )
                        .child(
                            Button::new("account-sign-in")
                                .label(if signed { "今日已签到" } else { "立即签到" })
                                .icon(IconName::CircleCheck)
                                .primary()
                                .compact()
                                .disabled(self.sign_busy || role.is_oversea() || signed)
                                .on_click(move |_, _, cx| {
                                    view_sign.update(cx, |this, cx| this.do_sign_in(cx));
                                }),
                        ),
                );
            if let Some(reward) = info.as_ref().and_then(|info| info.reward.clone()) {
                sign_box = sign_box.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.accent2)
                        .child(format!("今日奖励：{reward}")),
                );
            }
            if !self.sign_status.is_empty() {
                sign_box = sign_box.child(
                    div()
                        .text_size(px(11.))
                        .text_color(p.faint)
                        .child(self.sign_status.clone()),
                );
            }
            el = el.child(sign_box);
        }

        if self.show_cookie_input {
            let view_submit = view.clone();
            el = el.child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .p(px(8.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(Input::new(&self.cookie_input).w_full()),
                    )
                    .child(
                        Button::new("cookie-login")
                            .label("登录")
                            .primary()
                            .disabled(self.login_busy)
                            .on_click(move |_, _, cx| {
                                view_submit
                                    .update(cx, |this, cx| this.submit_cookie_login(cx));
                            }),
                    ),
            );
        }

        if self.qr_login.is_none() {
            let view_qr = view.clone();
            let view_toggle = view.clone();
            el = el.child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .flex_wrap()
                    .items_center()
                    .child(
                        Button::new("account-qr-login")
                            .label("米游社扫码登录")
                            .icon(IconName::QrCode)
                            .primary()
                            .disabled(self.login_busy)
                            .on_click(move |_, _, cx| {
                                view_qr.update(cx, |this, cx| this.start_qr_login(cx));
                            }),
                    )
                    .child(
                        Button::new("account-cookie-toggle")
                            .label(if self.show_cookie_input {
                                "收起手动输入"
                            } else {
                                "手动输入 Cookie"
                            })
                            .icon(IconName::LogIn)
                            .outline()
                            .on_click(move |_, _, cx| {
                                view_toggle.update(cx, |this, cx| {
                                    this.show_cookie_input = !this.show_cookie_input;
                                    cx.notify();
                                });
                            }),
                    ),
            );
        }

        if !self.login_status.is_empty() {
            el = el.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(7.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(p.accent_soft)
                    .child(icon(IconName::Info, 13., p.accent_bright))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.accent_bright)
                            .child(self.login_status.clone()),
                    ),
            );
        }

        el.into_any_element()
    }

    fn render_gacha(&self, view: &Entity<AppView>, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut root = v_flex()
            .id("gacha-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(24.))
            .gap(px(16.))
            .child(page_header(
                "祈愿分析",
                "祈愿记录",
                "本地存档 · 记录导入导出 · 自动或手动刷新",
                p,
                Some(
                    h_flex()
                        .gap(px(8.))
                        .child(
                            Button::new("gacha-import")
                                .label("导入记录")
                                .icon(IconName::Download)
                                .outline()
                                .disabled(self.refreshing)
                                .on_click({
                                    let view = view.clone();
                                    move |_, _, cx| {
                                        view.update(cx, |this, cx| this.import_uigf(cx));
                                    }
                                }),
                        )
                        .child(
                            Button::new("gacha-export")
                                .label("导出记录")
                                .icon(IconName::Upload)
                                .outline()
                                .disabled(self.refreshing || self.archives.is_empty())
                                .on_click({
                                    let view = view.clone();
                                    move |_, _, cx| {
                                        view.update(cx, |this, cx| this.export_uigf(cx));
                                    }
                                }),
                        )
                        .into_any_element(),
                ),
            ));

        root = root.child(self.render_gacha_account_card(view, p));
        root = root.child(self.render_gacha_controls(view, p));

        if self.archives.is_empty() {
            let step = |number: &'static str, text: &'static str, p: Palette| -> AnyElement {
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .size(px(22.))
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .rounded(px(999.))
                            .bg(p.accent_soft)
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent_bright)
                            .child(number),
                    )
                    .child(div().text_size(px(13.)).text_color(p.text).child(text))
                    .into_any_element()
            };
            root = root.child(
                card(p)
                    .p(px(24.))
                    .items_center()
                    .gap(px(12.))
                    .child(
                        h_flex()
                            .size(px(58.))
                            .items_center()
                            .justify_center()
                            .rounded(px(18.))
                            .bg(gradient(135., p.accent_soft, p.chip_bg))
                            .border_1()
                            .border_color(p.border_strong)
                            .child(icon(IconName::Sparkles, 28., p.accent_bright)),
                    )
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("还没有祈愿记录"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child("按以下任意一种方式获取数据后，这里会显示完整的祈愿统计。"),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(px(620.))
                            .gap(px(8.))
                            .pt(px(6.))
                            .child(step("1", "登录米游社账号并选择角色后，点击「使用米游社账号刷新」。", p))
                            .child(step("2", "在游戏内打开一次「祈愿历史记录」页面，然后点击「从游戏内刷新」。", p))
                            .child(step("3", "也可以复制祈愿历史记录页面的链接，使用「手动填写链接」。", p))
                            .child(step("4", "或者导入其他工具导出的祈愿记录文件。", p)),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(
                                Button::new("empty-import")
                                    .label("导入记录文件")
                                    .icon(IconName::Download)
                                    .primary()
                                    .disabled(self.refreshing)
                                    .on_click({
                                        let view = view.clone();
                                        move |_, _, cx| {
                                            view.update(cx, |this, cx| this.import_uigf(cx));
                                        }
                                    }),
                            ),
                    ),
            );
            return root.into_any_element();
        }

        // 档案选择栏
        let uid = self
            .selected_uid
            .clone()
            .unwrap_or_else(|| self.archives[0].uid.clone());

        root = root.child(
            card(p)
                .p(px(14.))
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(10.))
                        .items_center()
                        .child(icon_tile(IconName::UserRound, p.accent_soft, p.accent_bright, 34.))
                        .child(
                            v_flex()
                                .gap(px(1.))
                                .child(div().text_size(px(11.)).text_color(p.faint).child("当前 UID"))
                                .child(
                                    div()
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(uid.clone()),
                                ),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new("uid-prev")
                                .label("上一个")
                                .icon(IconName::ChevronLeft)
                                .compact()
                                .outline()
                                .disabled(self.archives.len() <= 1)
                                .on_click({
                                    let view = view.clone();
                                    let archives = self.archives.iter().map(|a| a.uid.clone()).collect::<Vec<_>>();
                                    move |_, _, cx| {
                                        let current = view.read(cx).selected_uid.clone().unwrap_or_default();
                                        let idx = archives.iter().position(|item| *item == current).unwrap_or(0);
                                        let next = &archives[(idx + archives.len() - 1) % archives.len()];
                                        view.update(cx, |this, cx| {
                                            this.select_archive(next);
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            Button::new("uid-next")
                                .label("下一个")
                                .icon(IconName::ChevronRight)
                                .compact()
                                .outline()
                                .disabled(self.archives.len() <= 1)
                                .on_click({
                                    let view = view.clone();
                                    let archives = self.archives.iter().map(|a| a.uid.clone()).collect::<Vec<_>>();
                                    move |_, _, cx| {
                                        let current = view.read(cx).selected_uid.clone().unwrap_or_default();
                                        let idx = archives.iter().position(|item| *item == current).unwrap_or(0);
                                        let next = &archives[(idx + 1) % archives.len()];
                                        view.update(cx, |this, cx| {
                                            this.select_archive(next);
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            Button::new("uid-delete")
                                .label("删除档案")
                                .icon(IconName::Trash)
                                .outline()
                                .danger()
                                .compact()
                                .on_click({
                                    let view = view.clone();
                                    let uid = uid.clone();
                                    move |_, _, cx| {
                                        let data_dir = view.read(cx).data_dir();
                                        if let Ok(db) = Database::open(&paths::database_path(&data_dir)) {
                                            if let Ok(Some(archive)) = db.archive_by_uid(&uid) {
                                                let _ = db.delete_archive(&archive.inner_id);
                                            }
                                        }
                                        view.update(cx, |this, cx| {
                                            this.selected_uid = None;
                                            this.reload_gacha();
                                            this.notice = format!("已删除 UID {uid} 的祈愿档案");
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(div().w(px(1.)).h(px(28.)).bg(p.border))
                        .child(
                            v_flex()
                                .items_end()
                                .gap(px(1.))
                                .child(div().text_size(px(11.)).text_color(p.faint).child("记录总数"))
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.accent2)
                                        .child(format!("{} 抽", self.statistics.total_pulls)),
                                ),
                        ),
                ),
        );

        let tab = |label: &'static str,
                   target: GachaTab,
                   active: bool,
                   id: &'static str,
                   icon_name: IconName|
         -> AnyElement {
            let view = view.clone();
            h_flex()
                .id(id)
                .items_center()
                .gap(px(7.))
                .px(px(13.))
                .py(px(7.))
                .rounded(px(10.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(p.card)
                        .border_1()
                        .border_color(p.border_strong)
                        .text_color(p.text)
                        .shadow(vec![BoxShadow::new(px(0.), px(2.), p.shadow.into())
                            .blur_radius(px(8.))])
                })
                .when(!active, |el| el.text_color(p.muted))
                .hover(move |style| {
                    if active {
                        style
                    } else {
                        style.text_color(p.text).bg(p.card_hover)
                    }
                })
                .child(icon(icon_name, 15., if active { p.accent_bright } else { p.muted }))
                .child(
                    div()
                        .text_size(px(13.))
                        .when(active, |el| el.font_weight(FontWeight::SEMIBOLD))
                        .child(label),
                )
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        this.gacha_tab = target;
                        cx.notify();
                    });
                })
                .into_any_element()
        };
        root = root.child(
            h_flex()
                .gap(px(4.))
                .p(px(4.))
                .rounded(px(14.))
                .bg(p.sidebar)
                .border_1()
                .border_color(p.border)
                .child(tab("总览", GachaTab::Overview, self.gacha_tab == GachaTab::Overview, "gacha-tab-overview", IconName::LayoutDashboard))
                .child(tab("历史卡池", GachaTab::History, self.gacha_tab == GachaTab::History, "gacha-tab-history", IconName::Trophy))
                .child(tab("物品统计", GachaTab::Items, self.gacha_tab == GachaTab::Items, "gacha-tab-items", IconName::Package)),
        );

        root = match self.gacha_tab {
            GachaTab::Overview => root.child(self.render_gacha_overview(p)),
            GachaTab::History => root.child(self.render_gacha_history(p)),
            GachaTab::Items => root.child(self.render_gacha_items(p)),
        };

        let _ = cx;
        root.into_any_element()
    }

    fn render_gacha_controls(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let view_manual_toggle = view.clone();
        let view_manual_refresh = view.clone();
        let view_webcache = view.clone();
        let view_stoken = view.clone();
        let view_import = view.clone();
        let view_export = view.clone();
        let view_agg = view.clone();
        let stoken_ready = self
            .config
            .selected_role()
            .map(|role| !role.is_oversea())
            .unwrap_or(false);

        card(p)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_tile(IconName::RefreshCw, p.accent_soft, p.accent_bright, 36.))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(title("刷新与数据来源", p))
                            .child(muted_text(
                                "请先在游戏内打开一次「祈愿历史记录」页面；链接失效后重新打开一次即可。",
                                p,
                            )),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .items_center()
                    .child(
                        Button::new("gacha-webcache")
                            .label("从游戏内刷新")
                            .icon(IconName::RefreshCw)
                            .primary()
                            .disabled(self.refreshing || self.game_info.is_none())
                            .on_click(move |_, _, cx| {
                                view_webcache.update(cx, |this, cx| this.refresh_webcache(cx));
                            }),
                    )
                    .child(
                        Button::new("gacha-stoken")
                            .label("使用米游社账号刷新")
                            .icon(IconName::UserRound)
                            .outline()
                            .disabled(self.refreshing || !stoken_ready)
                            .on_click(move |_, _, cx| {
                                view_stoken.update(cx, |this, cx| this.refresh_stoken(cx));
                            }),
                    )
                    .child(
                        Button::new("gacha-manual-toggle")
                            .label(if self.show_manual { "收起链接输入" } else { "手动填写链接" })
                            .icon(IconName::Link)
                            .outline()
                            .on_click(move |_, _, cx| {
                                view_manual_toggle.update(cx, |this, cx| {
                                    this.show_manual = !this.show_manual;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(div().w(px(1.)).h(px(22.)).bg(p.border))
                    .child(
                        Button::new("gacha-import-bottom")
                            .label("导入记录")
                            .icon(IconName::Download)
                            .outline()
                            .disabled(self.refreshing)
                            .on_click(move |_, _, cx| {
                                view_import.update(cx, |this, cx| this.import_uigf(cx));
                            }),
                    )
                    .child(
                        Button::new("gacha-export-bottom")
                            .label("导出记录")
                            .icon(IconName::Upload)
                            .outline()
                            .disabled(self.refreshing || self.archives.is_empty())
                            .on_click(move |_, _, cx| {
                                view_export.update(cx, |this, cx| this.export_uigf(cx));
                            }),
                    )
                    .child(div().w(px(1.)).h(px(22.)).bg(p.border))
                    .child(
                        Button::new("gacha-agg")
                            .label(if self.aggressive { "刷新方式：完整刷新（较慢）" } else { "刷新方式：仅新增记录" })
                            .icon(IconName::SlidersHorizontal)
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_agg.update(cx, |this, cx| {
                                    this.aggressive = !this.aggressive;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .when(self.show_manual, |el| {
                el.child(
                    h_flex()
                        .w_full()
                        .gap(px(8.))
                        .items_center()
                        .p(px(8.))
                        .rounded(px(12.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .child(div().flex_1().min_w(px(0.)).child(Input::new(&self.manual_input).w_full()))
                        .child(
                            Button::new("gacha-manual-refresh")
                                .label("开始刷新")
                                .primary()
                                .disabled(self.refreshing)
                                .on_click(move |_, _, cx| {
                                    let url = view_manual_refresh.read(cx).manual_input.read(cx).value().to_string();
                                    view_manual_refresh.update(cx, |this, cx| this.refresh_manual(url, cx));
                                }),
                        ),
                )
            })
            .when(!self.gacha_status.is_empty(), |el| {
                el.child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(p.accent_soft)
                        .child(icon(IconName::Info, 13., p.accent_bright))
                        .child(div().text_size(px(12.)).text_color(p.accent_bright).child(self.gacha_status.clone())),
                )
            })
            .into_any_element()
    }

    fn render_gacha_overview(&self, p: Palette) -> AnyElement {
        let stats = &self.statistics;
        let mut root = v_flex().w_full().gap(px(16.));

        // 汇总条
        root = root.child(
            h_flex()
                .w_full()
                .gap(px(12.))
                .flex_wrap()
                .child(stat_tile(IconName::Sparkles, "总抽数", format!("{}", stats.total_pulls), p.accent_bright, p))
                .child(stat_tile(IconName::Star, "五星", format!("{}", stats.total_orange), p.orange, p))
                .child(stat_tile(IconName::Star, "四星", format!("{}", stats.total_purple), p.purple, p))
                .child(stat_tile(IconName::Gem, "三星", format!("{}", stats.total_blue), p.blue, p)),
        );

        let cards = [
            &stats.avatar,
            &stats.weapon,
            &stats.standard,
            &stats.chronicled,
            &stats.novice,
        ];

        for summary in cards {
            if !summary.has_data() {
                continue;
            }
            root = root.child(self.render_wish_card(summary, p));
        }

        if !stats.avatar.has_data()
            && !stats.weapon.has_data()
            && !stats.standard.has_data()
            && !stats.chronicled.has_data()
            && !stats.novice.has_data()
        {
            root = root.child(card(p).child(muted_text("该 UID 还没有可统计的祈愿物品（元数据可能无法匹配）。", p)));
        }

        root.into_any_element()
    }

    fn render_wish_card(&self, summary: &WishSummary, p: Palette) -> AnyElement {
        let avg = if summary.avg_orange > 0.0 {
            format!("{:.1}", summary.avg_orange)
        } else {
            "—".to_owned()
        };
        let avg_up = if summary.avg_up_orange > 0.0 {
            format!("{:.1}", summary.avg_up_orange)
        } else {
            "—".to_owned()
        };

        let mut summaries = v_flex().w_full().gap(px(6.));
        for item in summary.summaries.iter().take(10) {
            summaries = summaries.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded(px(999.))
                                    .bg(if item.is_up { p.orange } else { p.faint }),
                            )
                            .child(div().text_size(px(13.)).text_color(p.text).child(item.name.clone()))
                            .when(item.is_up, |el| {
                                el.child(chip("UP", p.orange_soft, p.orange))
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                chip(
                                    format!("第 {} 抽", item.last_pull),
                                    if item.last_pull >= summary.guarantee_orange - 10 {
                                        p.orange_soft
                                    } else {
                                        p.chip_bg
                                    },
                                    if item.last_pull >= summary.guarantee_orange - 10 {
                                        p.orange
                                    } else {
                                        p.accent2
                                    },
                                ),
                            )
                            .when(item.is_up && item.total_cycle_pull > 0, |el| {
                                el.child(muted_text(format!("周期 {}", item.total_cycle_pull), p))
                            })
                            .child(muted_text(local_time(item.time, "%Y-%m-%d %H:%M"), p)),
                    ),
            );
        }

        card(p)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(title(summary.label.clone(), p))
                    .child(chip(summary.period(), p.card_alt, p.muted)),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(22.))
                    .flex_wrap()
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(stat_badge("总抽数", format!("{}", summary.total), p.text, p))
                    .child(stat_badge("五星", format!("{} ({:.1}%)", summary.orange, summary.orange_percent * 100.0), p.orange, p))
                    .child(stat_badge("四星", format!("{} ({:.1}%)", summary.purple, summary.purple_percent * 100.0), p.purple, p))
                    .child(stat_badge("平均五星", avg, p.accent2, p))
                    .child(stat_badge("平均 UP", avg_up, p.green, p))
                    .child(stat_badge("当前垫抽", format!("{} / {} 保底", summary.last_orange, summary.guarantee_orange), if summary.last_orange >= summary.guarantee_orange - 10 { p.orange } else { p.muted }, p))
                    .child(stat_badge("最小 / 最大五星", format!("{} / {}", summary.min_orange, summary.max_orange), p.muted, p)),
            )
            .when(!summary.summaries.is_empty(), |el| {
                el.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .pt(px(4.))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(7.))
                                .child(icon(IconName::Star, 14., p.orange))
                                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("五星记录")),
                        )
                        .child(chip(format!("共 {} 条 · 最新在前", summary.summaries.len()), p.chip_bg, p.muted)),
                )
                .child(summaries)
            })
            .into_any_element()
    }

    fn render_gacha_history(&self, p: Palette) -> AnyElement {
        let stats = &self.statistics;
        let mut root = v_flex().w_full().gap(px(14.));
        if stats.history.is_empty() {
            root = root.child(
                card(p)
                    .items_center()
                    .gap(px(10.))
                    .py(px(26.))
                    .child(icon_tile(IconName::Trophy, p.accent_soft, p.accent_bright, 44.))
                    .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("暂无历史卡池记录"))
                    .child(muted_text("需要该 UID 拥有对应版本的祈愿数据。", p)),
            );
            return root.into_any_element();
        }
        for history in stats.history.iter().take(60) {
            root = root.child(render_history_card(history, p));
        }
        root.into_any_element()
    }

    fn render_gacha_items(&self, p: Palette) -> AnyElement {
        let stats = &self.statistics;
        let mut root = v_flex().w_full().gap(px(14.));
        root = root
            .child(render_counts_card("五星角色", IconName::Star, &stats.orange_avatars, p, p.orange))
            .child(render_counts_card("四星角色", IconName::Star, &stats.purple_avatars, p, p.purple))
            .child(render_counts_card("五星武器", IconName::Swords, &stats.orange_weapons, p, p.orange))
            .child(render_counts_card("四星武器", IconName::Swords, &stats.purple_weapons, p, p.purple));
        root.into_any_element()
    }

    // -----------------------------------------------------------------------
    // 设置
    // -----------------------------------------------------------------------

    fn render_settings(&self, view: &Entity<AppView>, p: Palette, _cx: &mut Context<Self>) -> AnyElement {
        let data_dir = self.data_dir();
        let db_path = paths::database_path(&data_dir);
        let dark = self.config.theme != "light";
        let elevated = self.elevated;
        let view_theme = view.clone();
        let view_pick = view.clone();
        let view_reset = view.clone();
        let view_restart = view.clone();
        let dir_for_open = data_dir.clone();

        v_flex()
            .id("settings-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(24.))
            .gap(px(16.))
            .child(page_header(
                "偏好设置",
                "设置",
                "外观、权限、数据目录与应用信息",
                p,
                None,
            ))
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(860.))
                    .gap(px(16.))
                    .child(
                        card(p)
                            .child(title("外观", p))
                            .child(
                                setting_row(p)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .flex_1()
                                            .min_w(px(0.))
                                            .child(icon_tile(IconName::Palette, p.accent_soft, p.accent_bright, 32.))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.))
                                                    .child(div().text_size(px(14.)).text_color(p.text).child("主题"))
                                                    .child(muted_text("深色 / 浅色主题", p)),
                                            ),
                                    )
                                    .child(
                                        Button::new("settings-theme")
                                            .label(if dark { "切换到浅色" } else { "切换到深色" })
                                            .icon(if dark { IconName::Sun } else { IconName::Moon })
                                            .outline()
                                            .on_click(move |_, window, cx| {
                                                view_theme.update(cx, |this, cx| this.toggle_theme(window, cx));
                                            }),
                                    ),
                            )
                            .child(
                                setting_row(p)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .flex_1()
                                            .min_w(px(0.))
                                            .child(icon_tile(IconName::Languages, p.accent_soft, p.accent_bright, 32.))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.))
                                                    .child(div().text_size(px(14.)).text_color(p.text).child("语言"))
                                                    .child(muted_text("界面显示语言", p)),
                                            ),
                                    )
                                    .child(chip("简体中文", p.chip_bg, p.muted)),
                            ),
                    )
                    .child(
                        card(p)
                            .child(title("米游社签到", p))
                            .child(config_switch(
                                "settings-auto-sign-in",
                                "打开程序时自动签到",
                                "登录米游社账号后，打开程序会自动为所有已登录账号的国服角色签到",
                                self.config.auto_sign_in,
                                view,
                                |config| &mut config.auto_sign_in,
                                p,
                            )),
                    )
                    .child(
                        card(p)
                            .child(title("数据目录", p))
                            .child(
                                v_flex()
                                    .w_full()
                                    .gap(px(4.))
                                    .p(px(12.))
                                    .rounded(px(12.))
                                    .bg(p.input_bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .child(div().text_size(px(11.)).text_color(p.faint).child("当前数据目录"))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(p.text)
                                            .child(data_dir.to_string_lossy().into_owned()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(p.muted)
                                            .child(format!("数据库: {}", db_path.display())),
                                    ),
                            )
                            .child(muted_text(
                                "若「文档\\CitlaliToolbox」存在则优先使用，否则使用 %LOCALAPPDATA%\\CitlaliToolbox。",
                                p,
                            ))
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .flex_wrap()
                                    .child(
                                        Button::new("settings-pick-dir")
                                            .label("选择数据目录")
                                            .icon(IconName::FolderOpen)
                                            .outline()
                                            .on_click(move |_, _, cx| {
                                                view_pick.update(cx, |this, cx| this.select_data_dir(cx));
                                            }),
                                    )
                                    .child(
                                        Button::new("settings-open-dir")
                                            .label("打开数据目录")
                                            .icon(IconName::ExternalLink)
                                            .ghost()
                                            .on_click(move |_, _, _| {
                                                let dir = dir_for_open.to_string_lossy().into_owned();
                                                let _ = system::shell_open(&dir, "", "");
                                            }),
                                    )
                                    .child(
                                        Button::new("settings-reset-dir")
                                            .label("恢复默认目录")
                                            .icon(IconName::RotateCcw)
                                            .ghost()
                                            .on_click(move |_, _, cx| {
                                                view_reset.update(cx, |this, cx| {
                                                    this.reset_data_dir();
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        card(p)
                            .child(title("运行权限", p))
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(12.))
                                    .p(px(12.))
                                    .rounded(px(12.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .child(icon_tile(
                                        IconName::Shield,
                                        if elevated { p.accent_soft } else { p.orange_soft },
                                        if elevated { p.accent_bright } else { p.orange },
                                        34.,
                                    ))
                                    .child(
                                        v_flex()
                                            .gap(px(2.))
                                            .flex_1()
                                            .min_w(px(0.))
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(
                                                        div()
                                                            .text_size(px(14.))
                                                            .text_color(p.text)
                                                            .child("管理员权限"),
                                                    )
                                                    .child(chip(
                                                        if elevated { "已开启" } else { "未开启" },
                                                        if elevated { p.accent_soft } else { p.orange_soft },
                                                        if elevated { p.accent_bright } else { p.orange },
                                                    )),
                                            )
                                            .child(muted_text(
                                                if elevated {
                                                    "当前已以管理员身份运行，可直接启动游戏与使用增强功能。"
                                                } else {
                                                    "启动游戏和增强功能需要管理员权限。"
                                                },
                                                p,
                                            )),
                                    )
                                    .when(!elevated, |el| {
                                        el.child(
                                            Button::new("settings-restart-admin")
                                                .label("以管理员权限重启")
                                                .icon(IconName::RotateCcw)
                                                .primary()
                                                .on_click(move |_, _, cx| {
                                                    view_restart.update(cx, |this, cx| {
                                                        match system::restart_as_admin() {
                                                            Ok(()) => cx.quit(),
                                                            Err(error) => {
                                                                this.notice =
                                                                    format!("重启失败: {error}");
                                                                cx.notify();
                                                            }
                                                        }
                                                    });
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        card(p)
                            .child(title("关于", p))
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(12.))
                                    .p(px(12.))
                                    .rounded(px(12.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .child(
                                        h_flex()
                                            .size(px(46.))
                                            .flex_shrink_0()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(14.))
                                            .bg(gradient(135., p.accent, p.pink))
                                            .child(icon(IconName::Sparkles, 23., p.on_accent)),
                                    )
                                    .child(
                                        v_flex()
                                            .gap(px(3.))
                                            .flex_1()
                                            .child(
                                                div()
                                                    .text_size(px(15.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .child("茜特拉莉工具箱"),
                                            )
                                            .child(muted_text(
                                                "支持启动游戏、游戏增强与祈愿记录；数据保存在本地。",
                                                p,
                                            )),
                                    )
                                    .child(chip(
                                        format!("v{}", env!("CARGO_PKG_VERSION")),
                                        p.chip_bg,
                                        p.accent2,
                                    )),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn stat_badge(label: impl Into<SharedString>, value: String, color: Rgba, p: Palette) -> AnyElement {
    v_flex()
        .gap(px(2.))
        .child(div().text_size(px(11.)).text_color(p.faint).child(label.into()))
        .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).text_color(color).child(value))
        .into_any_element()
}

fn stat_tile(icon_name: IconName, label: &'static str, value: String, color: Rgba, p: Palette) -> AnyElement {
    h_flex()
        .flex_1()
        .min_w(px(170.))
        .items_center()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(16.))
        .bg(gradient(135., p.card, p.card_alt))
        .border_1()
        .border_color(p.border)
        .shadow(vec![BoxShadow::new(px(0.), px(6.), p.shadow.into())
            .blur_radius(px(18.))])
        .child(icon_tile(icon_name, p.chip_bg, color, 38.))
        .child(
            v_flex()
                .gap(px(1.))
                .child(div().text_size(px(11.)).text_color(p.muted).child(label))
                .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(color).child(value)),
        )
        .into_any_element()
}

fn render_history_card(history: &HistoryWish, p: Palette) -> AnyElement {
    let mut up_row = h_flex().gap(px(8.)).flex_wrap();
    for item in &history.orange_up {
        up_row = up_row.child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .px(px(9.))
                .py(px(4.))
                .rounded(px(999.))
                .bg(p.chip_bg)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .size(px(5.))
                        .rounded(px(999.))
                        .bg(if item.count > 0 { p.orange } else { p.faint }),
                )
                .child(div().text_size(px(12.)).text_color(p.text).child(item.name.clone()))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if item.count > 0 { p.orange } else { p.muted })
                        .child(format!("×{}", item.count)),
                ),
        );
    }

    card(p)
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap(px(10.))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w(px(0.))
                        .flex_1()
                        .child(chip(history.version.clone(), p.accent_soft, p.accent2))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(history.name.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            chip(
                                format!("{} ~ {}", local_time(history.from, "%Y-%m-%d"), local_time(history.to, "%Y-%m-%d")),
                                p.chip_bg,
                                p.muted,
                            ),
                        )
                        .child(chip(format!("共 {} 抽", history.total_count), p.chip_bg, p.accent2)),
                ),
        )
        .when(!history.orange_up.is_empty(), |el| el.child(up_row))
        .into_any_element()
}

fn render_counts_card(
    title_text: &str,
    icon_name: IconName,
    items: &[CountItem],
    p: Palette,
    color: Rgba,
) -> AnyElement {
    let mut row = h_flex().gap(px(8.)).flex_wrap();
    if items.is_empty() {
        row = row.child(muted_text("暂无记录", p));
    }
    for item in items {
        row = row.child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(999.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(div().size(px(5.)).rounded(px(999.)).bg(color))
                .child(div().text_size(px(12.)).text_color(p.text).child(item.name.clone()))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(format!("×{}", item.count)),
                ),
        );
    }
    card(p)
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(icon_tile(icon_name, p.chip_bg, color, 28.))
                .child(title(title_text, p))
                .child(div().flex_1())
                .child(chip(format!("{} 种", items.len()), p.chip_bg, p.muted)),
        )
        .child(row)
        .into_any_element()
}

#[allow(dead_code)]
fn _keep_imports(_: SummaryItem) {}
