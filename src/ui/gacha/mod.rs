use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::gacha::db::Database;
use crate::gacha::stats::{self, Statistics, WishSummary};
use crate::paths;

use super::theme::{gradient, Palette};
use super::widgets::*;
use super::{AppView, Page};

mod actions;
mod history;
mod icon_data;
mod items;
mod overview;
mod records;

pub(super) const RECORD_PAGE_SIZE: usize = 100;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum GachaTab {
    Overview,
    History,
    Items,
    Records,
}

/// 单个卡池卡片的展示方式：经典网格 / 柱状图。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PoolCardView {
    Grid,
    Bars,
}

/// 经典网格内的「统计 / 比例」子视图。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PoolStatMode {
    Stats,
    Ratio,
}

/// 总览中固定展示的五个卡池，顺序与卡片布局一致。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PoolKind {
    Avatar,
    Weapon,
    Standard,
    Chronicled,
    Novice,
}

impl PoolKind {
    pub(super) const ALL: [PoolKind; 5] = [
        PoolKind::Avatar,
        PoolKind::Weapon,
        PoolKind::Standard,
        PoolKind::Chronicled,
        PoolKind::Novice,
    ];

    pub(super) const MAIN: [PoolKind; 3] = [PoolKind::Avatar, PoolKind::Weapon, PoolKind::Standard];

    pub(super) fn index(self) -> usize {
        match self {
            PoolKind::Avatar => 0,
            PoolKind::Weapon => 1,
            PoolKind::Standard => 2,
            PoolKind::Chronicled => 3,
            PoolKind::Novice => 4,
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            PoolKind::Avatar => "角色活动",
            PoolKind::Weapon => "神铸赋形",
            PoolKind::Standard => "奔行世间",
            PoolKind::Chronicled => "集录祈愿",
            PoolKind::Novice => "新手祈愿",
        }
    }

    pub(super) fn guarantee(self) -> i32 {
        match self {
            PoolKind::Weapon => 80,
            _ => 90,
        }
    }

    pub(super) fn is_event(self) -> bool {
        matches!(
            self,
            PoolKind::Avatar | PoolKind::Weapon | PoolKind::Chronicled
        )
    }

    pub(super) fn summary(self, stats: &Statistics) -> &WishSummary {
        match self {
            PoolKind::Avatar => &stats.avatar,
            PoolKind::Weapon => &stats.weapon,
            PoolKind::Standard => &stats.standard,
            PoolKind::Chronicled => &stats.chronicled,
            PoolKind::Novice => &stats.novice,
        }
    }
}

#[derive(Clone)]
pub(super) struct GachaRecord {
    pub(super) name: String,
    pub(super) quality: u8,
    pub(super) is_avatar: bool,
    pub(super) pool_label: &'static str,
    pub(super) pool_type: i32,
    /// 该卡池内第几抽（最旧为 1）
    pub(super) index: i32,
    pub(super) time: chrono::DateTime<chrono::Utc>,
}

pub(super) struct GachaState {
    pub(super) tab: GachaTab,
    pub(super) archives: Vec<crate::gacha::db::Archive>,
    pub(super) selected_uid: Option<String>,
    pub(super) statistics: Statistics,
    pub(super) records: Vec<GachaRecord>,
    pub(super) record_pool: i32,
    pub(super) record_rarity: u8,
    pub(super) record_page: usize,
    pub(super) status: String,
    pub(super) refreshing: bool,
    pub(super) show_manual: bool,
    pub(super) show_account: bool,
    pub(super) aggressive: bool,
    pub(super) pool_views: [PoolCardView; 5],
    pub(super) pool_stat_modes: [PoolStatMode; 5],
    pub(super) pool_show_four: [bool; 5],
    /// 按需解码的内置角色 / 武器头像缓存（图标名 -> 已解码图片）
    pub(super) icon_cache:
        std::cell::RefCell<std::collections::HashMap<String, Option<std::sync::Arc<RenderImage>>>>,
    pub(super) manual_input: Entity<InputState>,
}

