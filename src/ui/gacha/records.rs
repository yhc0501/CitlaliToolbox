use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::theme::Palette;
use super::super::widgets::*;
use super::super::AppView;
use super::RECORD_PAGE_SIZE;

impl AppView {
    pub(super) fn render_gacha_records(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let state = &self.gacha;
        let filtered: Vec<_> = state
            .records
            .iter()
            .rev()
            .filter(|record| state.record_pool == 0 || record.pool_type == state.record_pool)
            .filter(|record| state.record_rarity == 0 || record.quality == state.record_rarity)
            .collect();
        let total = filtered.len();
        let total_pages = total.div_ceil(RECORD_PAGE_SIZE).max(1);
        let page = state.record_page.min(total_pages - 1);
        let start = page * RECORD_PAGE_SIZE;
        let end = (start + RECORD_PAGE_SIZE).min(total);
        let page_items = &filtered[start..end];

        let filter_chip = |label: &'static str,
                           active: bool,
                           id: (&'static str, usize),
                           update: fn(&mut AppView, i32)|
         -> AnyElement {
            let view = view.clone();
            h_flex()
                .id(id)
                .px(px(11.))
                .py(px(5.))
                .rounded(px(999.))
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
                    view.update(cx, |this, cx| {
                        update(this, id.1 as i32);
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let mut pool_row = h_flex().gap(px(8.)).flex_wrap().items_center();
        for (label, pool) in [
            ("全部", 0),
            ("角色活动", 301),
            ("武器活动", 302),
            ("常驻", 200),
            ("集录", 500),
            ("新手", 100),
        ] {
            pool_row = pool_row.child(filter_chip(
                label,
                state.record_pool == pool,
                ("record-pool", pool as usize),
                |this, value| {
                    this.gacha.record_pool = value;
                    this.gacha.record_page = 0;
                },
            ));
        }

        let mut rarity_row = h_flex().gap(px(8.)).flex_wrap().items_center();
        for (label, rarity) in [("全部星级", 0), ("五星", 5), ("四星", 4), ("三星", 3)] {
            rarity_row = rarity_row.child(filter_chip(
                label,
                state.record_rarity == rarity as u8,
                ("record-rarity", rarity as usize),
                |this, value| {
                    this.gacha.record_rarity = value as u8;
                    this.gacha.record_page = 0;
                },
            ));
        }

        let mut rows = v_flex().w_full().gap(px(4.));
        if page_items.is_empty() {
            rows = rows.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(28.))
                    .child(muted_text("没有符合条件的记录", p)),
            );
        } else {
            rows = rows.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .pb(px(4.))
                    .child(
                        div()
                            .w(px(34.))
                            .text_size(px(11.))
                            .text_color(p.faint)
                            .child("序号"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(p.faint)
                            .child("物品"),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .text_size(px(11.))
                            .text_color(p.faint)
                            .child("卡池"),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .text_size(px(11.))
                            .text_color(p.faint)
                            .child("抽数"),
                    )
                    .child(
                        div()
                            .w(px(150.))
                            .text_size(px(11.))
                            .text_color(p.faint)
                            .child("时间"),
                    ),
            );
            for (offset, record) in page_items.iter().enumerate() {
                let color = match record.quality {
                    5 => p.orange,
                    4 => p.purple,
                    _ => p.blue,
                };
                let number = total - (start + offset);
                rows = rows.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(10.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(10.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .w(px(34.))
                                .text_size(px(11.))
                                .text_color(p.faint)
                                .child(format!("#{number}")),
                        )
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .items_center()
                                .gap(px(8.))
                                .child(div().size(px(7.)).rounded(px(999.)).bg(color))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(p.text)
                                        .child(record.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(p.faint)
                                        .child(if record.is_avatar { "角色" } else { "武器" }),
                                )
                                .child(chip(format!("{}★", record.quality), p.chip_bg, color)),
                        )
                        .child(
                            div()
                                .w(px(120.))
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(record.pool_label),
                        )
                        .child(
                            div()
                                .w(px(80.))
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(format!("第 {} 抽", record.index)),
                        )
                        .child(
                            div()
                                .w(px(150.))
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(local_time(record.time, "%Y-%m-%d %H:%M:%S")),
                        ),
                );
            }
        }

        let view_prev = view.clone();
        let view_next = view.clone();
        let pager = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(div().text_size(px(12.)).text_color(p.muted).child(format!(
                "共 {} 条记录 · 第 {} / {} 页",
                total,
                page + 1,
                total_pages
            )))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("records-prev")
                            .label("上一页")
                            .icon(IconName::ChevronLeft)
                            .compact()
                            .outline()
                            .disabled(page == 0)
                            .on_click(move |_, _, cx| {
                                view_prev.update(cx, |this, cx| {
                                    this.gacha.record_page =
                                        this.gacha.record_page.saturating_sub(1);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("records-next")
                            .label("下一页")
                            .icon(IconName::ChevronRight)
                            .compact()
                            .outline()
                            .disabled(page + 1 >= total_pages)
                            .on_click(move |_, _, cx| {
                                view_next.update(cx, |this, cx| {
                                    if this.gacha.record_page + 1 < total_pages {
                                        this.gacha.record_page += 1;
                                    }
                                    cx.notify();
                                });
                            }),
                    ),
            );

        let mut root = v_flex().w_full().gap(px(12.));
        root = root.child(
            card(p)
                .gap(px(8.))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap(px(10.))
                        .child(title("全部祈愿记录", p))
                        .child(chip(format!("共 {} 抽", total), p.chip_bg, p.accent2)),
                )
                .child(muted_text("按时间从新到旧排列，可按卡池和星级筛选。", p))
                .child(pool_row)
                .child(rarity_row),
        );
        root = root.child(card(p).gap(px(6.)).child(rows).child(pager));
        root.into_any_element()
    }
}
