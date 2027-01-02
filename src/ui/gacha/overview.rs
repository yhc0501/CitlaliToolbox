use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::gacha::stats::{SummaryItem, WishSummary};

use super::super::theme::{gradient, with_alpha, Palette};
use super::super::widgets::*;
use super::super::AppView;
use super::{icon_data, PoolCardView, PoolKind, PoolStatMode};

/// 柱状图单个卡片最多渲染的五星条目数；四星以内嵌图标展示，不额外占用行。
const MAX_BAR_ROWS: usize = 80;

const BAR_GREEN: u32 = 0x4B9C68;
const BAR_GREEN_LIGHT: u32 = 0x74C68A;
const BAR_GOLD: u32 = 0xB27D2C;
const BAR_GOLD_LIGHT: u32 = 0xD8B25A;
const BAR_RED_ORANGE: u32 = 0xD3654C;
const BAR_RED_ORANGE_LIGHT: u32 = 0xE9896B;
const BAR_RED: u32 = 0xC94D41;
const BAR_RED_LIGHT: u32 = 0xE0725F;
const WAI_RED: u32 = 0xC94D41;

struct PoolRating {
    title: &'static str,
    detail: String,
    color: Rgba,
}

fn avg_rating(avg: f64, event: bool) -> (&'static str, u32) {
    let limits = if event {
        [75.0, 100.0, 118.0]
    } else {
        [50.0, 62.0, 74.0]
    };
    let colors = [0x3E9D68, 0x4A9C6D, 0xC18A38, 0xCF5D50];
    if avg <= limits[0] {
        ("天命欧皇", colors[0])
    } else if avg <= limits[1] {
        ("薛定谔的欧洲人", colors[1])
    } else if avg <= limits[2] {
        ("稳步小非", colors[2])
    } else {
        ("非酋本酋", colors[3])
    }
}

fn pool_rating(kind: PoolKind, summary: &WishSummary) -> PoolRating {
    if !summary.has_data() {
        return PoolRating {
            title: "暂无评级",
            detail: "暂无记录".to_owned(),
            color: rgb(0x7C8494),
        };
    }
    if kind.is_event() {
        let ups = summary.up_count();
        if ups > 0 && summary.avg_up_orange > 0.0 {
            let (title, color) = avg_rating(summary.avg_up_orange, true);
            return PoolRating {
                title,
                detail: format!("UP 平均 {:.2} 抽 · UP {}", summary.avg_up_orange, ups),
                color: rgb(color),
            };
        }
        PoolRating {
            title: "蓄势待发",
            detail: "暂无 UP 五星记录".to_owned(),
            color: rgb(0x4E8FB5),
        }
    } else if summary.avg_orange > 0.0 {
        let (title, color) = avg_rating(summary.avg_orange, false);
        PoolRating {
            title,
            detail: format!("五星平均 {:.2} 抽", summary.avg_orange),
            color: rgb(color),
        }
    } else {
        PoolRating {
            title: "蓄势待发",
            detail: "暂无五星记录".to_owned(),
            color: rgb(0x4E8FB5),
        }
    }
}

struct BarTier {
    c1: Rgba,
    c2: Rgba,
    badge: Option<&'static str>,
}

fn luck_tier(pulls: i32, guarantee: i32) -> BarTier {
    let value = pulls as f32;
    let limit = guarantee as f32;
    if pulls >= guarantee - 10 {
        BarTier {
            c1: rgb(BAR_RED),
            c2: rgb(BAR_RED_LIGHT),
            badge: Some("超非"),
        }
    } else if value >= limit * 0.82 {
        BarTier {
            c1: rgb(BAR_RED_ORANGE),
            c2: rgb(BAR_RED_ORANGE_LIGHT),
            badge: None,
        }
    } else if value >= limit * 0.62 {
        BarTier {
            c1: rgb(BAR_GOLD),
            c2: rgb(BAR_GOLD_LIGHT),
            badge: None,
        }
    } else {
        BarTier {
            c1: rgb(BAR_GREEN),
            c2: rgb(BAR_GREEN_LIGHT),
            badge: None,
        }
    }
}

