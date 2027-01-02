use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::hoyolab::{self, DailyNote};
use crate::redeem::{self, RedeemCode};
use crate::ui::theme::{gradient, Palette};
use crate::ui::widgets::*;
use crate::ui::{AppView, Page};
use crate::win::baike::{ActivityItem, BaikeDaily, BirthdayInfo, MaterialGroup, MaterialItem};

const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const REDEEM_REFRESH_INTERVAL: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(super) struct DailyNoteState {
    pub(super) note: Option<DailyNote>,
    pub(super) key: String,
    pub(super) status: String,
    pub(super) busy: bool,
    pub(super) epoch: u64,
    pub(super) last_attempt: Option<Instant>,
    pub(super) last_success: Option<Instant>,
    /// 原神百科抓取的今日素材、生日与近期活动
    pub(super) extras: Option<BaikeDaily>,
    pub(super) extras_busy: bool,
    pub(super) extras_epoch: u64,
    /// 最近一次尝试抓取百科的本地日期，同一天只自动抓取一次
    pub(super) extras_attempt_day: String,
    /// 兑换码列表与状态
    pub(super) redeem_codes: Vec<RedeemCode>,
    pub(super) redeem_busy: bool,
    pub(super) redeem_status: String,
    pub(super) redeem_oversea: bool,
    pub(super) redeem_last_attempt: Option<Instant>,
    pub(super) redeem_copied: String,
}

impl AppView {
    pub(super) fn enter_daily_note(&mut self, cx: &mut Context<Self>) {
        self.page = Page::DailyNote;
        self.load_daily_note(cx);
        self.load_daily_extras(cx, false);
        self.load_redeem_codes(cx, false);
    }

    /// 顶部「立即刷新」：同时刷新实时便笺、百科数据与兑换码。
    pub(super) fn refresh_daily_page(&mut self, cx: &mut Context<Self>) {
        self.load_daily_note(cx);
        self.load_daily_extras(cx, true);
        self.load_redeem_codes(cx, true);
    }

    /// 定时器调用：仅在便笺页时按天刷新百科、按 5 分钟节流刷新兑换码。
    pub(super) fn auto_refresh_daily_extras(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::DailyNote {
            return;
        }
        self.load_daily_extras(cx, false);
        if self.config.daily_note_auto_refresh {
            self.load_redeem_codes(cx, false);
        }
    }

    /// 切换账号/角色或退出登录后，清空旧便笺并在当前位于便笺页时重新获取。
    pub(super) fn reset_daily_note_for_selection(&mut self, cx: &mut Context<Self>) {
        self.daily_note.epoch += 1;
        self.daily_note.note = None;
        self.daily_note.key.clear();
        self.daily_note.status.clear();
        self.daily_note.busy = false;
        self.daily_note.last_attempt = None;
        self.daily_note.last_success = None;
        if self.page == Page::DailyNote {
            self.load_daily_note(cx);
        }
    }

