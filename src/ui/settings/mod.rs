use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex, Disableable as _, Theme, ThemeMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::paths;
use crate::win::system;

use super::theme::{
    gradient, resolve_theme_color, with_alpha, Palette, ThemeColor, THEME_COLOR_PRESETS,
};
use super::widgets::*;
use super::AppView;

pub(super) mod update;

/// 连续点击版本号开启调试模式所需的次数与相邻两次点击的最大间隔。
const DEBUG_MODE_CLICKS: u8 = 5;
const DEBUG_MODE_CLICK_INTERVAL: Duration = Duration::from_secs(2);

/// 推进版本号连击计数：返回 (新的计数, 是否触发一次切换)。
/// 相邻两次点击超过 `DEBUG_MODE_CLICK_INTERVAL` 时重新计数；达到 5 次后清零。
fn advance_version_clicks(count: u8, last: Option<Instant>, now: Instant) -> (u8, bool) {
    let consecutive = last
        .map(|at| now.saturating_duration_since(at) <= DEBUG_MODE_CLICK_INTERVAL)
        .unwrap_or(false);
    let next = if consecutive {
        count.saturating_add(1)
    } else {
        1
    };
    if next >= DEBUG_MODE_CLICKS {
        (0, true)
    } else {
        (next, false)
    }
}

impl AppView {
    /// 记录一次版本号点击；连续点击 5 次后切换隐藏的调试模式。
    pub(super) fn register_version_click(&mut self) {
        let now = Instant::now();
        let (next, triggered) = advance_version_clicks(self.version_clicks, self.version_last_click, now);
        self.version_clicks = next;
        self.version_last_click = if triggered { None } else { Some(now) };
        if !triggered {
            return;
        }
        self.config.debug_mode = !self.config.debug_mode;
        self.save_config();
        self.notice = if self.config.debug_mode {
            "调试模式已开启，侧边栏已显示「插件诊断」".to_owned()
        } else {
            "调试模式已关闭".to_owned()
        };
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
                        this.gacha.selected_uid = None;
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
        self.gacha.selected_uid = None;
        let data_dir = self.data_dir();
        let _ = paths::ensure_data_dir(&data_dir);
        self.reload_gacha();
        self.notice = format!("数据目录已恢复默认: {}", data_dir.display());
    }

