use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config::LaunchSettings;
use crate::win::game;

use super::super::theme::Palette;
use super::super::widgets::*;
use super::super::AppView;

impl AppView {
    pub(super) fn pick_bgi_path(&mut self, cx: &mut Context<Self>) {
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
                    this.launch.bgi_path_sync = Some(text);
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
        self.launch.bgi_path_sync = Some(String::new());
        self.save_config();
        self.notice = "已清除 BetterGI 路径（将通过 bettergi:// 启动）".to_owned();
    }

    pub(super) fn render_scheme_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let current = self
            .launch
            .game_info
            .as_ref()
            .map(|info| info.scheme_label())
            .unwrap_or_else(|| "未检测到游戏".to_owned());
        let selected = self.config.launch.scheme.clone();
        let target_label = game::scheme_by_id(selected.trim())
            .map(|scheme| scheme.label.to_owned())
            .unwrap_or_else(|| "跟随当前配置".to_owned());
        let mut options: Vec<(String, String)> = vec![(String::new(), "跟随当前配置".to_owned())];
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
                                "启动时将切换为目标区服（国服/国际服之间会自动转换游戏资源）"
                                    .to_owned()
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

    pub(super) fn render_launch_account_card(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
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

        if let (Some(user), Some(role)) = (self.config.selected_user(), self.config.selected_role())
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
                            .child(div().text_size(px(11.5)).text_color(p.muted).child(format!(
                                "UID {} · {} · Lv.{}",
                                role.game_uid, region, role.level
                            ))),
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
                if !user.has_stoken() {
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
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(12.))
                                    .text_color(p.orange)
                                    .child("当前账号缺少 SToken（网页登录不会提供），无法自动登录游戏。请在「祈愿记录 → 米游社账号」中使用「米游社扫码登录」重新登录。"),
                            ),
                    );
                }
                let target_oversea = game::scheme_by_id(s.scheme.trim())
                    .map(|scheme| scheme.is_oversea)
                    .or_else(|| self.launch.game_info.as_ref().map(|info| info.is_oversea));
                if let Some(target_oversea) = target_oversea {
                    if target_oversea != role.is_oversea() {
                        el =
                            el.child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(7.))
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(10.))
                                    .bg(p.orange_soft)
                                    .child(icon(IconName::TriangleAlert, 13., p.orange))
                                    .child(div().text_size(px(12.)).text_color(p.orange).child(
                                        "所选米游社角色与当前目标区服不匹配，请切换角色或区服",
                                    )),
                            );
                    }
                }
            }
            el = el.child(
                h_flex().w_full().justify_end().child(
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

    pub(super) fn render_launch_linkage_card(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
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
                            .child(Input::new(&self.launch.bgi_path_input).w_full()),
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

    pub(super) fn render_launch_options(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let s = &self.config.launch;
        let view_cycle = view.clone();
        let current = s.platform_type.clone();
        let platform_row = setting_row(p)
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(p.text)
                    .child("平台类型"),
            )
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
                                    const PLATFORMS: [&str; 5] =
                                        ["PC", "ANDROID", "IOS", "PS4", "PS5"];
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
                    .child(launch_switch(
                        "opt-fullscreen",
                        "全屏启动",
                        "-screen-fullscreen 1",
                        s.fullscreen,
                        view,
                        |s| &mut s.fullscreen,
                        p,
                    ))
                    .child(launch_switch(
                        "opt-borderless",
                        "无边框窗口",
                        "-popupwindow",
                        s.borderless,
                        view,
                        |s| &mut s.borderless,
                        p,
                    ))
                    .child(launch_switch(
                        "opt-exclusive",
                        "独占全屏",
                        "-window-mode exclusive",
                        s.exclusive,
                        view,
                        |s| &mut s.exclusive,
                        p,
                    ))
                    .child(div().h(px(1.)).w_full().bg(p.border))
                    .child(launch_switch(
                        "opt-width-enabled",
                        "自定义分辨率宽度",
                        "",
                        s.width_enabled,
                        view,
                        |s| &mut s.width_enabled,
                        p,
                    ))
                    .child(render_dimension_row(
                        "opt-width",
                        "宽度",
                        &self.launch.width_input,
                        true,
                        view,
                        p,
                    ))
                    .child(launch_switch(
                        "opt-height-enabled",
                        "自定义分辨率高度",
                        "",
                        s.height_enabled,
                        view,
                        |s| &mut s.height_enabled,
                        p,
                    ))
                    .child(render_dimension_row(
                        "opt-height",
                        "高度",
                        &self.launch.height_input,
                        false,
                        view,
                        p,
                    ))
                    .child(self.render_resolution_history(view, p))
                    .child(launch_switch(
                        "opt-monitor-enabled",
                        "指定显示器",
                        "-monitor",
                        s.monitor_enabled,
                        view,
                        |s| &mut s.monitor_enabled,
                        p,
                    ))
                    .child(launch_stepper(
                        "opt-monitor",
                        "显示器序号",
                        format!("{}", s.monitor),
                        view,
                        step_monitor,
                        p,
                    )),
            )
            .child(
                card(p)
                    .child(title("平台与输入", p))
                    .child(muted_text("指定平台类型或启用触摸屏相关标记。", p))
                    .child(launch_switch(
                        "opt-platform-enabled",
                        "指定平台类型",
                        "-platform_type",
                        s.platform_enabled,
                        view,
                        |s| &mut s.platform_enabled,
                        p,
                    ))
                    .child(platform_row)
                    .child(launch_switch(
                        "opt-touch",
                        "使用触摸输入",
                        "适合平板或触屏设备使用",
                        s.using_touch_screen,
                        view,
                        |s| &mut s.using_touch_screen,
                        p,
                    )),
            )
            .child(self.render_launch_linkage_card(view, p))
            .child(self.render_install_game_card(view, p))
            .into_any_element()
    }

    pub(super) fn step_width(&mut self, delta: i32) {
        self.config.launch.screen_width =
            (self.config.launch.screen_width + delta * 128).clamp(640, 7680);
        self.launch.width_sync = Some(self.config.launch.screen_width.to_string());
        self.save_config();
    }

    pub(super) fn step_height(&mut self, delta: i32) {
        self.config.launch.screen_height =
            (self.config.launch.screen_height + delta * 72).clamp(360, 4320);
        self.launch.height_sync = Some(self.config.launch.screen_height.to_string());
        self.save_config();
    }

    pub(super) fn commit_width_input(&mut self, text: &str) {
        match text.trim().parse::<i32>() {
            Ok(value) => {
                let value = value.clamp(640, 7680);
                self.config.launch.screen_width = value;
                self.launch.width_sync = Some(value.to_string());
                if self.config.launch.width_enabled && self.config.launch.height_enabled {
                    self.config.launch.remember_resolution();
                }
                self.save_config();
            }
            Err(_) => {
                self.launch.width_sync = Some(self.config.launch.screen_width.to_string());
            }
        }
    }

    pub(super) fn commit_height_input(&mut self, text: &str) {
        match text.trim().parse::<i32>() {
            Ok(value) => {
                let value = value.clamp(360, 4320);
                self.config.launch.screen_height = value;
                self.launch.height_sync = Some(value.to_string());
                if self.config.launch.width_enabled && self.config.launch.height_enabled {
                    self.config.launch.remember_resolution();
                }
                self.save_config();
            }
            Err(_) => {
                self.launch.height_sync = Some(self.config.launch.screen_height.to_string());
            }
        }
    }

    pub(super) fn apply_resolution(&mut self, width: i32, height: i32) {
        self.config.launch.screen_width = width.clamp(640, 7680);
        self.config.launch.screen_height = height.clamp(360, 4320);
        self.config.launch.width_enabled = true;
        self.config.launch.height_enabled = true;
        self.config.launch.remember_resolution();
        self.launch.width_sync = Some(self.config.launch.screen_width.to_string());
        self.launch.height_sync = Some(self.config.launch.screen_height.to_string());
        self.save_config();
        self.notice = format!(
            "已切换到分辨率 {} × {}",
            self.config.launch.screen_width, self.config.launch.screen_height
        );
    }

    fn render_resolution_history(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let history = &self.config.launch.resolution_history;
        let mut labels = history.clone();
        let current_label = self.config.launch.current_resolution_label();
        if !labels.iter().any(|item| item == &current_label) {
            labels.insert(0, current_label);
        }

        let mut chips = h_flex().w_full().gap(px(8.)).flex_wrap().items_center();
        for (idx, label) in labels.into_iter().enumerate() {
            let Some((width, height)) = parse_resolution_label(&label) else {
                continue;
            };
            let active = width == self.config.launch.screen_width
                && height == self.config.launch.screen_height;
            let view_chip = view.clone();
            chips = chips.child(
                h_flex()
                    .id(("res-history-chip", idx))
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
                    .child(format!("{width} × {height}"))
                    .on_click(move |_, _, cx| {
                        view_chip.update(cx, |this, cx| {
                            this.apply_resolution(width, height);
                            cx.notify();
                        });
                    }),
            );
        }

        let has_history = !history.is_empty();
        let view_clear = view.clone();
        v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child("历史分辨率"),
                    )
                    .when(has_history, |el| {
                        el.child(
                            Button::new("res-history-clear")
                                .label("清空")
                                .compact()
                                .ghost()
                                .on_click(move |_, _, cx| {
                                    view_clear.update(cx, |this, cx| {
                                        this.config.launch.resolution_history.clear();
                                        this.save_config();
                                        this.notice = "已清空历史分辨率".to_owned();
                                        cx.notify();
                                    });
                                }),
                        )
                    }),
            )
            .child(chips)
            .when(!has_history, |el| {
                el.child(muted_text(
                    "修改分辨率或启动游戏后会自动记住，方便下次快速选择。",
                    p,
                ))
            })
            .into_any_element()
    }
}