    pub(super) fn load_daily_note(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.config.selected_user().cloned() else {
            self.daily_note.note = None;
            self.daily_note.key.clear();
            self.daily_note.status = "请先登录米游社账号".to_owned();
            self.daily_note.busy = false;
            cx.notify();
            return;
        };
        let Some(role) = self.config.selected_role().cloned() else {
            self.daily_note.note = None;
            self.daily_note.key.clear();
            self.daily_note.status = "所选米游社账号下没有可用的原神角色".to_owned();
            self.daily_note.busy = false;
            cx.notify();
            return;
        };
        let key = format!("{}:{}:{}", user.mid, role.game_uid, role.region);
        if role.is_oversea() {
            self.daily_note.note = None;
            self.daily_note.key = key;
            self.daily_note.status = "暂不支持国际服实时便笺".to_owned();
            self.daily_note.busy = false;
            cx.notify();
            return;
        }
        if self.daily_note.busy && self.daily_note.key == key {
            return;
        }

        self.daily_note.epoch += 1;
        let epoch = self.daily_note.epoch;
        self.daily_note.key = key.clone();
        self.daily_note.busy = true;
        self.daily_note.status = "正在获取实时便笺信息…".to_owned();
        self.daily_note.last_attempt = Some(Instant::now());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let bg_user = user.clone();
            let bg_role = role.clone();
            let result = cx
                .background_spawn(async move {
                    let token = hoyolab::ensure_cookie_token(&bg_user)?;
                    let mut signed_user = bg_user.clone();
                    signed_user.cookie_token = token.clone();
                    let note = hoyolab::fetch_daily_note(&signed_user, &bg_role)?;
                    Ok::<(String, DailyNote), anyhow::Error>((token, note))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.daily_note.epoch != epoch || this.daily_note.key != key {
                    return;
                }
                this.daily_note.busy = false;
                match result {
                    Ok((token, note)) => {
                        if let Some(stored) = this
                            .config
                            .users
                            .iter_mut()
                            .find(|item| item.mid == user.mid)
                        {
                            if !token.is_empty() && stored.cookie_token != token {
                                stored.cookie_token = token;
                                this.save_config();
                            }
                        }
                        this.daily_note.note = Some(note);
                        this.daily_note.status.clear();
                        this.daily_note.last_success = Some(Instant::now());
                    }
                    Err(error) => {
                        this.daily_note.status = format!("获取实时便笺失败: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn daily_note_auto_refresh_due(&self) -> bool {
        if !self.config.daily_note_auto_refresh || self.daily_note.busy {
            return false;
        }
        match self.daily_note.last_attempt {
            Some(last) => last.elapsed() >= AUTO_REFRESH_INTERVAL,
            None => true,
        }
    }

    /// 通过隐藏的 WebView2 抓取原神百科的今日素材/生日与近期活动。
    /// 同一天只自动抓取一次，并优先读取本地当天缓存；手动「立即刷新」会强制重新抓取并更新缓存。
    pub(super) fn load_daily_extras(&mut self, cx: &mut Context<Self>, force: bool) {
        if self.daily_note.extras_busy {
            return;
        }
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if !force && self.daily_note.extras_attempt_day == today {
            return;
        }
        let data_dir = self.data_dir();
        if !force {
            if let Some(cached) = crate::win::baike::load_cached_daily(&data_dir, &today) {
                self.daily_note.extras = Some(cached);
                self.daily_note.extras_attempt_day = today;
                self.daily_note.extras_busy = false;
                cx.notify();
                return;
            }
        }
        self.daily_note.extras_epoch += 1;
        let epoch = self.daily_note.extras_epoch;
        self.daily_note.extras_busy = true;
        self.daily_note.extras_attempt_day = today.clone();
        cx.notify();

        let dir = data_dir.join("WebView2Scraper");
        let cache_day = today;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let result = crate::win::baike::fetch_daily(&dir);
                    let _ = crate::win::baike::save_cached_daily(&data_dir, &cache_day, &result);
                    result
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.daily_note.extras_epoch != epoch {
                    return;
                }
                this.daily_note.extras_busy = false;
                this.daily_note.extras = Some(result);
                cx.notify();
            });
        })
        .detach();
    }

    /// 拉取兑换码（国服 / 国际服数据源不同），默认 5 分钟内不重复请求。
    pub(super) fn load_redeem_codes(&mut self, cx: &mut Context<Self>, force: bool) {
        if self.daily_note.redeem_busy {
            return;
        }
        let oversea = self.is_oversea_game();
        let region_changed =
            self.daily_note.redeem_last_attempt.is_some() && oversea != self.daily_note.redeem_oversea;
        if !force && !region_changed {
            if let Some(last) = self.daily_note.redeem_last_attempt {
                if last.elapsed() < REDEEM_REFRESH_INTERVAL {
                    return;
                }
            }
        }
        self.daily_note.redeem_busy = true;
        self.daily_note.redeem_oversea = oversea;
        self.daily_note.redeem_last_attempt = Some(Instant::now());
        if self.daily_note.redeem_codes.is_empty() {
            self.daily_note.redeem_status = "正在获取兑换码…".to_owned();
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { redeem::fetch(oversea) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.daily_note.redeem_busy = false;
                match result {
                    Ok(codes) => {
                        this.daily_note.redeem_codes = codes.clone();
                        this.daily_note.redeem_status.clear();
                        this.apply_redeem_codes(&codes);
                    }
                    Err(error) => {
                        this.daily_note.redeem_status = format!("获取兑换码失败: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn is_oversea_game(&self) -> bool {
        let path = self.config.game_path.trim();
        if !path.is_empty() {
            let path = std::path::Path::new(path);
            let dir = if path.is_file() {
                path.parent().unwrap_or(path)
            } else {
                path
            };
            return dir.join("GenshinImpact.exe").is_file();
        }
        self.config
            .selected_role()
            .map(|role| role.is_oversea())
            .unwrap_or(false)
    }

    pub(super) fn render_daily_note(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
        let view_refresh = view.clone();
        let refreshing = self.daily_note.busy
            || self.daily_note.extras_busy
            || self.daily_note.redeem_busy;
        let mut root = v_flex()
            .id("daily-note-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(24.))
            .gap(px(16.))
            .child(page_header(
                "实时便笺",
                "实时便笺",
                "查看当前角色的树脂、每日委托、探索派遣与洞天状态，以及今日素材、生日、近期活动与兑换码",
                p,
                Some(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            Button::new("daily-note-refresh")
                                .label(if refreshing {
                                    "刷新中…"
                                } else {
                                    "立即刷新"
                                })
                                .icon(IconName::RefreshCw)
                                .primary()
                                .disabled(refreshing)
                                .on_click(move |_, _, cx| {
                                    view_refresh
                                        .update(cx, |this, cx| this.refresh_daily_page(cx));
                                }),
                        )
                        .into_any_element(),
                ),
            ));

        root = root.child(self.render_account_quick_strip(view, p));
        root = root.child(
            card(p).gap(px(8.)).child(config_switch(
                "daily-note-auto-refresh",
                "自动刷新",
                "停留在本页面时每 5 分钟自动刷新实时便笺与兑换码",
                self.config.daily_note_auto_refresh,
                view,
                |config| &mut config.daily_note_auto_refresh,
                p,
            )),
        );

        match (
            self.config.selected_user().cloned(),
            self.config.selected_role().cloned(),
        ) {
            (None, _) => {
                root = root.child(
                    card(p)
                        .items_center()
                        .gap(px(8.))
                        .py(px(24.))
                        .child(icon_tile(
                            IconName::Clock,
                            p.accent_soft,
                            p.accent_bright,
                            42.,
                        ))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("请先登录米游社账号"),
                        )
                        .child(muted_text(
                            "在上方登录账号并选择角色后即可查看实时便笺。",
                            p,
                        )),
                );
            }
            (Some(_), None) => {
                root = root.child(
                    card(p).child(muted_text("所选米游社账号下没有可用的原神角色。", p)),
                );
            }
            (Some(user), Some(role)) => {
                let key = format!("{}:{}:{}", user.mid, role.game_uid, role.region);
                let note = self
                    .daily_note
                    .note
                    .as_ref()
                    .filter(|_| self.daily_note.key == key);

                let mut status_parts = Vec::new();
                status_parts.push(format!(
                    "当前角色：{}（UID {}）",
                    if role.nickname.is_empty() {
                        "未命名"
                    } else {
                        role.nickname.as_str()
                    },
                    role.game_uid
                ));
                if let Some(last) = self.daily_note.last_success {
                    let elapsed = last.elapsed().as_secs();
                    let text = if elapsed < 60 {
                        format!("{elapsed} 秒前")
                    } else if elapsed < 3600 {
                        format!("{} 分钟前", elapsed / 60)
                    } else {
                        format!("{} 小时前", elapsed / 3600)
                    };
                    status_parts.push(format!("上次刷新：{text}"));
                }
                let mut info_card = v_flex()
                    .w_full()
                    .gap(px(4.))
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(7.))
                            .child(icon(IconName::Info, 14., p.accent_bright))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(status_parts.join(" · ")),
                            ),
                    );
                if !self.daily_note.status.is_empty() {
                    info_card = info_card.child(
                        div()
                            .text_size(px(12.))
                            .text_color(if self.daily_note.busy {
                                p.muted
                            } else {
                                p.danger
                            })
                            .child(self.daily_note.status.clone()),
                    );
                }
                root = root.child(info_card);

                if let Some(note) = note {
                    root = root.child(render_daily_note_content(note, p));
                } else if !self.daily_note.busy && !role.is_oversea() {
                    root = root.child(card(p).child(muted_text(
                        "还没有实时便笺数据，点击右上角「立即刷新」获取。",
                        p,
                    )));
                }
            }
        }

        root = root.child(self.render_daily_extras(view, p));
        root.into_any_element()
    }

    fn render_daily_extras(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        v_flex()
            .w_full()
            .gap(px(14.))
            .child(self.render_materials_card(p))
            .child(self.render_activities_card(p))
            .child(self.render_redeem_card(view, p))
            .into_any_element()
    }

    fn render_materials_card(&self, p: Palette) -> AnyElement {
        let mut header_right = h_flex().items_center().gap(px(8.));
        let mut body = v_flex().w_full().gap(px(12.));
        match &self.daily_note.extras {
            None => {
                body = body.child(material_placeholder(
                    if self.daily_note.extras_busy {
                        "正在加载今日素材与生日…"
                    } else {
                        "尚未加载今日素材，点击右上角「立即刷新」获取。"
                    },
                    p,
                ));
            }
            Some(extras) => {
                header_right = header_right.child(birthday_badge(extras.birthday.as_ref(), p));
                if !extras.date.is_empty() {
                    header_right = header_right.child(chip(
                        extras.date.clone(),
                        p.chip_bg,
                        p.accent_bright,
                    ));
                }
                if let Some(error) = &extras.materials_error {
                    body = body.child(material_error_box(
                        format!("今日素材加载失败: {error}"),
                        p,
                    ));
                } else if extras.groups.is_empty() {
                    body = body.child(material_placeholder("暂无今日素材数据", p));
                } else {
                    let mut rows = v_flex().w_full().gap(px(12.));
                    for chunk in extras.groups.chunks(2) {
                        let mut row = h_flex().w_full().items_start().gap(px(12.));
                        for group in chunk {
                            row = row.child(material_category_panel(group, p));
                        }
                        rows = rows.child(row);
                    }
                    body = body.child(rows);
                }
            }
        }
        let header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon_tile(
                        IconName::CalendarDays,
                        p.accent_soft,
                        p.accent_bright,
                        30.,
                    ))
                    .child(title("今日素材", p)),
            )
            .child(header_right);
        card(p).child(header).child(body).into_any_element()
    }