impl AppView {
    pub(super) fn render_gacha_overview(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let stats = &self.gacha.statistics;
        let mut root = v_flex().w_full().gap(px(14.));

        if stats.total_pulls == 0 {
            root = root.child(
                card(p)
                    .items_center()
                    .gap(px(8.))
                    .py(px(26.))
                    .child(icon_tile(
                        IconName::Sparkles,
                        p.accent_soft,
                        p.accent_bright,
                        42.,
                    ))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child("该 UID 还没有可统计的祈愿记录"),
                    )
                    .child(muted_text(
                        "刷新或导入记录后，这里会展示卡池评级、卡池卡片与柱状图。",
                        p,
                    )),
            );
            return root.into_any_element();
        }

        let mut cards = h_flex().w_full().flex_wrap().items_start().gap(px(14.));
        for kind in PoolKind::ALL {
            let summary = kind.summary(stats);
            if !summary.has_data() && !PoolKind::MAIN.contains(&kind) {
                continue;
            }
            cards = cards.child(self.render_pool_card(view, kind, summary, p));
        }
        root = root.child(cards);
        root.into_any_element()
    }

    fn render_pool_card(
        &self,
        view: &Entity<AppView>,
        kind: PoolKind,
        summary: &WishSummary,
        p: Palette,
    ) -> AnyElement {
        let idx = kind.index();
        let mode = self.gacha.pool_views[idx];
        let grid_active = mode == PoolCardView::Grid;
        let bar_active = mode == PoolCardView::Bars;

        let toggle = |target: PoolCardView,
                      icon_name: IconName,
                      active: bool,
                      target_view: Entity<AppView>,
                      slot: usize|
         -> AnyElement {
            h_flex()
                .id(("pool-view-toggle", idx * 2 + slot))
                .size(px(26.))
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(p.card)
                        .border_1()
                        .border_color(p.border_strong)
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(1.), p.shadow.into()).blur_radius(px(4.))
                        ])
                })
                .when(!active, |el| el.bg(p.card_alt))
                .hover(move |style| {
                    if active {
                        style
                    } else {
                        style.bg(p.card_hover)
                    }
                })
                .child(icon(
                    icon_name,
                    14.,
                    if active { p.accent_bright } else { p.muted },
                ))
                .on_click(move |_, _, cx| {
                    target_view.update(cx, |this, cx| {
                        this.gacha.pool_views[idx] = target;
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let toggles = h_flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(10.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .child(toggle(
                PoolCardView::Grid,
                IconName::LayoutGrid,
                grid_active,
                view.clone(),
                0,
            ))
            .child(toggle(
                PoolCardView::Bars,
                IconName::ChartBar,
                bar_active,
                view.clone(),
                1,
            ));

        let icon_name = match kind {
            PoolKind::Avatar => IconName::Star,
            PoolKind::Weapon => IconName::Swords,
            PoolKind::Standard => IconName::Sparkles,
            PoolKind::Chronicled => IconName::Trophy,
            PoolKind::Novice => IconName::Package,
        };

        let header = h_flex()
            .w_full()
            .items_center()
            .gap(px(7.))
            .child(icon(icon_name, 15., p.accent_bright))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(kind.title()),
            )
            .child(div().flex_1())
            .child(toggles);

        let body = match mode {
            PoolCardView::Grid => self.render_grid_body(view, kind, summary, idx, p),
            PoolCardView::Bars => self.render_bar_body(view, kind, summary, idx, p),
        };

        card(p)
            .flex_1()
            .min_w(px(292.))
            .max_w(px(600.))
            .p(px(14.))
            .gap(px(8.))
            .child(header)
            .child(render_pool_headline(summary, p))
            .child(body)
            .into_any_element()
    }

    fn render_grid_body(
        &self,
        view: &Entity<AppView>,
        kind: PoolKind,
        summary: &WishSummary,
        idx: usize,
        p: Palette,
    ) -> AnyElement {
        let mode = self.gacha.pool_stat_modes[idx];

        let segment = |label: &'static str,
                       target: PoolStatMode,
                       active: bool,
                       icon_name: IconName,
                       slot: usize|
         -> AnyElement {
            let target_view = view.clone();
            h_flex()
                .id(("pool-stat-mode", idx * 2 + slot))
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .py(px(6.))
                .rounded(px(8.))
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(p.card)
                        .border_1()
                        .border_color(p.border_strong)
                        .text_color(p.accent_bright)
                        .font_weight(FontWeight::SEMIBOLD)
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(1.), p.shadow.into()).blur_radius(px(4.))
                        ])
                })
                .when(!active, |el| el.text_color(p.muted))
                .hover(move |style| {
                    if active {
                        style
                    } else {
                        style.text_color(p.text)
                    }
                })
                .child(icon(
                    icon_name,
                    13.,
                    if active { p.accent_bright } else { p.muted },
                ))
                .child(div().text_size(px(12.5)).child(label))
                .on_click(move |_, _, cx| {
                    target_view.update(cx, |this, cx| {
                        this.gacha.pool_stat_modes[idx] = target;
                        cx.notify();
                    });
                })
                .into_any_element()
        };

        let mut body = v_flex().w_full().gap(px(8.)).child(
            h_flex()
                .w_full()
                .p(px(3.))
                .rounded(px(10.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(segment(
                    "统计",
                    PoolStatMode::Stats,
                    mode == PoolStatMode::Stats,
                    IconName::ChartColumn,
                    0,
                ))
                .child(segment(
                    "比例",
                    PoolStatMode::Ratio,
                    mode == PoolStatMode::Ratio,
                    IconName::ChartPie,
                    1,
                )),
        );

        if !summary.has_data() {
            return body.child(render_empty_pool(p)).into_any_element();
        }

        body = match mode {
            PoolStatMode::Stats => body
                .child(render_stats_panel(kind, summary, p))
                .child(self.render_summary_item_grid(summary, p)),
            PoolStatMode::Ratio => body.child(render_ratio_panel(summary, p)),
        };
        body.into_any_element()
    }

    fn render_bar_body(
        &self,
        view: &Entity<AppView>,
        kind: PoolKind,
        summary: &WishSummary,
        idx: usize,
        p: Palette,
    ) -> AnyElement {
        let show_four = self.gacha.pool_show_four[idx];
        let rating = pool_rating(kind, summary);
        let view_switch = view.clone();

        let switch = Switch::new(("pool-show-four", idx))
            .checked(show_four)
            .small()
            .tooltip("在柱状图中同时展示四星记录")
            .on_click(move |value, _, cx| {
                let value = *value;
                view_switch.update(cx, |this, cx| {
                    this.gacha.pool_show_four[idx] = value;
                    cx.notify();
                });
            });

        let mut body = v_flex().w_full().gap(px(8.)).child(
            v_flex()
                .w_full()
                .gap(px(7.))
                .p(px(9.))
                .rounded(px(10.))
                .bg(with_alpha(rating.color, 0.08))
                .border_1()
                .border_color(with_alpha(rating.color, 0.22))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(with_alpha(rating.color, 0.14))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rating.color)
                                .child("卡池评级"),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rating.color)
                                .child(rating.title),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .flex_wrap()
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child(rating.detail),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(p.muted)
                                        .child("展示四星"),
                                )
                                .child(switch),
                        ),
                ),
        );

        let fives: Vec<&SummaryItem> = summary.summaries.iter().collect();
        let mut cycle_fours: Vec<Vec<(&SummaryItem, i32)>> =
            (0..fives.len()).map(|_| Vec::new()).collect();
        let mut pending_fours: Vec<(&SummaryItem, i32)> = Vec::new();
        if show_four {
            // 四星归入「其后最近一个五星」所在的周期；同一周期内相同物品合并并记录数量。
            for four in summary.four_stars.iter().rev() {
                let target = fives.iter().rposition(|five| five.time >= four.time);
                let bucket = match target {
                    Some(index) => &mut cycle_fours[index],
                    None => &mut pending_fours,
                };
                if let Some(entry) = bucket
                    .iter_mut()
                    .find(|(existing, _)| existing.item_id == four.item_id)
                {
                    entry.1 += 1;
                } else {
                    bucket.push((four, 1));
                }
            }
        }
        let total_records = fives.len();

        let legend = |label: &'static str, tone: Rgba| -> AnyElement {
            h_flex()
                .items_center()
                .gap(px(4.))
                .child(div().size(px(7.)).rounded(px(2.)).bg(tone))
                .child(div().text_size(px(10.5)).text_color(p.muted).child(label))
                .into_any_element()
        };

        body = body.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .flex_wrap()
                .child(legend("欧", rgb(BAR_GREEN)))
                .child(legend("平稳", rgb(BAR_GOLD)))
                .child(legend("偏非", rgb(BAR_RED_ORANGE)))
                .child(legend("超非", rgb(BAR_RED)))
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.faint)
                        .child(format!("共 {} 条 · 长度按保底比例", total_records)),
                ),
        );

        let mut list = v_flex().w_full().gap(px(6.));

        if show_four && !pending_fours.is_empty() {
            let mut pending_row = h_flex()
                .w_full()
                .items_center()
                .gap(px(5.))
                .flex_wrap()
                .child(
                    div()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.chip_bg)
                        .text_size(px(10.5))
                        .text_color(p.muted)
                        .child("当前垫抽四星"),
                );
            for (four, count) in &pending_fours {
                pending_row = pending_row.child(self.render_four_star_chip(four, *count, p));
            }
            list = list.child(pending_row);
        }

        if fives.is_empty() {
            list = list.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(18.))
                    .child(muted_text("还没有五星记录，先抽几发再来看看吧。", p)),
            );
            body = body.child(list);
            return body.into_any_element();
        }

        for (block_index, item) in fives.iter().take(MAX_BAR_ROWS).enumerate() {
            list = list.child(self.render_bar_row(
                item,
                kind,
                &cycle_fours[block_index],
                idx,
                block_index,
                p,
            ));
        }
        if total_records > MAX_BAR_ROWS {
            list = list.child(muted_text(
                format!(
                    "仅显示最近 {} 条五星记录，共 {} 条。",
                    MAX_BAR_ROWS, total_records
                ),
                p,
            ));
        }
        body = body.child(list);
        body.into_any_element()
    }

    /// 按需解码内置头像并缓存；缺少图标时返回 None，由调用方回退到文字瓦片。
    fn item_icon(&self, icon: &str) -> Option<Arc<RenderImage>> {
        if icon.is_empty() {
            return None;
        }
        {
            let cache = self.gacha.icon_cache.borrow();
            if let Some(cached) = cache.get(icon) {
                return cached.clone();
            }
        }
        let decoded = icon_data::embedded_icon(icon).and_then(|bytes| {
            let mut rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
            // GPUI 的 RenderImage 使用 BGRA 字节序，直接传 RGBA 会导致角色 / 武器图标红蓝通道互换。
            for pixel in rgba.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            Some(Arc::new(RenderImage::new([image::Frame::new(rgba)])))
        });
        self.gacha
            .icon_cache
            .borrow_mut()
            .insert(icon.to_owned(), decoded.clone());
        decoded
    }

    fn render_summary_item_grid(&self, summary: &WishSummary, p: Palette) -> AnyElement {
        let mut grid = h_flex().w_full().flex_wrap().gap(px(5.)).pt(px(2.));
        if summary.summaries.is_empty() {
            grid = grid.child(muted_text("该卡池暂无五星记录", p));
        } else {
            for item in &summary.summaries {
                grid = grid.child(self.render_summary_item_cell(item, summary.guarantee_orange, p));
            }
        }
        grid.into_any_element()
    }

    fn render_summary_item_cell(
        &self,
        item: &SummaryItem,
        guarantee: i32,
        p: Palette,
    ) -> AnyElement {
        let pulls = item.last_pull;
        let tone = if pulls >= guarantee - 10 {
            p.danger
        } else if pulls as f32 >= guarantee as f32 * 0.82 {
            p.orange
        } else if pulls as f32 >= guarantee as f32 * 0.62 {
            p.accent2
        } else {
            p.green
        };

        v_flex()
            .w(px(44.))
            .items_center()
            .gap(px(3.))
            .child(self.render_item_tile(&item.name, &item.icon, item.quality, 42., p))
            .child(
                div()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(6.))
                    .bg(with_alpha(tone, 0.14))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tone)
                    .child(format!("{}", pulls)),
            )
            .into_any_element()
    }

    fn render_item_tile(
        &self,
        name: &str,
        icon_name: &str,
        quality: u8,
        size: f32,
        _p: Palette,
    ) -> AnyElement {
        let five = quality >= 5;
        let (c1, c2, border) = if five {
            (rgb(0xB37933), rgb(0xE9BF79), rgb(0xF3D39B))
        } else {
            (rgb(0x6A4AB0), rgb(0xA57BE4), rgb(0xC7ADF0))
        };

        let mut tile = v_flex()
            .relative()
            .size(px(size))
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(size * 0.24))
            .bg(gradient(145., c1, c2))
            .border_1()
            .border_color(border)
            .overflow_hidden();

        if let Some(image) = self.item_icon(icon_name) {
            tile = tile.child(img(ImageSource::Render(image)).size_full().object_fit(
                if icon_name.starts_with("UI_AvatarIcon_") {
                    ObjectFit::Cover
                } else {
                    ObjectFit::Contain
                },
            ));
        } else {
            // 极少数未收录图标时回退到名称字标，避免出现空白格子。
            let short: String = name.chars().take(2).collect();
            let count = short.chars().count();
            let font_size = if count > 1 { size * 0.27 } else { size * 0.42 };
            tile = tile
                .child(
                    div()
                        .text_size(px(font_size))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child(short),
                )
                .child(div().absolute().top(px(1.5)).right(px(2.5)).child(icon(
                    IconName::Star,
                    size * 0.2,
                    rgba(0xFFFFFFD9),
                )));
        }
        tile.into_any_element()
    }

    fn render_bar_row(
        &self,
        item: &SummaryItem,
        kind: PoolKind,
        four_groups: &[(&SummaryItem, i32)],
        pool_index: usize,
        row_index: usize,
        p: Palette,
    ) -> AnyElement {
        let pulls = item.last_pull;
        let tier = luck_tier(pulls, kind.guarantee());
        let (c1, c2, badge) = (tier.c1, tier.c2, tier.badge);
        let ratio = (pulls as f32 / kind.guarantee() as f32).clamp(0.08, 1.0);
        let show_wai = kind.is_event() && !item.is_up;
        let tooltip_text: SharedString = format!(
            "{} · 抽取时间 {}",
            item.name,
            local_time(item.time, "%Y-%m-%d %H:%M:%S")
        )
        .into();

        let bar = h_flex()
            .h_full()
            .w(relative(ratio))
            .min_w(px(54.))
            .items_center()
            .gap(px(5.))
            .pl(px(9.))
            .pr(px(5.))
            .rounded(px(6.))
            .bg(gradient(100., c1, c2))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xFFFFFF))
                    .child(format!("{} 抽", pulls)),
            )
            .when_some(badge, |el, badge| {
                el.child(
                    div()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(rgb(0xFFFFFF))
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c1)
                        .child(badge),
                )
            });

        let wai_slot = h_flex()
            .size(px(22.))
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .when(show_wai, |el| {
                el.rounded(px(999.))
                    .border_1()
                    .border_color(rgb(WAI_RED))
                    .bg(with_alpha(rgb(WAI_RED), 0.10))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(WAI_RED))
                            .child("歪"),
                    )
            });

        let mut block = v_flex().w_full().gap(px(3.)).child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(7.))
                .child(
                    h_flex()
                        .id(("bar-avatar-tooltip", pool_index * 1000 + row_index))
                        .flex_shrink_0()
                        .child(self.render_item_tile(&item.name, &item.icon, item.quality, 34., p))
                        .tooltip(move |window, cx| {
                            Tooltip::new(tooltip_text.clone()).build(window, cx)
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(28.))
                        .rounded(px(7.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .overflow_hidden()
                        .child(bar),
                )
                .when(kind.is_event(), |el| el.child(wai_slot)),
        );

        if !four_groups.is_empty() {
            let mut fours_row = h_flex()
                .w_full()
                .items_center()
                .gap(px(5.))
                .flex_wrap()
                .pl(px(41.));
            for (four, count) in four_groups {
                fours_row = fours_row.child(self.render_four_star_chip(four, *count, p));
            }
            block = block.child(fours_row);
        }
        block.into_any_element()
    }

    /// 四星以紧凑图标 + 数量角标展示在所属五星周期下方，不再单独占用一整行。
    fn render_four_star_chip(&self, item: &SummaryItem, count: i32, p: Palette) -> AnyElement {
        h_flex()
            .relative()
            .size(px(24.))
            .flex_shrink_0()
            .child(self.render_item_tile(&item.name, &item.icon, item.quality, 24., p))
            .child(
                h_flex()
                    .absolute()
                    .top(px(-2.5))
                    .right(px(-2.5))
                    .min_w(px(13.))
                    .h(px(13.))
                    .px(px(2.5))
                    .items_center()
                    .justify_center()
                    .rounded(px(4.5))
                    .bg(rgb(0x2A2F3A))
                    .text_size(px(8.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xFFFFFF))
                    .child(format!("{count}")),
            )
            .into_any_element()
    }
}

