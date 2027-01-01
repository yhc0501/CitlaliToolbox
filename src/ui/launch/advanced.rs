use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::config::DelayedProgram;
use crate::win::system;

use super::super::theme::Palette;
use super::super::widgets::*;
use super::super::AppView;

impl AppView {
    pub(super) fn render_launch_advanced(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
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
                        .child(icon_tile(
                            IconName::Rocket,
                            p.accent_soft,
                            p.accent_bright,
                            36.,
                        ))
                        .child(
                            v_flex()
                                .gap(px(2.))
                                .min_w(px(0.))
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(p.faint)
                                        .child("程序路径"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(if program.trim().is_empty() {
                                            p.muted
                                        } else {
                                            p.text
                                        })
                                        .child(program_display),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap(px(8.))
                        .flex_wrap()
                        .child(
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
                                        let path = path.trim().to_owned();
                                        if path.is_empty() {
                                            return;
                                        }
                                        let _ = cx;
                                        std::thread::spawn(move || {
                                            let _ = system::shell_open(&path, "", "");
                                        });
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

        let mut delayed_card = card(p).child(title("延时启动列表", p)).child(muted_text(
            "添加可执行文件并设置延时秒数；启动游戏或点击按钮后按延时运行。",
            p,
        ));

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
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child("尚未添加任何程序"),
                    ),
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
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(program.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(p.muted)
                                            .child(program.path.clone()),
                                    ),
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
                                            if let Some(entry) =
                                                this.config.delayed_programs.get_mut(index)
                                            {
                                                entry.delay_seconds =
                                                    entry.delay_seconds.saturating_sub(5);
                                            }
                                            this.save_config();
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(chip(
                                format!("{}s", program.delay_seconds),
                                p.chip_bg,
                                p.accent2,
                            ))
                            .child(
                                Button::new(format!("delay-inc-{index}"))
                                    .label("+5s")
                                    .compact()
                                    .outline()
                                    .on_click({
                                        let view = view.clone();
                                        move |_, _, cx| {
                                            view.update(cx, |this, cx| {
                                                if let Some(entry) =
                                                    this.config.delayed_programs.get_mut(index)
                                                {
                                                    entry.delay_seconds =
                                                        entry.delay_seconds.saturating_add(5);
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
                                            .map(|entry| entry.path.trim().to_owned())
                                            .unwrap_or_default();
                                        if path.is_empty() {
                                            return;
                                        }
                                        std::thread::spawn(move || {
                                            let _ = system::shell_open(&path, "", "");
                                        });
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
}