    fn render_activities_card(&self, p: Palette) -> AnyElement {
        let mut count_text = String::new();
        let mut body = v_flex().w_full().gap(px(8.));
        match &self.daily_note.extras {
            None => {
                body = body.child(muted_text(
                    if self.daily_note.extras_busy {
                        "正在加载近期活动…"
                    } else {
                        "尚未加载近期活动，点击右上角「立即刷新」获取。"
                    },
                    p,
                ));
            }
            Some(extras) => {
                if extras.activities_error.is_none() && !extras.activities.is_empty() {
                    count_text = format!("{} 个", extras.activities.len());
                }
                if let Some(error) = &extras.activities_error {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.danger)
                            .child(format!("近期活动加载失败: {error}")),
                    );
                } else if extras.activities.is_empty() {
                    body = body.child(muted_text("暂无活动信息", p));
                } else {
                    for activity in &extras.activities {
                        body = body.child(activity_row(activity, p));
                    }
                }
            }
        }
        card(p)
            .child(detail_header(
                IconName::Megaphone,
                "近期活动",
                count_text,
                p.accent2,
                p,
            ))
            .child(body)
            .into_any_element()
    }

    fn render_redeem_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let today = chrono::Local::now().date_naive();
        let active: Vec<&RedeemCode> = self
            .daily_note
            .redeem_codes
            .iter()
            .filter(|item| !redeem::is_expired(item, today))
            .collect();
        let region = if self.daily_note.redeem_oversea {
            "国际服"
        } else {
            "国服"
        };
        let header_value = if active.is_empty() {
            region.to_owned()
        } else {
            format!("{region} · {} 个", active.len())
        };

        let mut body = v_flex().w_full().gap(px(8.));
        if !self.daily_note.redeem_status.is_empty() {
            let color = if self.daily_note.redeem_busy {
                p.muted
            } else {
                p.danger
            };
            body = body.child(
                div()
                    .text_size(px(12.))
                    .text_color(color)
                    .child(self.daily_note.redeem_status.clone()),
            );
        }
        if active.is_empty() {
            if self.daily_note.redeem_status.is_empty() {
                body = body.child(muted_text("暂无有效兑换码", p));
            }
        } else {
            for (index, item) in active.iter().enumerate() {
                body = body.child(redeem_row(
                    item,
                    index,
                    view,
                    &self.daily_note.redeem_copied,
                    p,
                ));
            }
        }

        card(p)
            .child(detail_header(
                IconName::Ticket,
                "兑换码",
                header_value,
                p.orange,
                p,
            ))
            .child(body)
            .into_any_element()
    }
}