    fn select_custom_background(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title("选择页面背景图")
                        .add_filter("图片文件", &["jpg", "jpeg", "png", "webp", "gif", "bmp"])
                        .pick_file()
                })
                .await;
            let Some(source) = picked else {
                return;
            };
            let imported = cx
                .background_spawn(async move { crate::background::import(&source) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match imported {
                    Ok(path) => {
                        let configured = path.to_string_lossy().into_owned();
                        match crate::background::load(&configured) {
                            Some(image) => {
                                this.config.custom_background_image = configured;
                                this.custom_background = Some(image);
                                this.save_config();
                                this.notice = "已应用自定义页面背景".to_owned();
                            }
                            None => {
                                this.notice = "背景图加载失败，请尝试其他图片".to_owned();
                            }
                        }
                    }
                    Err(error) => {
                        this.notice = format!("设置背景图失败: {error:#}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn clear_custom_background(&mut self) {
        self.config.custom_background_image.clear();
        self.custom_background = None;
        self.save_config();
        crate::background::remove_cached();
        self.notice = "已清除自定义页面背景".to_owned();
    }

    pub(super) fn step_custom_background_overlay(&mut self, delta: i32) {
        let current = self
            .config
            .custom_background_overlay
            .min(crate::background::MAX_OVERLAY) as i32;
        let next = (current + delta).clamp(0, crate::background::MAX_OVERLAY as i32) as u8;
        if next != self.config.custom_background_overlay {
            self.config.custom_background_overlay = next;
            self.save_config();
        }
    }

    pub(super) fn set_theme_color(&mut self, color: Option<ThemeColor>, cx: &mut Context<Self>) {
        self.config.theme_color = color.map(|value| value.to_hex()).unwrap_or_default();
        self.save_config();
        super::theme::sync_component_theme(cx, self.config.theme != "light", &self.config.theme_color);
        self.notice = match color {
            Some(value) => format!("主题色已设置为 {}", value.to_hex()),
            None => "已恢复默认主题色".to_owned(),
        };
    }

    fn pick_custom_theme_color(&mut self, cx: &mut Context<Self>) {
        let dark = self.config.theme != "light";
        let initial = resolve_theme_color(&self.config.theme_color, dark).to_rgb_u32();
        let hwnd = self.window_hwnd;
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async move { crate::win::dialog::pick_color(initial, hwnd) })
                .await;
            if let Some(rgb) = picked {
                let _ = this.update(cx, |this, cx| {
                    this.set_theme_color(Some(ThemeColor::from_rgb_u32(rgb)), cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.config.theme != "light";
        self.config.theme = if dark {
            "light".to_owned()
        } else {
            "dark".to_owned()
        };
        self.save_config();
        Theme::change(
            if dark {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            Some(window),
            cx,
        );
        super::theme::sync_component_theme(cx, !dark, &self.config.theme_color);
        cx.notify();
    }

    pub(super) fn render_settings(
        &self,
        view: &Entity<AppView>,
        p: Palette,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let data_dir = self.data_dir();
        let db_path = paths::database_path(&data_dir);
        let dark = self.config.theme != "light";
        let elevated = self.elevated;
        let view_theme = view.clone();
        let view_pick = view.clone();
        let view_reset = view.clone();
        let view_restart = view.clone();
        let view_bg_pick = view.clone();
        let view_bg_clear = view.clone();
        let view_bg_overlay_dec = view.clone();
        let view_bg_overlay_inc = view.clone();
        let view_color_pick = view.clone();
        let view_color_reset = view.clone();
        let view_close_minimize = view.clone();
        let view_close_exit = view.clone();
        let view_version = view.clone();
        let minimize_to_tray = self.config.minimize_to_tray;
        let dir_for_open = data_dir.clone();
        let has_custom_background = self.custom_background.is_some();
        let custom_overlay = self
            .config
            .custom_background_overlay
            .min(crate::background::MAX_OVERLAY);
        let current_theme_color = resolve_theme_color(&self.config.theme_color, dark);
        let has_custom_theme_color = ThemeColor::parse_hex(&self.config.theme_color).is_some();
        let theme_swatches: Vec<(ThemeColor, Entity<AppView>)> = THEME_COLOR_PRESETS
            .iter()
            .filter_map(|hex| ThemeColor::parse_hex(hex).map(|color| (color, view.clone())))
            .collect();
        let mut theme_swatches_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .flex_wrap()
            .child(
                div()
                    .mr(px(4.))
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child("预设主题色"),
            );
        for (index, (color, view_color)) in theme_swatches.into_iter().enumerate() {
            let selected = current_theme_color == color;
            theme_swatches_row = theme_swatches_row.child(
                h_flex()
                    .id(("theme-color-swatch", index))
                    .size(px(30.))
                    .items_center()
                    .justify_center()
                    .rounded(px(999.))
                    .border_2()
                    .border_color(if selected {
                        p.text
                    } else {
                        rgba(0x00000000)
                    })
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        view_color.update(cx, |this, cx| {
                            this.set_theme_color(Some(color), cx);
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .size(px(20.))
                            .rounded(px(999.))
                            .bg(rgb(color.to_rgb_u32()))
                            .border_1()
                            .border_color(with_alpha(p.text, 0.18)),
                    ),
            );
        }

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
                                            .child(icon_tile(
                                                IconName::Palette,
                                                p.accent_soft,
                                                p.accent_bright,
                                                32.,
                                            ))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .text_size(px(14.))
                                                            .text_color(p.text)
                                                            .child("主题色"),
                                                    )
                                                    .child(muted_text(
                                                        "由深到浅生成按钮、卡片与背景配色",
                                                        p,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .size(px(22.))
                                                    .rounded(px(999.))
                                                    .bg(rgb(current_theme_color.to_rgb_u32()))
                                                    .border_1()
                                                    .border_color(p.border_strong),
                                            )
                                            .child(chip(
                                                current_theme_color.to_hex(),
                                                p.chip_bg,
                                                p.accent2,
                                            ))
                                            .child(
                                                Button::new("settings-theme-color-pick")
                                                    .label("自定义颜色")
                                                    .icon(IconName::Palette)
                                                    .outline()
                                                    .on_click(move |_, _, cx| {
                                                        view_color_pick.update(cx, |this, cx| {
                                                            this.pick_custom_theme_color(cx);
                                                        });
                                                    }),
                                            )
                                            .when(has_custom_theme_color, |el| {
                                                el.child(
                                                    Button::new("settings-theme-color-reset")
                                                        .label("恢复默认")
                                                        .ghost()
                                                        .on_click(move |_, _, cx| {
                                                            view_color_reset.update(cx, |this, cx| {
                                                                this.set_theme_color(None, cx);
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                            }),
                                    ),
                            )
                            .child(theme_swatches_row)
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
                            .child(title("页面背景", p))
                            .child(
                                if let Some(image) = self.custom_background.as_ref() {
                                    div()
                                        .relative()
                                        .w_full()
                                        .h(px(168.))
                                        .rounded(px(14.))
                                        .overflow_hidden()
                                        .border_1()
                                        .border_color(p.border)
                                        .bg(p.input_bg)
                                        .child(
                                            img(ImageSource::Render(image.clone()))
                                                .absolute()
                                                .top(px(0.))
                                                .left(px(0.))
                                                .size_full()
                                                .object_fit(ObjectFit::Cover),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .top(px(0.))
                                                .left(px(0.))
                                                .size_full()
                                                .bg(with_alpha(
                                                    p.bg,
                                                    custom_overlay as f32 / 100.0,
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .absolute()
                                                .left(px(12.))
                                                .bottom(px(12.))
                                                .px(px(10.))
                                                .py(px(5.))
                                                .rounded(px(999.))
                                                .bg(rgba(0x05080FB3))
                                                .child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .child("当前背景预览"),
                                                ),
                                        )
                                        .into_any_element()
                                } else {
                                    h_flex()
                                        .w_full()
                                        .h(px(120.))
                                        .items_center()
                                        .justify_center()
                                        .gap(px(12.))
                                        .rounded(px(14.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .child(icon_tile(
                                            IconName::Frame,
                                            p.accent_soft,
                                            p.accent_bright,
                                            38.,
                                        ))
                                        .child(
                                            v_flex()
                                                .gap(px(3.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(p.text)
                                                        .child("尚未设置自定义背景"),
                                                )
                                                .child(muted_text(
                                                    "选择一张图片，作为主页之外所有页面的背景",
                                                    p,
                                                )),
                                        )
                                        .into_any_element()
                                },
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(px(8.))
                                    .flex_wrap()
                                    .child(
                                        (if has_custom_background {
                                            Button::new("settings-pick-background")
                                                .label("更换图片")
                                                .icon(IconName::Frame)
                                                .outline()
                                        } else {
                                            Button::new("settings-pick-background")
                                                .label("选择图片")
                                                .icon(IconName::Frame)
                                                .primary()
                                        })
                                        .on_click(move |_, _, cx| {
                                            view_bg_pick.update(cx, |this, cx| {
                                                this.select_custom_background(cx);
                                            });
                                        }),
                                    )
                                    .when(has_custom_background, |el| {
                                        el.child(
                                            Button::new("settings-clear-background")
                                                .label("清除背景")
                                                .icon(IconName::Delete)
                                                .ghost()
                                                .on_click(move |_, _, cx| {
                                                    view_bg_clear.update(cx, |this, cx| {
                                                        this.clear_custom_background();
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                setting_row(p)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .flex_1()
                                            .min_w(px(0.))
                                            .child(icon_tile(
                                                IconName::Palette,
                                                p.accent_soft,
                                                p.accent_bright,
                                                32.,
                                            ))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .text_size(px(14.))
                                                            .text_color(p.text)
                                                            .child("背景遮罩"),
                                                    )
                                                    .child(muted_text(
                                                        "遮罩越强，背景图越淡，页面内容越清晰",
                                                        p,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                Button::new("settings-bg-overlay-dec")
                                                    .label("−")
                                                    .compact()
                                                    .outline()
                                                    .disabled(!has_custom_background)
                                                    .on_click(move |_, _, cx| {
                                                        view_bg_overlay_dec.update(cx, |this, cx| {
                                                            this.step_custom_background_overlay(
                                                                -crate::background::OVERLAY_STEP,
                                                            );
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .w(px(72.))
                                                    .py(px(4.))
                                                    .rounded(px(8.))
                                                    .bg(p.chip_bg)
                                                    .text_center()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.accent2)
                                                    .child(format!("{custom_overlay}%")),
                                            )
                                            .child(
                                                Button::new("settings-bg-overlay-inc")
                                                    .label("+")
                                                    .compact()
                                                    .outline()
                                                    .disabled(!has_custom_background)
                                                    .on_click(move |_, _, cx| {
                                                        view_bg_overlay_inc.update(cx, |this, cx| {
                                                            this.step_custom_background_overlay(
                                                                crate::background::OVERLAY_STEP,
                                                            );
                                                            cx.notify();
                                                        });
                                                    }),
                                            ),
                                    ),
                            )
                            .child(muted_text(
                                "支持 JPG、PNG、WebP、GIF、BMP；图片会复制到本地缓存，仅作用于主页以外的页面，主页轮播背景不受影响。",
                                p,
                            )),
                    )
                    .child(
                        card(p)
                            .child(title("关闭窗口", p))
                            .child(
                                setting_row(p)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .flex_1()
                                            .min_w(px(0.))
                                            .child(icon_tile(
                                                IconName::WindowClose,
                                                p.accent_soft,
                                                p.accent_bright,
                                                32.,
                                            ))
                                            .child(
                                                v_flex()
                                                    .gap(px(2.))
                                                    .child(
                                                        div()
                                                            .text_size(px(14.))
                                                            .text_color(p.text)
                                                            .child("关闭窗口时"),
                                                    )
                                                    .child(muted_text(
                                                        "点击主窗口关闭按钮时执行的操作；开启「关闭时询问」时每次都会先弹出选择框",
                                                        p,
                                                    )),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .flex_shrink_0()
                                            .child(
                                                (if minimize_to_tray {
                                                    Button::new("settings-close-minimize")
                                                        .label("最小化到托盘")
                                                        .icon(IconName::Minimize)
                                                        .primary()
                                                } else {
                                                    Button::new("settings-close-minimize")
                                                        .label("最小化到托盘")
                                                        .icon(IconName::Minimize)
                                                        .outline()
                                                })
                                                .on_click(move |_, _, cx| {
                                                    view_close_minimize.update(cx, |this, cx| {
                                                        this.config.minimize_to_tray = true;
                                                        this.save_config();
                                                        cx.notify();
                                                    });
                                                }),
                                            )
                                            .child(
                                                (if minimize_to_tray {
                                                    Button::new("settings-close-exit")
                                                        .label("退出程序")
                                                        .icon(IconName::CircleX)
                                                        .outline()
                                                } else {
                                                    Button::new("settings-close-exit")
                                                        .label("退出程序")
                                                        .icon(IconName::CircleX)
                                                        .primary()
                                                })
                                                .on_click(move |_, _, cx| {
                                                    view_close_exit.update(cx, |this, cx| {
                                                        this.config.minimize_to_tray = false;
                                                        this.save_config();
                                                        cx.notify();
                                                    });
                                                }),
                                            ),
                                    ),
                            )
                            .child(config_switch(
                                "settings-close-prompt",
                                "关闭时询问",
                                "关闭主窗口时弹出选项：最小化到托盘 / 退出程序，可勾选「不再提醒」",
                                self.config.close_prompt,
                                view,
                                |config| &mut config.close_prompt,
                                p,
                            ))
                            .child(muted_text(
                                "系统托盘右键菜单提供启动游戏、显示主页面、设置与退出。",
                                p,
                            )),
                    )
                    .child(
                        card(p)
                            .child(title("米游社签到", p))
                            .child(config_switch(
                                "settings-auto-sign-in",
                                "打开程序时自动签到",
                                "登录米游社账号后，打开程序会自动为所有已登录账号的国服角色进行游戏内签到",
                                self.config.auto_sign_in,
                                view,
                                |config| &mut config.auto_sign_in,
                                p,
                            ))
                            .child(config_switch(
                                "settings-auto-community-sign-in",
                                "打开程序时自动社区签到",
                                "自动为已扫码登录且包含 SToken 的国服账号完成米游社原神板块社区签到，同一天不会重复请求",
                                self.config.auto_community_sign_in,
                                view,
                                |config| &mut config.auto_community_sign_in,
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
                                                std::thread::spawn(move || {
                                                    let _ = system::shell_open(&dir, "", "");
                                                });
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
                                    .child(
                                        chip(
                                            format!("v{}", env!("CARGO_PKG_VERSION")),
                                            p.chip_bg,
                                            p.accent2,
                                        )
                                        .id("settings-version")
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            view_version.update(cx, |this, cx| {
                                                this.register_version_click();
                                                cx.notify();
                                            });
                                        }),
                                    ),
                            )
                            .child(self.render_update_card(view, p)),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::advance_version_clicks;
    use std::time::{Duration, Instant};

    #[test]
    fn version_clicks_trigger_after_five_consecutive_clicks() {
        let start = Instant::now();
        let mut count = 0;
        let mut last = None;
        for step in 0..4 {
            let now = start + Duration::from_millis(step * 300);
            let (next, triggered) = advance_version_clicks(count, last, now);
            assert!(!triggered);
            count = next;
            last = Some(now);
        }
        let (next, triggered) =
            advance_version_clicks(count, last, start + Duration::from_millis(1_200));
        assert!(triggered);
        assert_eq!(next, 0);
    }

    #[test]
    fn version_clicks_reset_after_pause() {
        let start = Instant::now();
        let mut count = 0;
        let mut last = None;
        for step in 0..4 {
            let now = start + Duration::from_millis(step * 300);
            let (next, _) = advance_version_clicks(count, last, now);
            count = next;
            last = Some(now);
        }
        let (next, triggered) =
            advance_version_clicks(count, last, start + Duration::from_secs(5));
        assert!(!triggered);
        assert_eq!(next, 1);
    }
}
