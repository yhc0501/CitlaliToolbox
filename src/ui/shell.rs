use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::theme::{gradient, with_alpha, Palette};
use super::widgets::*;
use super::{AppView, Page};

impl AppView {
    pub(super) fn render_sidebar(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let collapsed = self.config.sidebar_collapsed;
        let transparent = self.page == Page::Home;
        let nav = move |label: &'static str,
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
                .py(px(10.))
                .rounded(px(12.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(if transparent {
                        with_alpha(p.accent_soft, 0.72)
                    } else {
                        p.accent_soft
                    })
                    .border_1()
                    .border_color(if transparent {
                        with_alpha(p.border_strong, 0.72)
                    } else {
                        p.border_strong
                    })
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
                        if target == Page::Home {
                            this.enter_home(cx);
                        } else if target == Page::Gacha {
                            this.enter_gacha(cx);
                        } else if target == Page::DailyNote {
                            this.enter_daily_note(cx);
                        } else if target == Page::Miyoushe {
                            this.enter_miyoushe(cx);
                        } else if target == Page::Diagnostics {
                            this.enter_diagnostics(cx);
                        } else {
                            this.page = target;
                        }
                        cx.notify();
                    });
                })
                .child(
                    h_flex()
                        .w(px(40.))
                        .flex_shrink_0()
                        .justify_center()
                        .child(icon(
                            icon_name,
                            18.,
                            if active { p.accent_bright } else { p.muted },
                        )),
                )
                .when(!collapsed, |el| {
                    el.child(
                        div()
                            .text_size(px(14.))
                            .text_color(if active { p.text } else { p.muted })
                            .child(label),
                    )
                })
                .when(active && !collapsed, |el| {
                    el.child(div().flex_1())
                        .child(div().size(px(6.)).rounded(px(999.)).bg(p.accent))
                })
                .into_any_element()
        };

        let view_theme = view.clone();
        let view_toggle = view.clone();
        let dark = self.config.theme != "light";
        let running = self.launch.game_status.running;
        let status_text = if running {
            "游戏运行中".to_owned()
        } else {
            "游戏未运行".to_owned()
        };

        let brand = if collapsed {
            h_flex()
                .w_full()
                .justify_center()
                .pt(px(8.))
                .pb(px(10.))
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
        } else {
            h_flex()
                .w(px(188.))
                .items_center()
                .pt(px(8.))
                .pb(px(10.))
                .child(
                    h_flex()
                        .h(px(38.))
                        .items_center()
                        .gap(px(10.))
                        .px(px(1.))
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
                                        .line_height(px(20.))
                                        .text_size(px(17.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child("茜特拉莉"),
                                )
                                .child(
                                    div()
                                        .line_height(px(14.))
                                        .text_size(px(11.))
                                        .text_color(p.muted)
                                        .child("工具箱"),
                                ),
                        ),
                )
        };

        let toggle_button = Button::new("sidebar-toggle")
            .icon(if collapsed {
                IconName::PanelLeftOpen
            } else {
                IconName::PanelLeftClose
            })
            .ghost()
            .compact()
            .on_click(move |_, _, cx| {
                view_toggle.update(cx, |this, cx| {
                    this.config.sidebar_collapsed = !this.config.sidebar_collapsed;
                    this.sidebar_toggle_seq = this.sidebar_toggle_seq.wrapping_add(1);
                    this.save_config();
                    cx.notify();
                });
            });

        // 折叠/展开时折叠按钮固定在同一屏幕位置：左侧 32px 中心，
        // 因此展开态用 40px 宽的固定槽位（12px 边距 + 20px 半宽 = 32px），
        // 折叠态整栏居中（64px / 2 = 32px）。
        let nav_header = if collapsed {
            h_flex()
                .w_full()
                .items_center()
                .justify_center()
                .pb(px(8.))
                .child(toggle_button)
        } else {
            h_flex()
                .w(px(188.))
                .items_center()
                .gap(px(4.))
                .pb(px(8.))
                .child(
                    h_flex()
                        .w(px(40.))
                        .flex_shrink_0()
                        .justify_center()
                        .child(toggle_button),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.faint)
                        .child("导航"),
                )
        };

        let mut sidebar = v_flex()
            .w(if collapsed { px(64.) } else { px(212.) })
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .bg(if transparent {
                with_alpha(p.sidebar, 0.58)
            } else {
                p.sidebar
            })
            .border_r_1()
            .border_color(if transparent {
                with_alpha(p.border, 0.55)
            } else {
                p.border
            })
            .px(px(12.))
            .pt(px(8.))
            .pb(if collapsed { px(8.) } else { px(12.) })
            .gap(px(4.))
            .child(brand)
            .child(nav_header)
            .child(nav(
                "主页",
                Page::Home,
                self.page == Page::Home,
                "nav-home",
                IconName::House,
            ))
            .child(nav(
                "启动游戏",
                Page::Launch,
                self.page == Page::Launch,
                "nav-launch",
                IconName::Gamepad2,
            ))
            .child(nav(
                "祈愿记录",
                Page::Gacha,
                self.page == Page::Gacha,
                "nav-gacha",
                IconName::ScrollText,
            ))
            .child(nav(
                "实时便笺",
                Page::DailyNote,
                self.page == Page::DailyNote,
                "nav-daily-note",
                IconName::Clock,
            ))
            .child(nav(
                "米游社",
                Page::Miyoushe,
                self.page == Page::Miyoushe,
                "nav-miyoushe",
                IconName::MessagesSquare,
            ))
            .when(self.config.debug_mode, |el| {
                el.child(nav(
                    "插件诊断",
                    Page::Diagnostics,
                    self.page == Page::Diagnostics,
                    "nav-diagnostics",
                    IconName::Stethoscope,
                ))
            })
            .child(nav(
                "设置",
                Page::Settings,
                self.page == Page::Settings,
                "nav-settings",
                IconName::Settings,
            ))
            .child(div().flex_1());

        if !collapsed {
            sidebar = sidebar.child(
                v_flex()
                    .w(px(188.))
                    .flex_shrink_0()
                    .gap(px(6.))
                    .p(px(12.))
                    .mb(px(8.))
                    .rounded(px(14.))
                    .bg(if transparent {
                        with_alpha(p.card, 0.72)
                    } else {
                        p.card
                    })
                    .border_1()
                    .border_color(if transparent {
                        with_alpha(p.border, 0.65)
                    } else {
                        p.border
                    })
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().size(px(7.)).rounded(px(999.)).bg(if running {
                                p.green
                            } else {
                                p.faint
                            }))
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
                            .child({
                                if !self.elevated {
                                    "需要管理员权限".to_owned()
                                } else {
                                    let names =
                                        crate::plugins::enabled_short_names(&self.config.plugins);
                                    if names.is_empty() {
                                        "游戏增强未开启".to_owned()
                                    } else {
                                        format!("已启用：{}", names.join(" + "))
                                    }
                                }
                            }),
                    ),
            );
        }

        let theme_button = if collapsed {
            Button::new("theme-toggle")
                .icon(if dark { IconName::Sun } else { IconName::Moon })
                .ghost()
                .w_full()
                .on_click(move |_, window, cx| {
                    view_theme.update(cx, |this, cx| this.toggle_theme(window, cx));
                })
        } else {
            Button::new("theme-toggle")
                .label(if dark {
                    "切换到浅色"
                } else {
                    "切换到深色"
                })
                .icon(if dark { IconName::Sun } else { IconName::Moon })
                .ghost()
                .w(px(188.))
                .on_click(move |_, window, cx| {
                    view_theme.update(cx, |this, cx| this.toggle_theme(window, cx));
                })
        };

        sidebar = sidebar.child(theme_button).child(
            div()
                .px(if collapsed { px(0.) } else { px(8.) })
                .pt(px(4.))
                .text_size(px(11.))
                .text_color(p.faint)
                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
        );
        if self.sidebar_toggle_seq == 0 {
            sidebar.into_any_element()
        } else {
            let (from, to) = if collapsed { (212.0, 64.0) } else { (64.0, 212.0) };
            animate_width(
                sidebar,
                ("sidebar-width", self.sidebar_toggle_seq as usize),
                from,
                to,
                200,
            )
        }
    }

    pub(super) fn render_status_bar(&self, p: Palette) -> Div {
        let has_notice = !self.notice.is_empty();
        let transparent_background = self.custom_background.is_some();
        h_flex()
            .w_full()
            .px(px(22.))
            .py(px(9.))
            .gap(px(8.))
            .items_center()
            .bg(if transparent_background {
                with_alpha(p.sidebar, 0.72)
            } else {
                p.sidebar
            })
            .border_t_1()
            .border_color(if transparent_background {
                with_alpha(p.border, 0.55)
            } else {
                p.border
            })
            .child(div().size(px(6.)).rounded(px(999.)).bg(if has_notice {
                p.accent2
            } else {
                p.green
            }))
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
}