struct DomainBucket<'a> {
    domain: String,
    items: Vec<&'a MaterialItem>,
}

fn normalize_image_url(src: &str) -> Option<String> {
    let src = src.trim();
    if src.is_empty() {
        return None;
    }
    if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("data:") {
        Some(src.to_owned())
    } else if let Some(rest) = src.strip_prefix("//") {
        Some(format!("https://{rest}"))
    } else if src.starts_with('/') {
        Some(format!("https://baike.mihoyo.com{src}"))
    } else {
        Some(src.to_owned())
    }
}

fn material_placeholder(text: impl Into<SharedString>, p: Palette) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .py(px(12.))
        .child(icon(IconName::Sparkles, 15., p.faint))
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(text.into()),
        )
        .into_any_element()
}

fn material_error_box(text: String, p: Palette) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(p.chip_bg)
        .child(icon(IconName::CircleAlert, 14., p.danger))
        .child(div().text_size(px(12.)).text_color(p.danger).child(text))
        .into_any_element()
}

fn birthday_badge(birthday: Option<&BirthdayInfo>, p: Palette) -> AnyElement {
    let birthday = birthday.filter(|birthday| !birthday.name.is_empty());
    match birthday {
        Some(birthday) => {
            let mut avatar = div()
                .relative()
                .size(px(20.))
                .flex_shrink_0()
                .rounded(px(999.))
                .bg(p.chip_bg)
                .overflow_hidden()
                .child(
                    h_flex()
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .size_full()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Cake, 11., p.pink)),
                );
            if let Some(src) = normalize_image_url(&birthday.img) {
                avatar = avatar.child(
                    img(ImageSource::from(src))
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                );
            }
            h_flex()
                .items_center()
                .gap(px(5.))
                .pl(px(4.))
                .pr(px(9.))
                .py(px(3.))
                .rounded(px(999.))
                .bg(p.chip_bg)
                .child(avatar)
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.pink)
                        .child(format!("今日生日 · {}", birthday.name)),
                )
                .into_any_element()
        }
        None => h_flex()
            .items_center()
            .gap(px(5.))
            .child(icon(IconName::Cake, 13., p.faint))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.faint)
                    .child("今日无角色生日"),
            )
            .into_any_element(),
    }
}