fn render_pool_headline(summary: &WishSummary, p: Palette) -> AnyElement {
    let period = summary.period();
    v_flex()
        .w_full()
        .gap(px(6.))
        .child(
            h_flex()
                .w_full()
                .items_end()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(px(30.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(format!("{}", summary.total)),
                )
                .child(
                    div()
                        .pb(px(5.))
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child("抽"),
                )
                .child(div().flex_1())
                .when(!summary.has_data(), |el| {
                    el.child(chip("暂无记录", p.chip_bg, p.muted))
                }),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(6.))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(110.))
                        .items_center()
                        .justify_between()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(p.orange_soft)
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child("距上个五星"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.orange)
                                .child(format!("{}", summary.last_orange)),
                        ),
                )
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(110.))
                        .items_center()
                        .justify_between()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(with_alpha(p.purple, 0.14))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child("距上个四星"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.purple)
                                .child(format!("{}", summary.last_purple)),
                        ),
                ),
        )
        .when(!period.is_empty(), |el| {
            el.child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(period),
            )
        })
        .into_any_element()
}

fn render_empty_pool(p: Palette) -> AnyElement {
    h_flex()
        .w_full()
        .justify_center()
        .py(px(20.))
        .child(muted_text("暂无记录，刷新或导入后来这里看看。", p))
        .into_any_element()
}