impl GachaState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let manual_input: Entity<InputState> = cx.new(|cx| {
            InputState::new(window, cx).placeholder("粘贴游戏内「祈愿历史记录」页面的链接")
        });
        Self {
            tab: GachaTab::Overview,
            archives: Vec::new(),
            selected_uid: None,
            statistics: Statistics::default(),
            records: Vec::new(),
            record_pool: 0,
            record_rarity: 0,
            record_page: 0,
            status: String::new(),
            refreshing: false,
            show_manual: false,
            show_account: false,
            aggressive: false,
            pool_views: [PoolCardView::Grid; 5],
            pool_stat_modes: [PoolStatMode::Stats; 5],
            pool_show_four: [false; 5],
            icon_cache: std::cell::RefCell::new(std::collections::HashMap::new()),
            manual_input,
        }
    }
}

impl GachaState {
    pub(super) fn filtered_record_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| self.record_pool == 0 || record.pool_type == self.record_pool)
            .filter(|record| self.record_rarity == 0 || record.quality == self.record_rarity)
            .count()
    }
}

fn build_records(
    metadata: &crate::gacha::metadata::Metadata,
    items: &[crate::gacha::db::GachaItem],
) -> Vec<GachaRecord> {
    use std::collections::HashMap;

    let mut pool_counts: HashMap<i32, i32> = HashMap::new();
    let mut records = Vec::with_capacity(items.len());
    for item in items {
        let Some(info) = metadata.item(item.item_id) else {
            continue;
        };
        let pool_type = crate::gacha::api::to_query_type(item.query_type);
        let pool_label = match pool_type {
            100 => "新手祈愿",
            200 => "常驻祈愿",
            301 => {
                if item.gacha_type == 400 {
                    "角色活动·二"
                } else {
                    "角色活动·一"
                }
            }
            302 => "武器活动祈愿",
            500 => "集录祈愿",
            _ => "其他祈愿",
        };
        let counter = pool_counts.entry(pool_type).or_insert(0);
        *counter += 1;
        records.push(GachaRecord {
            name: info.name.clone(),
            quality: info.quality,
            is_avatar: info.is_avatar,
            pool_label,
            pool_type,
            index: *counter,
            time: item.time,
        });
    }
    records
}

impl AppView {
    pub(super) fn reload_gacha(&mut self) {
        let metadata = self.metadata.clone();
        let result = (|| -> anyhow::Result<(
            Vec<crate::gacha::db::Archive>,
            Option<String>,
            Statistics,
            Vec<GachaRecord>,
        )> {
            let db = Database::open(&paths::database_path(&self.data_dir()))?;
            let archives = db.archives()?;
            let mut selected = self.gacha.selected_uid.clone();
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
            let (statistics, records) = if let Some(uid) = &selected {
                if let Some(archive) = archives.iter().find(|archive| &archive.uid == uid) {
                    let items = db.items(&archive.inner_id)?;
                    let statistics = stats::compute(&metadata, &items);
                    let records = build_records(&metadata, &items);
                    (statistics, records)
                } else {
                    (Statistics::default(), Vec::new())
                }
            } else {
                (Statistics::default(), Vec::new())
            };
            Ok((archives, selected, statistics, records))
        })();

        match result {
            Ok((archives, selected, statistics, records)) => {
                self.gacha.archives = archives;
                self.gacha.selected_uid = selected;
                self.gacha.statistics = statistics;
                self.gacha.records = records;
                let total_pages = self
                    .gacha
                    .filtered_record_count()
                    .div_ceil(RECORD_PAGE_SIZE);
                if self.gacha.record_page >= total_pages.max(1) {
                    self.gacha.record_page = total_pages.saturating_sub(1);
                }
            }
            Err(error) => {
                self.notice = format!("读取祈愿数据库失败: {error}");
            }
        }
    }

    fn select_archive(&mut self, uid: &str) {
        self.gacha.selected_uid = Some(uid.to_owned());
        let data_dir = self.data_dir();
        if let Ok(db) = Database::open(&paths::database_path(&data_dir)) {
            if let Ok(Some(archive)) = db.archive_by_uid(uid) {
                let _ = db.set_selected(&archive.inner_id);
            }
        }
        self.reload_gacha();
    }