fn category_style(category: &str, p: Palette) -> (IconName, Rgba, Rgba) {
    if category.contains("武器") {
        (IconName::Swords, p.orange, p.orange_soft)
    } else if category.contains("天赋") || category.contains("角色") || category.contains("培养") {
        (IconName::Sparkles, p.accent_bright, p.accent_soft)
    } else {
        (IconName::Package, p.blue, p.chip_bg)
    }
}

fn group_materials_by_domain(group: &MaterialGroup) -> Vec<DomainBucket<'_>> {
    let mut buckets: Vec<DomainBucket> = Vec::new();
    for item in &group.items {
        let domain = if item.domain.trim().is_empty() {
            "其他".to_owned()
        } else {
            item.domain.trim().to_owned()
        };
        if let Some(bucket) = buckets.iter_mut().find(|bucket| bucket.domain == domain) {
            bucket.items.push(item);
        } else {
            buckets.push(DomainBucket {
                domain,
                items: vec![item],
            });
        }
    }
    buckets.sort_by(|left, right| {
        right
            .items
            .len()
            .cmp(&left.items.len())
            .then_with(|| left.domain.cmp(&right.domain))
    });
    buckets
}

fn material_category_panel(group: &MaterialGroup, p: Palette) -> AnyElement {
    let (icon_name, color, soft) = category_style(&group.category, p);
    let buckets = group_materials_by_domain(group);
    let unit = if group.category.contains("武器") {
        "件武器"
    } else if group.category.contains("天赋") || group.category.contains("角色") {
        "位角色"
    } else {
        "项"
    };
    let mut panel = v_flex()
        .flex_1()
        .min_w(px(0.))
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(14.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .child(icon_tile(icon_name, soft, color, 26.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(group.category.clone()),
                )
                .child(chip(
                    format!("{} {unit}", group.items.len()),
                    p.chip_bg,
                    p.muted,
                )),
        );
    let mut list = v_flex().w_full().gap(px(8.));
    for bucket in buckets {
        let mut pills = h_flex()
            .flex_1()
            .min_w(px(0.))
            .flex_wrap()
            .gap(px(6.));
        for item in bucket.items {
            pills = pills.child(material_item_pill(item, icon_name, color, p));
        }
        list = list.child(
            h_flex()
                .w_full()
                .items_start()
                .gap(px(8.))
                .child(
                    h_flex()
                        .w(px(92.))
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(5.))
                        .pt(px(4.))
                        .child(div().w(px(3.)).h(px(11.)).rounded(px(2.)).bg(color))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child(bucket.domain),
                        ),
                )
                .child(pills),
        );
    }
    panel = panel.child(list);
    panel.into_any_element()
}

fn material_avatar(
    item: &MaterialItem,
    fallback: IconName,
    accent: Rgba,
    size: f32,
    p: Palette,
) -> AnyElement {
    let mut tile = div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(999.))
        .bg(p.chip_bg)
        .overflow_hidden()
        .child(
            h_flex()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .items_center()
                .justify_center()
                .child(icon(fallback, size * 0.55, accent)),
        );
    if let Some(src) = normalize_image_url(&item.icon) {
        tile = tile.child(
            img(ImageSource::from(src))
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .object_fit(ObjectFit::Cover),
        );
    }
    tile.into_any_element()
}

fn material_item_pill(
    item: &MaterialItem,
    fallback: IconName,
    accent: Rgba,
    p: Palette,
) -> AnyElement {
    h_flex()
        .items_center()
        .gap(px(5.))
        .pl(px(3.))
        .pr(px(9.))
        .py(px(3.))
        .rounded(px(999.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .child(material_avatar(item, fallback, accent, 20., p))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text)
                .child(item.name.clone()),
        )
        .into_any_element()
}