fn render_stats_panel(kind: PoolKind, summary: &WishSummary, p: Palette) -> AnyElement {
    let avg_orange = if summary.avg_orange > 0.0 {
        format!("{:.2} 抽", summary.avg_orange)
    } else {
        "—".to_owned()
    };
    let avg_up = if kind.is_event() {
        if summary.avg_up_orange > 0.0 {
            format!("{:.2} 抽", summary.avg_up_orange)
        } else {
            "—".to_owned()
        }
    } else if summary.avg_purple > 0.0 {
        format!("{:.2} 抽", summary.avg_purple)
    } else {
        "—".to_owned()
    };
    let max_text = if summary.max_orange > 0 {
        format!("{} 抽", summary.max_orange)
    } else {
        "—".to_owned()
    };
    let min_text = if summary.min_orange > 0 {
        format!("{} 抽", summary.min_orange)
    } else {
        "—".to_owned()
    };
    let avg_up_label = if kind.is_event() {
        "UP 平均抽数"
    } else {
        "四星平均抽数"
    };

    h_flex()
        .w_full()
        .items_start()
        .gap(px(6.))
        .child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .gap(px(6.))
                .child(render_stat_cell("五星平均抽数", avg_orange, p.text, p))
                .child(render_stat_cell(avg_up_label, avg_up, p.text, p)),
        )
        .child(
            v_flex()
                .w(px(108.))
                .flex_shrink_0()
                .gap(px(6.))
                .child(render_stat_cell("最非", max_text, p.orange, p))
                .child(render_stat_cell("最欧", min_text, p.green, p)),
        )
        .into_any_element()
}