    pub(super) fn enter_gacha(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Gacha;
        self.load_sign_info(cx);
    }

    pub(super) fn render_gacha(
        &self,
        view: &Entity<AppView>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                                .disabled(self.gacha.refreshing)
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
                                .disabled(self.gacha.refreshing || self.gacha.archives.is_empty())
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

        root = root.child(self.render_gacha_controls(view, p));
        if self.gacha.show_account {
            root = root.child(self.render_gacha_account_card(view, p));
        }

        if self.gacha.archives.is_empty() {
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
                            .child(step(
                                "1",
                                "登录米游社账号并选择角色后，点击「米游社刷新」。",
                                p,
                            ))
                            .child(step(
                                "2",
                                "在游戏内打开一次「祈愿历史记录」页面，然后点击「从游戏内刷新」。",
                                p,
                            ))
                            .child(step(
                                "3",
                                "也可以复制祈愿历史记录页面的链接，使用「手动链接」。",
                                p,
                            ))
                            .child(step("4", "或者导入其他工具导出的祈愿记录文件。", p)),
                    )
                    .child(
                        h_flex().gap(px(8.)).pt(px(4.)).child(
                            Button::new("empty-import")
                                .label("导入记录文件")
                                .icon(IconName::Download)
                                .primary()
                                .disabled(self.gacha.refreshing)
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

        let tab =
            |label: &'static str, target: GachaTab, active: bool, id: &'static str| -> AnyElement {
                let view = view.clone();
                v_flex()
                    .id(id)
                    .cursor_pointer()
                    .gap(px(0.))
                    .rounded(px(8.))
                    .hover(move |style| style.bg(p.card_hover))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(12.))
                            .py(px(9.))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .when(active, |el| {
                                        el.font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent_bright)
                                    })
                                    .when(!active, |el| el.text_color(p.muted))
                                    .child(label),
                            ),
                    )
                    .child(div().w_full().h(px(2.5)).rounded(px(999.)).bg(if active {
                        p.accent
                    } else {
                        rgba(0x00000000)
                    }))
                    .on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.gacha.tab = target;
                            cx.notify();
                        });
                    })
                    .into_any_element()
            };
        let total_pulls = self.gacha.statistics.total_pulls;
        let total_orange = self.gacha.statistics.total_orange;
        root = root.child(
            v_flex()
                .w_full()
                .gap(px(0.))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(2.))
                        .child(tab(
                            "总览",
                            GachaTab::Overview,
                            self.gacha.tab == GachaTab::Overview,
                            "gacha-tab-overview",
                        ))
                        .child(tab(
                            "历史卡池",
                            GachaTab::History,
                            self.gacha.tab == GachaTab::History,
                            "gacha-tab-history",
                        ))
                        .child(tab(
                            "物品统计",
                            GachaTab::Items,
                            self.gacha.tab == GachaTab::Items,
                            "gacha-tab-items",
                        ))
                        .child(tab(
                            "全部记录",
                            GachaTab::Records,
                            self.gacha.tab == GachaTab::Records,
                            "gacha-tab-records",
                        ))
                        .child(div().flex_1())
                        .child(chip(
                            format!("共 {total_pulls} 抽 · {total_orange} 个五星"),
                            p.chip_bg,
                            p.muted,
                        )),
                )
                .child(div().w_full().h(px(1.)).bg(p.border)),
        );

        let tab_content = match self.gacha.tab {
            GachaTab::Overview => self.render_gacha_overview(view, p),
            GachaTab::History => self.render_gacha_history(p),
            GachaTab::Items => self.render_gacha_items(p),
            GachaTab::Records => self.render_gacha_records(view, p),
        };
        root = root.child(animate_enter(
            v_flex().w_full().relative().child(tab_content),
            ("gacha-tab-content", self.gacha.tab as usize),
            8.0,
            200,
        ));

        let _ = cx;
        root.into_any_element()
    }
}