fn activity_row(activity: &ActivityItem, p: Palette) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .child(
            v_flex()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(activity.title.clone()),
                )
                .when(!activity.subtitle.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.muted)
                            .child(activity.subtitle.clone()),
                    )
                }),
        )
        .when(!activity.time.is_empty(), |el| {
            el.child(chip(activity.time.clone(), p.chip_bg, p.orange))
        })
        .into_any_element()
}

fn redeem_row(
    item: &RedeemCode,
    index: usize,
    view: &Entity<AppView>,
    copied: &str,
    p: Palette,
) -> AnyElement {
    let today = chrono::Local::now().date_naive();
    let validity = redeem::remaining_text(item, today);
    let mut row = v_flex()
        .w_full()
        .gap(px(6.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(10.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border);

    let mut title_line = h_flex().items_center().gap(px(8.));
    title_line = title_line.child(
        div()
            .flex_1()
            .min_w(px(0.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text)
            .child(item.title.clone()),
    );
    if let Some(validity) = validity {
        title_line = title_line.child(chip(validity, p.chip_bg, p.orange));
    } else if !item.time.is_empty() {
        title_line = title_line.child(chip(item.time.clone(), p.chip_bg, p.muted));
    }
    row = row.child(title_line);

    let mut codes_row = h_flex().w_full().flex_wrap().gap(px(6.));
    for (code_index, code) in item.codes.iter().enumerate() {
        let is_copied = !copied.is_empty() && copied == *code;
        let code_value = code.clone();
        let view_copy = view.clone();
        codes_row = codes_row.child(
            h_flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .py(px(3.))
                .rounded(px(8.))
                .bg(p.chip_bg)
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent_bright)
                        .child(code.clone()),
                )
                .child(
                    Button::new(format!("redeem-copy-{index}-{code_index}"))
                        .label(if is_copied { "已复制" } else { "复制" })
                        .icon(IconName::Copy)
                        .ghost()
                        .compact()
                        .on_click(move |_, _, cx| {
                            let code_value = code_value.clone();
                            cx.write_to_clipboard(ClipboardItem::new_string(code_value.clone()));
                            view_copy.update(cx, |this, cx| {
                                this.daily_note.redeem_copied = code_value;
                                cx.notify();
                            });
                        }),
                ),
        );
    }
    row = row.child(codes_row);
    if !item.content.is_empty() {
        row = row.child(
            div()
                .text_size(px(11.))
                .text_color(p.faint)
                .child(item.content.clone()),
        );
    }
    row.into_any_element()
}

fn render_daily_note_content(note: &DailyNote, p: Palette) -> AnyElement {
    let resin_sub = if note.resin_recovery_time <= 0 || note.current_resin >= note.max_resin {
        "已完全恢复".to_owned()
    } else {
        format!("还需 {}", format_remaining(note.resin_recovery_time))
    };
    let task_sub = if note.total_task_num <= 0 {
        "暂无数据".to_owned()
    } else if note.finished_task_num >= note.total_task_num {
        if note.is_extra_task_reward_received {
            "奖励已领取".to_owned()
        } else {
            "奖励未领取".to_owned()
        }
    } else {
        "进行中".to_owned()
    };
    let expedition_sub = format!(
        "{} / {}",
        note.current_expedition_num, note.max_expedition_num
    );
    let home_sub = if note.max_home_coin == 0 {
        "尚未解锁洞天".to_owned()
    } else if note.current_home_coin >= note.max_home_coin {
        "已达存储上限".to_owned()
    } else {
        format!("还需 {}", format_remaining(note.home_coin_recovery_time))
    };

    let tiles = h_flex()
        .w_full()
        .gap(px(12.))
        .flex_wrap()
        .child(note_tile(
            IconName::Gem,
            "原粹树脂",
            format!("{}/{}", note.current_resin, note.max_resin),
            resin_sub,
            p.orange,
            p,
        ))
        .child(note_tile(
            IconName::CircleCheck,
            "每日委托",
            format!("{}/{}", note.finished_task_num, note.total_task_num),
            task_sub,
            p.green,
            p,
        ))
        .child(note_tile(
            IconName::Rocket,
            "探索派遣",
            expedition_sub.clone(),
            if note.expeditions.iter().all(|item| item.finished) {
                "全部已完成".to_owned()
            } else {
                "有派遣进行中".to_owned()
            },
            p.blue,
            p,
        ))
        .child(note_tile(
            IconName::Package,
            "洞天宝钱",
            if note.max_home_coin == 0 {
                "—".to_owned()
            } else {
                format!("{}/{}", note.current_home_coin, note.max_home_coin)
            },
            home_sub.clone(),
            p.purple,
            p,
        ));

    let resin_detail = if note.resin_recovery_time <= 0 || note.current_resin >= note.max_resin {
        "原粹树脂已完全恢复".to_owned()
    } else {
        format!(
            "将于 {} 全部恢复 · 还需 {}",
            recovery_target_text(note.fetched_at, note.resin_recovery_time),
            format_remaining(note.resin_recovery_time)
        )
    };
    let extra_task = if note.is_extra_task_reward_received {
        "「每日委托」奖励已领取"
    } else if note.finished_task_num >= note.total_task_num && note.total_task_num > 0 {
        "「每日委托」奖励未领取"
    } else {
        "今日完成委托数量不足"
    };
    let resin_ratio = if note.max_resin > 0 {
        note.current_resin as f32 / note.max_resin as f32
    } else {
        0.0
    };
    let task_ratio = if note.total_task_num > 0 {
        note.finished_task_num as f32 / note.total_task_num as f32
    } else {
        0.0
    };

    let mut detail_cards = v_flex().w_full().gap(px(14.)).child(
        h_flex()
            .w_full()
            .gap(px(14.))
            .flex_wrap()
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::Gem,
                        "原粹树脂",
                        format!("{}/{}", note.current_resin, note.max_resin),
                        p.orange,
                        p,
                    ))
                    .child(progress_bar(resin_ratio, p.orange, p))
                    .child(muted_text(resin_detail, p)),
            )
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::CircleCheck,
                        "每日委托",
                        format!("{}/{}", note.finished_task_num, note.total_task_num),
                        p.green,
                        p,
                    ))
                    .child(progress_bar(task_ratio, p.green, p))
                    .child(muted_text(extra_task, p))
                    .when(note.attendance_visible, |el| {
                        el.child(muted_text(
                            format!(
                                "长效历练点 {:.1} · {} 后重置",
                                note.stored_attendance,
                                format_remaining(note.stored_attendance_refresh_countdown)
                            ),
                            p,
                        ))
                    }),
            ),
    );

    // 探索派遣
    let mut expedition_rows = v_flex().w_full().gap(px(6.));
    if note.expeditions.is_empty() {
        expedition_rows = expedition_rows.child(muted_text("暂无探索派遣", p));
    }
    for (index, expedition) in note.expeditions.iter().enumerate() {
        let (status_text, color) = if expedition.finished {
            ("已完成".to_owned(), p.green)
        } else {
            (
                format!("剩余 {}", format_remaining(expedition.remained_time)),
                p.muted,
            )
        };
        expedition_rows = expedition_rows.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(10.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(div().size(px(7.)).rounded(px(999.)).bg(color))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.text)
                        .child(format!("派遣 {}", index + 1)),
                )
                .child(div().flex_1())
                .child(div().text_size(px(12.)).text_color(color).child(status_text)),
        );
    }

    let transformer_text = match &note.transformer {
        None => "暂无数据".to_owned(),
        Some(transformer) if !transformer.obtained => "尚未获得参量质变仪".to_owned(),
        Some(transformer) => match &transformer.recovery {
            Some(recovery) if recovery.reached => "已准备完成，可使用".to_owned(),
            Some(recovery) => {
                let mut parts = Vec::new();
                if recovery.day > 0 {
                    parts.push(format!("{} 天", recovery.day));
                }
                if recovery.hour > 0 {
                    parts.push(format!("{} 时", recovery.hour));
                }
                if recovery.minute > 0 {
                    parts.push(format!("{} 分", recovery.minute));
                }
                if recovery.second > 0 && parts.is_empty() {
                    parts.push(format!("{} 秒", recovery.second));
                }
                if parts.is_empty() {
                    "即将可使用".to_owned()
                } else {
                    format!("{}后可再次使用", parts.join(" "))
                }
            }
            None => "已准备完成，可使用".to_owned(),
        },
    };
    let discount_used = (note.resin_discount_num_limit - note.remain_resin_discount_num).max(0);
    let discount_text = if note.resin_discount_num_limit <= 0 {
        "暂无数据".to_owned()
    } else {
        format!(
            "本周已消耗减半次数 {}/{}",
            discount_used, note.resin_discount_num_limit
        )
    };
    let archon = if !note.archon_quest_progress_present {
        ("暂无数据".to_owned(), "魔神任务进度".to_owned())
    } else if note.archon_quest_finished {
        ("所有魔神任务已完成".to_owned(), "全部完成".to_owned())
    } else if let Some(quest) = &note.archon_quest {
        let status = match quest.status.as_str() {
            "StatusFinished" => "全部完成",
            "StatusOngoing" => "进行中",
            "StatusNotOpen" => "尚未开启",
            other if other.is_empty() => "进行中",
            other => other,
        };
        (
            format!("{} {}", quest.chapter_num, quest.chapter_title)
                .trim()
                .to_owned(),
            status.to_owned(),
        )
    } else {
        ("暂无数据".to_owned(), "魔神任务进度".to_owned())
    };

    detail_cards = detail_cards.child(
        h_flex()
            .w_full()
            .gap(px(14.))
            .flex_wrap()
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::Rocket,
                        "探索派遣",
                        expedition_sub,
                        p.blue,
                        p,
                    ))
                    .child(expedition_rows),
            )
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::Package,
                        "洞天宝钱",
                        if note.max_home_coin == 0 {
                            "—".to_owned()
                        } else {
                            format!("{}/{}", note.current_home_coin, note.max_home_coin)
                        },
                        p.purple,
                        p,
                    ))
                    .child(muted_text(
                        if note.max_home_coin == 0 {
                            "尚未解锁洞天".to_owned()
                        } else if note.home_coin_recovery_time <= 0
                            || note.current_home_coin >= note.max_home_coin
                        {
                            "洞天宝钱已达存储上限".to_owned()
                        } else {
                            format!(
                                "将于 {} 达到存储上限 · 还需 {}",
                                recovery_target_text(note.fetched_at, note.home_coin_recovery_time),
                                format_remaining(note.home_coin_recovery_time)
                            )
                        },
                        p,
                    ))
                    .child(muted_text(home_sub, p)),
            ),
    );

    detail_cards = detail_cards.child(
        h_flex()
            .w_full()
            .gap(px(14.))
            .flex_wrap()
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::Zap,
                        "参量质变仪",
                        String::new(),
                        p.accent_bright,
                        p,
                    ))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(transformer_text),
                    ),
            )
            .child(
                card(p)
                    .flex_1()
                    .min_w(px(320.))
                    .child(detail_header(
                        IconName::Swords,
                        "周本减半",
                        String::new(),
                        p.orange,
                        p,
                    ))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(discount_text),
                    ),
            ),
    );

    detail_cards = detail_cards.child(
        card(p)
            .child(detail_header(
                IconName::ScrollText,
                "魔神任务",
                archon.1,
                p.accent2,
                p,
            ))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(archon.0),
            ),
    );

    v_flex().w_full().gap(px(14.)).child(tiles).child(detail_cards).into_any_element()
}