fn render_stat_cell(
    label: impl Into<SharedString>,
    value: String,
    value_color: Rgba,
    p: Palette,
) -> AnyElement {
    v_flex()
        .gap(px(2.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.faint)
                .child(label.into()),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(value_color)
                .child(value),
        )
        .into_any_element()
}

fn render_ratio_panel(summary: &WishSummary, p: Palette) -> AnyElement {
    let pct = |value: i32| {
        if summary.total > 0 {
            value as f32 / summary.total as f32
        } else {
            0.0
        }
    };

    let bars = h_flex()
        .w_full()
        .h(px(14.))
        .rounded(px(999.))
        .overflow_hidden()
        .bg(p.card_alt)
        .when(summary.orange > 0, |el| {
            el.child(div().h_full().w(relative(pct(summary.orange))).bg(p.orange))
        })
        .when(summary.purple > 0, |el| {
            el.child(div().h_full().w(relative(pct(summary.purple))).bg(p.purple))
        })
        .when(summary.blue > 0, |el| {
            el.child(div().h_full().w(relative(pct(summary.blue))).bg(p.blue))
        });

    let legend_cell = |label: &'static str, count: i32, percent: f32, color: Rgba| -> AnyElement {
        v_flex()
            .flex_1()
            .min_w(px(78.))
            .gap(px(3.))
            .p(px(9.))
            .rounded(px(10.))
            .bg(p.card_alt)
            .border_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(5.))
                    .child(div().size(px(6.)).rounded(px(999.)).bg(color))
                    .child(div().text_size(px(11.)).text_color(p.muted).child(label)),
            )
            .child(
                h_flex()
                    .items_end()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child(format!("{}", count)),
                    )
                    .child(
                        div()
                            .pb(px(2.))
                            .text_size(px(11.))
                            .text_color(color)
                            .child(format!("{:.1}%", percent * 100.0)),
                    ),
            )
            .into_any_element()
    };

    v_flex()
        .w_full()
        .gap(px(8.))
        .child(bars)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(6.))
                .flex_wrap()
                .child(legend_cell(
                    "五星",
                    summary.orange,
                    summary.orange_percent as f32,
                    p.orange,
                ))
                .child(legend_cell(
                    "四星",
                    summary.purple,
                    summary.purple_percent as f32,
                    p.purple,
                ))
                .child(legend_cell(
                    "三星",
                    summary.blue,
                    summary.blue_percent as f32,
                    p.blue,
                )),
        )
        .child(muted_text(
            format!(
                "共 {} 抽 · 综合出金率 {:.2}%",
                summary.total,
                summary.orange_percent * 100.0
            ),
            p,
        ))
        .into_any_element()
}