fn render_dimension_row(
    id_prefix: &'static str,
    label: &'static str,
    input: &Entity<InputState>,
    is_width: bool,
    view: &Entity<AppView>,
    p: Palette,
) -> AnyElement {
    let view_dec = view.clone();
    let view_inc = view.clone();
    let dec_id = format!("{id_prefix}-dec");
    let inc_id = format!("{id_prefix}-inc");
    setting_row(p)
        .child(div().text_size(px(14.)).text_color(p.text).child(label))
        .child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(Button::new(dec_id).label("−").compact().outline().on_click(
                    move |_, _, cx| {
                        view_dec.update(cx, |this, cx| {
                            if is_width {
                                this.step_width(-1);
                            } else {
                                this.step_height(-1);
                            }
                            cx.notify();
                        });
                    },
                ))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(4.))
                        .child(Input::new(input).small().w(px(96.)))
                        .child(div().text_size(px(12.)).text_color(p.muted).child("px")),
                )
                .child(Button::new(inc_id).label("+").compact().outline().on_click(
                    move |_, _, cx| {
                        view_inc.update(cx, |this, cx| {
                            if is_width {
                                this.step_width(1);
                            } else {
                                this.step_height(1);
                            }
                            cx.notify();
                        });
                    },
                )),
        )
        .into_any_element()
}

fn parse_resolution_label(label: &str) -> Option<(i32, i32)> {
    let (width, height) = label
        .split_once('x')
        .or_else(|| label.split_once('X'))
        .or_else(|| label.split_once('×'))?;
    let width: i32 = width.trim().parse().ok()?;
    let height: i32 = height.trim().parse().ok()?;
    if (640..=7680).contains(&width) && (360..=4320).contains(&height) {
        Some((width, height))
    } else {
        None
    }
}

fn step_monitor(settings: &mut LaunchSettings, delta: i32) {
    settings.monitor = (settings.monitor + delta).clamp(1, 16);
}