fn note_tile(
    icon_name: IconName,
    label: &'static str,
    value: String,
    sub: String,
    color: Rgba,
    p: Palette,
) -> AnyElement {
    h_flex()
        .flex_1()
        .min_w(px(200.))
        .items_center()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(16.))
        .bg(gradient(135., p.card, p.card_alt))
        .border_1()
        .border_color(p.border)
        .shadow(vec![
            BoxShadow::new(px(0.), px(6.), p.shadow.into()).blur_radius(px(18.))
        ])
        .child(icon_tile(icon_name, p.chip_bg, color, 38.))
        .child(
            v_flex()
                .gap(px(1.))
                .min_w(px(0.))
                .child(div().text_size(px(11.)).text_color(p.muted).child(label))
                .child(
                    div()
                        .text_size(px(21.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(value),
                )
                .child(div().text_size(px(11.)).text_color(p.faint).child(sub)),
        )
        .into_any_element()
}

fn detail_header(
    icon_name: IconName,
    label: &'static str,
    value: String,
    color: Rgba,
    p: Palette,
) -> AnyElement {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(8.))
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(icon_tile(icon_name, p.chip_bg, color, 28.))
                .child(title(label, p)),
        )
        .when(!value.is_empty(), |el| {
            el.child(chip(value, p.chip_bg, color))
        })
        .into_any_element()
}

fn progress_bar(ratio: f32, color: Rgba, p: Palette) -> AnyElement {
    let ratio = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(8.))
        .rounded(px(999.))
        .bg(p.chip_bg)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(ratio))
                .rounded(px(999.))
                .bg(color),
        )
        .into_any_element()
}

fn format_remaining(seconds: i64) -> String {
    if seconds <= 0 {
        return "已就绪".to_owned();
    }
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days} 天"));
    }
    if hours > 0 {
        parts.push(format!("{hours} 时"));
    }
    if minutes > 0 || parts.is_empty() {
        parts.push(format!("{minutes} 分"));
    }
    parts.join(" ")
}

fn recovery_target_text(fetched_at: chrono::DateTime<chrono::Utc>, seconds: i64) -> String {
    let target = fetched_at + chrono::Duration::seconds(seconds.max(0));
    target
        .with_timezone(&chrono::Local)
        .format("%m.%d %H:%M")
        .to_string()
}
