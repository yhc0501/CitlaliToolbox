use std::time::Duration;

use anyhow::bail;
use chrono::{DateTime, FixedOffset, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config::HostedUser;
use crate::miyoushe::{
    self, CommunitySignOutcome, ShopExchangeOutcome, ShopGame, ShopGoods, ShopPlan, ShopPlanStatus,
    ShopTarget,
};
use uuid::Uuid;

use super::theme::{with_alpha, Palette};
use super::widgets::*;
use super::{AppView, Page};

const SHOP_PAGE_SIZE: usize = 20;
/// 自动兑换计划在开售前多少秒开始预检（拉取商品、目标并准备请求）
const PLAN_PREPARE_LEAD_SECS: i64 = 25;
/// 自动兑换计划在开售前多少秒锁定计划状态
const PLAN_RESERVE_LEAD_SECS: i64 = 1;
/// 超过计划时间多少秒后视为错过
const PLAN_DEADLINE_GRACE_SECS: i64 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MiyousheTab {
    Community,
    Shop,
    Accounts,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoticeTone {
    Success,
    Warning,
    Error,
    Info,
}

#[derive(Clone)]
struct ExchangeNotice {
    tone: NoticeTone,
    text: String,
}

#[derive(Default)]
struct CommunityState {
    seq: u64,
    loaded_key: String,
    status_loading: bool,
    busy: bool,
    is_signed: Option<bool>,
    notice: String,
    notice_error: bool,
}

struct ShopState {
    seq: u64,
    detail_seq: u64,
    account_key: String,
    loaded: bool,
    loading: bool,
    games: Vec<ShopGame>,
    goods: Vec<ShopGoods>,
    total: i64,
    page: usize,
    selected_game: String,
    list_error: String,
    selected_id: Option<String>,
    detail: Option<ShopGoods>,
    detail_loading: bool,
    detail_error: String,
    targets: Vec<ShopTarget>,
    selected_target: Option<usize>,
    targets_error: String,
    exchange_busy: bool,
    confirm_exchange: bool,
    show_plans: bool,
    notice: Option<ExchangeNotice>,
}

impl Default for ShopState {
    fn default() -> Self {
        Self {
            seq: 0,
            detail_seq: 0,
            account_key: String::new(),
            loaded: false,
            loading: false,
            games: Vec::new(),
            goods: Vec::new(),
            total: 0,
            page: 0,
            selected_game: "hk4e".to_owned(),
            list_error: String::new(),
            selected_id: None,
            detail: None,
            detail_loading: false,
            detail_error: String::new(),
            targets: Vec::new(),
            selected_target: None,
            targets_error: String::new(),
            exchange_busy: false,
            confirm_exchange: false,
            show_plans: false,
            notice: None,
        }
    }
}

pub(super) struct MiyousheState {
    tab: MiyousheTab,
    community: CommunityState,
    shop: ShopState,
}

impl Default for MiyousheState {
    fn default() -> Self {
        Self {
            tab: MiyousheTab::Community,
            community: CommunityState::default(),
            shop: ShopState::default(),
        }
    }
}

fn shop_total_pages(total: i64) -> usize {
    let total = total.max(0) as usize;
    total.div_ceil(SHOP_PAGE_SIZE).max(1)
}

fn beijing_time(timestamp: Option<i64>, format: &str) -> String {
    let Some(seconds) = timestamp else {
        return "—".to_owned();
    };
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid UTC+8 offset");
    DateTime::from_timestamp(seconds, 0)
        .map(|time| time.with_timezone(&offset).format(format).to_string())
        .unwrap_or_else(|| "—".to_owned())
}

fn beijing_today() -> String {
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid UTC+8 offset");
    Utc::now()
        .with_timezone(&offset)
        .format("%Y-%m-%d")
        .to_string()
}

fn plan_status_colors(status: ShopPlanStatus, p: Palette) -> (Rgba, Rgba) {
    match status {
        ShopPlanStatus::Pending => (p.accent_soft, p.accent_bright),
        ShopPlanStatus::Submitting => (p.orange_soft, p.orange),
        ShopPlanStatus::Succeeded => (with_alpha(p.green, 0.14), p.green),
        ShopPlanStatus::Failed => (with_alpha(p.danger, 0.12), p.danger),
        ShopPlanStatus::Verification | ShopPlanStatus::Unknown => (p.orange_soft, p.orange),
        ShopPlanStatus::Missed | ShopPlanStatus::Reviewed => (p.chip_bg, p.muted),
    }
}

fn goods_status(goods: &ShopGoods) -> (&'static str, bool) {
    if goods.account_limit_reached {
        ("已达限兑次数", false)
    } else if goods.is_available() {
        ("可兑换", true)
    } else if goods.status == "not_in_sell" {
        ("尚未开售", false)
    } else if goods.status == "online" {
        ("已售罄", false)
    } else {
        ("暂不可兑换", false)
    }
}

fn status_chip_style(goods: &ShopGoods, p: Palette) -> (Rgba, Rgba) {
    let (_, available) = goods_status(goods);
    if available {
        (with_alpha(p.green, 0.14), p.green)
    } else if goods.status == "not_in_sell" && !goods.account_limit_reached {
        (p.orange_soft, p.orange)
    } else {
        (p.chip_bg, p.muted)
    }
}

fn notice_colors(tone: NoticeTone, p: Palette) -> (Rgba, Rgba) {
    match tone {
        NoticeTone::Success => (with_alpha(p.green, 0.12), p.green),
        NoticeTone::Warning => (p.orange_soft, p.orange),
        NoticeTone::Error => (with_alpha(p.danger, 0.12), p.danger),
        NoticeTone::Info => (p.accent_soft, p.accent_bright),
    }
}

fn shop_filter_games(games: &[ShopGame]) -> Vec<ShopGame> {
    let mut result = vec![ShopGame {
        key: String::new(),
        name: "全部商品".to_owned(),
    }];
    if games.is_empty() {
        result.push(ShopGame {
            key: "hk4e".to_owned(),
            name: "原神".to_owned(),
        });
    } else {
        for game in games {
            if game.key.is_empty() || game.key == "all" {
                continue;
            }
            result.push(game.clone());
        }
    }
    result
}

impl AppView {
    fn current_account_key(&self) -> String {
        match self.config.selected_user() {
            Some(user) => format!("{}:{}", user.mid, user.aid),
            None => "none".to_owned(),
        }
    }

    pub(super) fn enter_miyoushe(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Miyoushe;
        self.ensure_community_status(cx);
        self.ensure_shop_loaded(cx);
        cx.notify();
    }

    fn ensure_community_status(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.config.selected_user().cloned() else {
            self.miyoushe.community.loaded_key = "none".to_owned();
            self.miyoushe.community.is_signed = None;
            self.miyoushe.community.notice.clear();
            self.miyoushe.community.notice_error = false;
            return;
        };
        let key = format!("{}:{}", user.mid, user.aid);
        if self.miyoushe.community.loaded_key == key {
            return;
        }
        self.miyoushe.community.loaded_key = key;
        self.miyoushe.community.is_signed = None;
        self.miyoushe.community.notice.clear();
        self.miyoushe.community.notice_error = false;
        self.refresh_community_status(cx);
    }

    fn refresh_community_status(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.config.selected_user().cloned() else {
            self.miyoushe.community.loaded_key = "none".to_owned();
            self.miyoushe.community.is_signed = None;
            self.miyoushe.community.status_loading = false;
            self.miyoushe.community.notice = "请先登录米游社账号".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        };
        let key = format!("{}:{}", user.mid, user.aid);
        self.miyoushe.community.loaded_key = key;
        if user.is_oversea {
            self.miyoushe.community.is_signed = None;
            self.miyoushe.community.status_loading = false;
            self.miyoushe.community.notice = "暂不支持国际服社区签到".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        }
        if user.ltoken.is_empty() {
            self.miyoushe.community.is_signed = None;
            self.miyoushe.community.status_loading = false;
            self.miyoushe.community.notice =
                "当前账号缺少社区登录凭据，请重新扫码登录米游社账号".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        }
        let seq = self.miyoushe.community.seq.wrapping_add(1);
        self.miyoushe.community.seq = seq;
        self.miyoushe.community.status_loading = true;
        self.miyoushe.community.notice.clear();
        self.miyoushe.community.notice_error = false;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { miyoushe::community_sign_status(&user) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.miyoushe.community.seq != seq {
                    return;
                }
                this.miyoushe.community.status_loading = false;
                match result {
                    Ok(signed) => {
                        this.miyoushe.community.is_signed = Some(signed);
                        this.miyoushe.community.notice.clear();
                        this.miyoushe.community.notice_error = false;
                    }
                    Err(error) => {
                        this.miyoushe.community.is_signed = None;
                        this.miyoushe.community.notice = format!("{error:#}");
                        this.miyoushe.community.notice_error = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn do_community_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.miyoushe.community.busy {
            return;
        }
        let Some(user) = self.config.selected_user().cloned() else {
            self.miyoushe.community.notice = "请先登录米游社账号".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        };
        if user.is_oversea {
            self.miyoushe.community.notice = "暂不支持国际服社区签到".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        }
        if !user.has_stoken() {
            self.miyoushe.community.notice =
                "社区签到需要米游社扫码登录（账号需包含 SToken）".to_owned();
            self.miyoushe.community.notice_error = true;
            cx.notify();
            return;
        }
        self.miyoushe.community.busy = true;
        self.miyoushe.community.notice = "正在社区签到…".to_owned();
        self.miyoushe.community.notice_error = false;
        let user_key = format!("{}:{}", user.mid, user.aid);
        let mut device = self.config.miyoushe_device.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let changed = miyoushe::ensure_device_fingerprint(&mut device)?;
                    let outcome = miyoushe::community_sign_in(&user, &device)?;
                    Ok::<_, anyhow::Error>((outcome, device, changed))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.miyoushe.community.busy = false;
                match result {
                    Ok((outcome, device, changed)) => {
                        if changed {
                            this.config.miyoushe_device = device;
                            this.save_config();
                        }
                        this.miyoushe.community.is_signed = Some(true);
                        this.miyoushe.community.notice_error = false;
                        this.miyoushe.community.notice = match outcome {
                            CommunitySignOutcome::Signed => {
                                "社区签到成功，已获得今日米游币".to_owned()
                            }
                            CommunitySignOutcome::AlreadySigned => {
                                "今日社区签到已完成，无需重复签到".to_owned()
                            }
                        };
                        this.config
                            .community_sign_in_completed
                            .insert(user_key.clone(), beijing_today());
                        this.config.community_sign_in_last_failure.remove(&user_key);
                        this.save_config();
                    }
                    Err(error) => {
                        this.miyoushe.community.notice = format!("{error:#}");
                        this.miyoushe.community.notice_error = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 打开程序或登录账号后，自动为全部满足条件的国服账号完成社区签到。
    pub(super) fn auto_community_sign_in(&mut self, cx: &mut Context<Self>) {
        if !self.config.auto_community_sign_in || self.miyoushe.community.busy {
            return;
        }
        let today = beijing_today();
        let now = Utc::now().timestamp();
        let mut jobs: Vec<HostedUser> = Vec::new();
        for user in &self.config.users {
            if user.is_oversea || !user.has_stoken() || user.ltoken.is_empty() {
                continue;
            }
            let key = format!("{}:{}", user.mid, user.aid);
            if self
                .config
                .community_sign_in_completed
                .get(&key)
                .map(|value| value == &today)
                .unwrap_or(false)
            {
                continue;
            }
            if let Some(timestamp) = self.config.community_sign_in_last_failure.get(&key) {
                if now - *timestamp < 600 {
                    continue;
                }
            }
            jobs.push(user.clone());
        }
        if jobs.is_empty() {
            return;
        }
        self.miyoushe.community.busy = true;
        let selected_key = self
            .config
            .selected_user()
            .map(|user| format!("{}:{}", user.mid, user.aid));
        if self.miyoushe.community.loaded_key == selected_key.clone().unwrap_or_default() {
            self.miyoushe.community.notice = format!("正在自动社区签到（{} 个账号）…", jobs.len());
            self.miyoushe.community.notice_error = false;
        }
        let mut device = self.config.miyoushe_device.clone();
        cx.spawn(async move |this, cx| {
            let (results, device, changed) = cx
                .background_spawn(async move {
                    let changed = match miyoushe::ensure_device_fingerprint(&mut device) {
                        Ok(changed) => changed,
                        Err(error) => {
                            let message = format!("{error:#}");
                            let results = jobs
                                .into_iter()
                                .map(|user| {
                                    (format!("{}:{}", user.mid, user.aid), Err(message.clone()))
                                })
                                .collect();
                            return (results, device, false);
                        }
                    };
                    let mut results = Vec::new();
                    for user in jobs {
                        let key = format!("{}:{}", user.mid, user.aid);
                        let outcome = miyoushe::community_sign_in(&user, &device)
                            .map_err(|error| format!("{error:#}"));
                        results.push((key, outcome));
                    }
                    (results, device, changed)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.miyoushe.community.busy = false;
                if changed {
                    this.config.miyoushe_device = device;
                }
                let mut signed = 0usize;
                let mut already = 0usize;
                let mut failed = 0usize;
                let mut last_error = String::new();
                for (key, result) in results {
                    let is_selected = selected_key.as_deref() == Some(key.as_str());
                    match result {
                        Ok(outcome) => {
                            this.config
                                .community_sign_in_completed
                                .insert(key.clone(), today.clone());
                            this.config.community_sign_in_last_failure.remove(&key);
                            match outcome {
                                CommunitySignOutcome::Signed => {
                                    signed += 1;
                                    if is_selected {
                                        this.miyoushe.community.is_signed = Some(true);
                                        this.miyoushe.community.loaded_key = key;
                                        this.miyoushe.community.notice =
                                            "自动社区签到成功，已获得今日米游币".to_owned();
                                        this.miyoushe.community.notice_error = false;
                                    }
                                }
                                CommunitySignOutcome::AlreadySigned => {
                                    already += 1;
                                    if is_selected {
                                        this.miyoushe.community.is_signed = Some(true);
                                        this.miyoushe.community.loaded_key = key;
                                        this.miyoushe.community.notice =
                                            "今日社区签到已完成".to_owned();
                                        this.miyoushe.community.notice_error = false;
                                    }
                                }
                            }
                        }
                        Err(error) => {
                            failed += 1;
                            last_error = error.clone();
                            this.config
                                .community_sign_in_last_failure
                                .insert(key.clone(), Utc::now().timestamp());
                            if is_selected {
                                this.miyoushe.community.is_signed = None;
                                this.miyoushe.community.loaded_key = key;
                                this.miyoushe.community.notice =
                                    format!("自动社区签到失败：{error}");
                                this.miyoushe.community.notice_error = true;
                            }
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
                if parts.is_empty() {
                    return;
                }
                let summary = format!("自动社区签到完成：{}", parts.join(" · "));
                this.notice = if failed > 0 && !last_error.is_empty() {
                    format!("{summary}（{last_error}）")
                } else {
                    summary
                };
                this.save_config();
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_shop_loaded(&mut self, cx: &mut Context<Self>) {
        let key = self.current_account_key();
        if self.miyoushe.shop.account_key != key {
            self.miyoushe.shop.account_key = key;
            self.miyoushe.shop.loaded = false;
            self.miyoushe.shop.loading = false;
            self.miyoushe.shop.seq = self.miyoushe.shop.seq.wrapping_add(1);
            self.miyoushe.shop.detail_seq = self.miyoushe.shop.detail_seq.wrapping_add(1);
            self.miyoushe.shop.goods.clear();
            self.miyoushe.shop.games.clear();
            self.miyoushe.shop.total = 0;
            self.miyoushe.shop.page = 0;
            self.miyoushe.shop.list_error.clear();
            self.miyoushe.shop.selected_id = None;
            self.miyoushe.shop.detail = None;
            self.miyoushe.shop.detail_loading = false;
            self.miyoushe.shop.detail_error.clear();
            self.miyoushe.shop.targets.clear();
            self.miyoushe.shop.selected_target = None;
            self.miyoushe.shop.targets_error.clear();
            self.miyoushe.shop.exchange_busy = false;
            self.miyoushe.shop.confirm_exchange = false;
            self.miyoushe.shop.show_plans = false;
            self.miyoushe.shop.notice = None;
        }
        if !self.miyoushe.shop.loaded && !self.miyoushe.shop.loading {
            self.load_shop_page(cx);
        }
    }

    fn load_shop_page(&mut self, cx: &mut Context<Self>) {
        let seq = self.miyoushe.shop.seq.wrapping_add(1);
        self.miyoushe.shop.seq = seq;
        self.miyoushe.shop.loading = true;
        self.miyoushe.shop.list_error.clear();
        let selected_game = self.miyoushe.shop.selected_game.clone();
        let api_game = if selected_game.is_empty() || selected_game == "all" {
            None
        } else {
            Some(selected_game)
        };
        let api_page = self.miyoushe.shop.page + 1;
        let user = self.config.selected_user().cloned();
        let mut device = self.config.miyoushe_device.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let changed = if user.is_some() {
                        miyoushe::ensure_device_fingerprint(&mut device)?
                    } else {
                        false
                    };
                    let page = miyoushe::shop_list(
                        api_game.as_deref(),
                        api_page,
                        user.as_ref(),
                        if user.is_some() { Some(&device) } else { None },
                    )?;
                    Ok::<_, anyhow::Error>((page, device, changed))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.miyoushe.shop.seq != seq {
                    return;
                }
                this.miyoushe.shop.loading = false;
                this.miyoushe.shop.loaded = true;
                match result {
                    Ok((page, device, changed)) => {
                        if changed {
                            this.config.miyoushe_device = device;
                            this.save_config();
                        }
                        this.miyoushe.shop.games = page.games;
                        this.miyoushe.shop.goods = page.goods;
                        this.miyoushe.shop.total = page.total;
                        let pages = shop_total_pages(page.total);
                        if this.miyoushe.shop.page >= pages {
                            this.miyoushe.shop.page = pages - 1;
                        }
                    }
                    Err(error) => {
                        this.miyoushe.shop.list_error = format!("{error:#}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_shop_game(&mut self, game: String, cx: &mut Context<Self>) {
        if self.miyoushe.shop.selected_game == game {
            return;
        }
        self.miyoushe.shop.selected_game = game;
        self.miyoushe.shop.page = 0;
        self.miyoushe.shop.goods.clear();
        self.miyoushe.shop.total = 0;
        self.miyoushe.shop.list_error.clear();
        self.miyoushe.shop.selected_id = None;
        self.miyoushe.shop.detail = None;
        self.miyoushe.shop.detail_loading = false;
        self.miyoushe.shop.detail_error.clear();
        self.miyoushe.shop.targets.clear();
        self.miyoushe.shop.selected_target = None;
        self.miyoushe.shop.targets_error.clear();
        self.miyoushe.shop.confirm_exchange = false;
        self.miyoushe.shop.show_plans = false;
        self.miyoushe.shop.notice = None;
        self.miyoushe.shop.detail_seq = self.miyoushe.shop.detail_seq.wrapping_add(1);
        self.load_shop_page(cx);
    }

    fn change_shop_page(&mut self, delta: isize, cx: &mut Context<Self>) {
        let pages = shop_total_pages(self.miyoushe.shop.total) as isize;
        let next = (self.miyoushe.shop.page as isize + delta).clamp(0, pages - 1) as usize;
        if next == self.miyoushe.shop.page {
            return;
        }
        self.miyoushe.shop.page = next;
        self.miyoushe.shop.selected_id = None;
        self.miyoushe.shop.detail = None;
        self.miyoushe.shop.detail_loading = false;
        self.miyoushe.shop.detail_error.clear();
        self.miyoushe.shop.targets.clear();
        self.miyoushe.shop.selected_target = None;
        self.miyoushe.shop.targets_error.clear();
        self.miyoushe.shop.confirm_exchange = false;
        self.miyoushe.shop.notice = None;
        self.miyoushe.shop.detail_seq = self.miyoushe.shop.detail_seq.wrapping_add(1);
        self.load_shop_page(cx);
    }

    fn refresh_shop(&mut self, cx: &mut Context<Self>) {
        if self.miyoushe.shop.loading {
            return;
        }
        self.miyoushe.shop.confirm_exchange = false;
        self.load_shop_page(cx);
        if self.miyoushe.shop.selected_id.is_some() {
            self.load_selected_detail(cx);
        }
    }

    fn select_shop_goods(&mut self, goods_id: String, cx: &mut Context<Self>) {
        if self.miyoushe.shop.selected_id.as_deref() == Some(goods_id.as_str())
            && (self.miyoushe.shop.detail.is_some() || self.miyoushe.shop.detail_loading)
        {
            return;
        }
        self.miyoushe.shop.selected_id = Some(goods_id);
        self.miyoushe.shop.detail = None;
        self.miyoushe.shop.detail_error.clear();
        self.miyoushe.shop.targets.clear();
        self.miyoushe.shop.targets_error.clear();
        self.miyoushe.shop.selected_target = None;
        self.miyoushe.shop.confirm_exchange = false;
        self.miyoushe.shop.notice = None;
        self.load_selected_detail(cx);
    }

    fn load_selected_detail(&mut self, cx: &mut Context<Self>) {
        let Some(goods_id) = self.miyoushe.shop.selected_id.clone() else {
            return;
        };
        let seq = self.miyoushe.shop.detail_seq.wrapping_add(1);
        self.miyoushe.shop.detail_seq = seq;
        self.miyoushe.shop.detail_loading = true;
        self.miyoushe.shop.detail_error.clear();
        self.miyoushe.shop.targets.clear();
        self.miyoushe.shop.targets_error.clear();
        self.miyoushe.shop.selected_target = None;
        let user = self.config.selected_user().cloned();
        let mut device = self.config.miyoushe_device.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let changed = if user.is_some() {
                        miyoushe::ensure_device_fingerprint(&mut device)?
                    } else {
                        false
                    };
                    let detail = miyoushe::shop_detail(
                        &goods_id,
                        user.as_ref(),
                        if user.is_some() { Some(&device) } else { None },
                    )?;
                    let (targets, targets_error) = match user.as_ref() {
                        Some(user) if detail.supports_exchange() => {
                            match miyoushe::shop_targets(&detail, user, &device) {
                                Ok(targets) => (targets, String::new()),
                                Err(error) => (Vec::new(), format!("{error:#}")),
                            }
                        }
                        _ => (Vec::new(), String::new()),
                    };
                    Ok::<_, anyhow::Error>((detail, targets, targets_error, device, changed))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.miyoushe.shop.detail_seq != seq {
                    return;
                }
                this.miyoushe.shop.detail_loading = false;
                match result {
                    Ok((detail, targets, targets_error, device, changed)) => {
                        if changed {
                            this.config.miyoushe_device = device;
                            this.save_config();
                        }
                        this.miyoushe.shop.selected_target =
                            if targets.is_empty() { None } else { Some(0) };
                        this.miyoushe.shop.detail = Some(detail);
                        this.miyoushe.shop.targets = targets;
                        this.miyoushe.shop.targets_error = targets_error;
                    }
                    Err(error) => {
                        this.miyoushe.shop.detail = None;
                        this.miyoushe.shop.detail_error = format!("{error:#}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_shop_target(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.miyoushe.shop.targets.len() {
            return;
        }
        self.miyoushe.shop.selected_target = Some(index);
        self.miyoushe.shop.confirm_exchange = false;
        self.miyoushe.shop.notice = None;
        cx.notify();
    }

    fn do_shop_exchange(&mut self, cx: &mut Context<Self>) {
        if self.miyoushe.shop.exchange_busy {
            return;
        }
        let Some(user) = self.config.selected_user().cloned() else {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Error,
                text: "请先登录米游社账号".to_owned(),
            });
            self.miyoushe.shop.confirm_exchange = false;
            cx.notify();
            return;
        };
        let Some(detail) = self.miyoushe.shop.detail.clone() else {
            return;
        };
        let Some(target) = self
            .miyoushe
            .shop
            .selected_target
            .and_then(|index| self.miyoushe.shop.targets.get(index).cloned())
        else {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Error,
                text: "请先选择兑换角色或收货地址".to_owned(),
            });
            self.miyoushe.shop.confirm_exchange = false;
            cx.notify();
            return;
        };
        if !detail.is_available() {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Warning,
                text: format!("商品当前不可兑换：{}", detail.stock_text()),
            });
            self.miyoushe.shop.confirm_exchange = false;
            cx.notify();
            return;
        }
        self.miyoushe.shop.exchange_busy = true;
        self.miyoushe.shop.confirm_exchange = false;
        self.miyoushe.shop.notice = None;
        let mut device = self.config.miyoushe_device.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let changed = miyoushe::ensure_device_fingerprint(&mut device)?;
                    let outcome = miyoushe::shop_exchange(&detail, &target, &user, &device)?;
                    Ok::<_, anyhow::Error>((outcome, device, changed))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.miyoushe.shop.exchange_busy = false;
                let mut refresh = false;
                match result {
                    Ok((outcome, device, changed)) => {
                        if changed {
                            this.config.miyoushe_device = device;
                            this.save_config();
                        }
                        match outcome {
                            ShopExchangeOutcome::Succeeded { order_sn } => {
                                let text = if order_sn.is_empty() {
                                    "兑换成功，请前往米游社官方兑换记录查看详情".to_owned()
                                } else {
                                    format!("兑换成功，订单号：{order_sn}（请以官方兑换记录为准）")
                                };
                                this.miyoushe.shop.notice = Some(ExchangeNotice {
                                    tone: NoticeTone::Success,
                                    text,
                                });
                                refresh = true;
                            }
                            ShopExchangeOutcome::Verification { message } => {
                                this.miyoushe.shop.notice = Some(ExchangeNotice {
                                    tone: NoticeTone::Warning,
                                    text: message,
                                });
                            }
                            ShopExchangeOutcome::Failed { message } => {
                                this.miyoushe.shop.notice = Some(ExchangeNotice {
                                    tone: NoticeTone::Error,
                                    text: message,
                                });
                            }
                            ShopExchangeOutcome::Unknown { message } => {
                                this.miyoushe.shop.notice = Some(ExchangeNotice {
                                    tone: NoticeTone::Warning,
                                    text: message,
                                });
                            }
                        }
                    }
                    Err(error) => {
                        this.miyoushe.shop.notice = Some(ExchangeNotice {
                            tone: NoticeTone::Error,
                            text: format!("{error:#}"),
                        });
                    }
                }
                if refresh {
                    this.load_shop_page(cx);
                    this.load_selected_detail(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn transition_shop_plan(
        &mut self,
        plan_id: &str,
        expected: ShopPlanStatus,
        next: ShopPlanStatus,
        result: String,
    ) -> bool {
        let Some(plan) = self
            .config
            .shop_plans
            .iter_mut()
            .find(|plan| plan.id == plan_id)
        else {
            return false;
        };
        if plan.status != expected {
            return false;
        }
        plan.status = next;
        plan.result = result;
        self.save_config();
        true
    }

    fn add_shop_plan(&mut self, cx: &mut Context<Self>) {
        let Some(user) = self.config.selected_user().cloned() else {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Error,
                text: "请先登录米游社账号".to_owned(),
            });
            cx.notify();
            return;
        };
        let Some(detail) = self.miyoushe.shop.detail.clone() else {
            return;
        };
        let Some(target) = self
            .miyoushe
            .shop
            .selected_target
            .and_then(|index| self.miyoushe.shop.targets.get(index).cloned())
        else {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Error,
                text: "请先选择兑换角色或收货地址".to_owned(),
            });
            cx.notify();
            return;
        };
        let now = Utc::now().timestamp();
        let Some(opens_at) = detail.next_opening().filter(|opens_at| *opens_at > now) else {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Warning,
                text: "该商品当前没有可预约的开售或补货批次".to_owned(),
            });
            cx.notify();
            return;
        };
        if user.is_oversea || !detail.supports_exchange() || detail.account_limit_reached {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Warning,
                text: "当前商品或账号不支持添加到点自动兑换计划".to_owned(),
            });
            cx.notify();
            return;
        }
        let duplicate = self.config.shop_plans.iter().any(|plan| {
            plan.account_mid == user.mid
                && plan.goods_id == detail.id
                && plan.opens_at == opens_at
                && matches!(
                    plan.status,
                    ShopPlanStatus::Pending | ShopPlanStatus::Submitting | ShopPlanStatus::Unknown
                )
        });
        if duplicate {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Warning,
                text: "已存在相同商品与时间的自动兑换计划".to_owned(),
            });
            cx.notify();
            return;
        }
        let plan_id = Uuid::new_v4().to_string();
        let account_name = if user.nickname.is_empty() {
            "未命名账号".to_owned()
        } else {
            user.nickname.clone()
        };
        self.config.shop_plans.push(ShopPlan {
            id: plan_id.clone(),
            goods_id: detail.id.clone(),
            goods_name: detail.name.clone(),
            opens_at,
            account_mid: user.mid.clone(),
            account_name,
            goods_type: detail.goods_type,
            game: detail.game.clone(),
            game_biz: detail.game_biz.clone(),
            target: Some(target),
            status: ShopPlanStatus::Pending,
            result: String::new(),
        });
        self.save_config();
        self.miyoushe.shop.notice = Some(ExchangeNotice {
            tone: NoticeTone::Info,
            text: format!(
                "已添加到点自动兑换计划：{}，将在北京时间 {} 自动提交（请保持程序运行）",
                detail.name,
                beijing_time(Some(opens_at), "%Y-%m-%d %H:%M:%S")
            ),
        });
        self.spawn_shop_plan_task(plan_id, cx);
        cx.notify();
    }

    fn remove_shop_plan(&mut self, plan_id: &str, cx: &mut Context<Self>) {
        let Some(index) = self
            .config
            .shop_plans
            .iter()
            .position(|plan| plan.id == plan_id)
        else {
            return;
        };
        let status = self.config.shop_plans[index].status;
        if matches!(status, ShopPlanStatus::Submitting | ShopPlanStatus::Unknown) {
            self.miyoushe.shop.notice = Some(ExchangeNotice {
                tone: NoticeTone::Warning,
                text: if status == ShopPlanStatus::Unknown {
                    "结果待确认的计划需要先「标记已核对」，之后才能移除".to_owned()
                } else {
                    "计划正在提交中，暂时不能移除".to_owned()
                },
            });
            cx.notify();
            return;
        }
        self.config.shop_plans.remove(index);
        self.save_config();
        self.miyoushe.shop.notice = None;
        cx.notify();
    }

    fn resolve_shop_plan(&mut self, plan_id: &str, cx: &mut Context<Self>) {
        let Some(plan) = self
            .config
            .shop_plans
            .iter_mut()
            .find(|plan| plan.id == plan_id)
        else {
            return;
        };
        if plan.status != ShopPlanStatus::Unknown {
            return;
        }
        plan.status = ShopPlanStatus::Reviewed;
        if plan.result.is_empty() {
            plan.result = "已核对官方兑换记录".to_owned();
        } else {
            plan.result.push_str(" · 已人工核对官方兑换记录");
        }
        self.save_config();
        cx.notify();
    }

    /// 启动时恢复兑换计划：提交中断记为待确认，已过期记为错过，剩余待执行计划重新启动任务。
    pub(super) fn resume_shop_plans(&mut self, cx: &mut Context<Self>) {
        if self.config.shop_plans.is_empty() {
            return;
        }
        let now = Utc::now().timestamp();
        let mut changed = false;
        for plan in &mut self.config.shop_plans {
            match plan.status {
                ShopPlanStatus::Submitting => {
                    plan.status = ShopPlanStatus::Unknown;
                    plan.result =
                        "上次提交过程中程序退出，结果待确认，请先核对官方兑换记录".to_owned();
                    changed = true;
                }
                ShopPlanStatus::Pending if plan.target.is_none() || plan.opens_at <= now => {
                    plan.status = ShopPlanStatus::Missed;
                    if plan.result.is_empty() {
                        plan.result = "程序未在计划时间内运行，计划已错过".to_owned();
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            self.save_config();
        }
        let pending: Vec<String> = self
            .config
            .shop_plans
            .iter()
            .filter(|plan| plan.status == ShopPlanStatus::Pending && plan.opens_at > now)
            .map(|plan| plan.id.clone())
            .collect();
        for plan_id in pending {
            self.spawn_shop_plan_task(plan_id, cx);
        }
    }

    fn spawn_shop_plan_task(&mut self, plan_id: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            // 1. 等待进入预检窗口（开售前 25 秒），期间响应计划移除或状态变化。
            loop {
                let state = this.update(cx, |this, _| {
                    this.config
                        .shop_plans
                        .iter()
                        .find(|plan| plan.id == plan_id)
                        .map(|plan| (plan.opens_at, plan.status))
                });
                let Ok(Some((opens_at, status))) = state else {
                    return;
                };
                if status != ShopPlanStatus::Pending {
                    return;
                }
                let now = Utc::now().timestamp();
                let prepare_at = opens_at - PLAN_PREPARE_LEAD_SECS;
                if now >= prepare_at {
                    break;
                }
                let wait_secs = (prepare_at - now).clamp(1, 5) as u64;
                cx.background_executor()
                    .timer(Duration::from_secs(wait_secs))
                    .await;
            }

            let prepared = this.update(cx, |this, _| {
                let plan = this
                    .config
                    .shop_plans
                    .iter()
                    .find(|plan| plan.id == plan_id)?
                    .clone();
                if plan.status != ShopPlanStatus::Pending {
                    return None;
                }
                let target = plan.target.clone()?;
                let user = this
                    .config
                    .users
                    .iter()
                    .find(|user| user.mid == plan.account_mid)?
                    .clone();
                Some((plan, target, user, this.config.miyoushe_device.clone()))
            });
            let Ok(Some((plan, expected_target, user, mut device))) = prepared else {
                return;
            };
            if Utc::now().timestamp() > plan.opens_at + PLAN_DEADLINE_GRACE_SECS {
                let id = plan.id.clone();
                let goods_name = plan.goods_name.clone();
                let _ = this.update(cx, |this, cx| {
                    if this.transition_shop_plan(
                        &id,
                        ShopPlanStatus::Pending,
                        ShopPlanStatus::Missed,
                        "已超过计划时间，未提交兑换".to_owned(),
                    ) {
                        this.notice = format!("自动兑换计划已错过：{goods_name}");
                        cx.notify();
                    }
                });
                return;
            }

            // 2. 开售前预检：刷新商品与兑换目标，确认商品批次与目标仍然有效。
            let goods_id = plan.goods_id.clone();
            let opens_at = plan.opens_at;
            let preflight = cx
                .background_spawn(async move {
                    let changed = miyoushe::ensure_device_fingerprint(&mut device)?;
                    let detail = miyoushe::shop_detail(&goods_id, Some(&user), Some(&device))?;
                    if !detail.supports_exchange() {
                        bail!("该商品不支持直接兑换");
                    }
                    if detail.account_limit_reached {
                        bail!("该账号已达到商品限兑次数");
                    }
                    if let Some(end) = detail.end {
                        if end <= opens_at {
                            bail!("兑换活动将在计划时间前结束");
                        }
                    }
                    if !miyoushe::sale_matches_plan(&detail, opens_at) {
                        bail!("商品开售或补货时间已变化，请刷新商品后重新创建计划");
                    }
                    let targets = miyoushe::shop_targets(&detail, &user, &device)?;
                    let target = targets
                        .into_iter()
                        .find(|target| target.same_as(&expected_target))
                        .ok_or_else(|| {
                            anyhow::anyhow!("兑换角色或收货地址已失效，请重新创建计划")
                        })?;
                    Ok::<_, anyhow::Error>((detail, target, user, device, changed))
                })
                .await;
            let (detail, target, user, device, changed) = match preflight {
                Ok(value) => value,
                Err(error) => {
                    let id = plan.id.clone();
                    let goods_name = plan.goods_name.clone();
                    let message = format!("{error:#}");
                    let _ = this.update(cx, |this, cx| {
                        if this.transition_shop_plan(
                            &id,
                            ShopPlanStatus::Pending,
                            ShopPlanStatus::Failed,
                            message.clone(),
                        ) {
                            this.notice = format!("自动兑换计划失败：{goods_name}（{message}）");
                            cx.notify();
                        }
                    });
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                if changed {
                    this.config.miyoushe_device = device.clone();
                    this.save_config();
                }
                cx.notify();
            });

            // 3. 等待到开售前 1 秒，期间再次确认计划没有被用户移除。
            loop {
                let now_ms = Utc::now().timestamp_millis();
                let target_ms = (opens_at - PLAN_RESERVE_LEAD_SECS) * 1000;
                if now_ms >= target_ms {
                    break;
                }
                let wait_ms = (target_ms - now_ms).clamp(1, 5000) as u64;
                cx.background_executor()
                    .timer(Duration::from_millis(wait_ms))
                    .await;
                let alive = this.update(cx, |this, _| {
                    this.config
                        .shop_plans
                        .iter()
                        .any(|item| item.id == plan.id && item.status == ShopPlanStatus::Pending)
                });
                if !matches!(alive, Ok(true)) {
                    return;
                }
            }

            let id = plan.id.clone();
            let goods_name = plan.goods_name.clone();
            let reserved = this
                .update(cx, |this, cx| {
                    let now = Utc::now().timestamp();
                    if now > opens_at + PLAN_DEADLINE_GRACE_SECS {
                        let ok = this.transition_shop_plan(
                            &id,
                            ShopPlanStatus::Pending,
                            ShopPlanStatus::Missed,
                            "已超过计划时间，未提交兑换".to_owned(),
                        );
                        if ok {
                            this.notice = format!("自动兑换计划已错过：{goods_name}");
                            cx.notify();
                        }
                        return false;
                    }
                    let ok = this.transition_shop_plan(
                        &id,
                        ShopPlanStatus::Pending,
                        ShopPlanStatus::Submitting,
                        String::new(),
                    );
                    if ok {
                        cx.notify();
                    }
                    ok
                })
                .unwrap_or(false);
            if !reserved {
                return;
            }

            // 4. 精确等待到计划时间后提交兑换。
            loop {
                let now_ms = Utc::now().timestamp_millis();
                let target_ms = opens_at * 1000;
                if now_ms >= target_ms {
                    break;
                }
                let wait_ms = (target_ms - now_ms).clamp(1, 5000) as u64;
                cx.background_executor()
                    .timer(Duration::from_millis(wait_ms))
                    .await;
            }
            let result = cx
                .background_spawn(async move {
                    miyoushe::shop_exchange(&detail, &target, &user, &device)
                })
                .await;
            let id = plan.id.clone();
            let goods_name = plan.goods_name.clone();
            let _ = this.update(cx, |this, cx| {
                let (next_status, result_text, notice_text) = match result {
                    Ok(ShopExchangeOutcome::Succeeded { order_sn }) => {
                        let result_text = if order_sn.is_empty() {
                            "兑换成功，请以官方兑换记录为准".to_owned()
                        } else {
                            format!("兑换成功，订单号：{order_sn}")
                        };
                        (
                            ShopPlanStatus::Succeeded,
                            result_text,
                            format!("自动兑换成功：{goods_name}"),
                        )
                    }
                    Ok(ShopExchangeOutcome::Verification { message }) => (
                        ShopPlanStatus::Verification,
                        message,
                        format!("自动兑换需人工验证：{goods_name}"),
                    ),
                    Ok(ShopExchangeOutcome::Failed { message }) => (
                        ShopPlanStatus::Failed,
                        message.clone(),
                        format!("自动兑换失败：{goods_name}（{message}）"),
                    ),
                    Ok(ShopExchangeOutcome::Unknown { message }) => (
                        ShopPlanStatus::Unknown,
                        message,
                        format!("自动兑换结果待确认：{goods_name}"),
                    ),
                    Err(error) => {
                        let message = format!("{error:#}");
                        (
                            ShopPlanStatus::Unknown,
                            message.clone(),
                            format!("自动兑换结果待确认：{goods_name}（{message}）"),
                        )
                    }
                };
                if this.transition_shop_plan(
                    &id,
                    ShopPlanStatus::Submitting,
                    next_status,
                    result_text,
                ) {
                    this.notice = notice_text;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_miyoushe(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let mut root = v_flex()
            .id("miyoushe-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(24.))
            .gap(px(14.))
            .child(page_header(
                "米游社",
                "米游社",
                "社区签到 · 米游币兑换中心",
                p,
                None,
            ));

        if self.miyoushe.tab != MiyousheTab::Accounts {
            root = root.child(self.render_account_strip(view, p));
        }
        root = root.child(self.render_tabs(view, p));

        let content = match self.miyoushe.tab {
            MiyousheTab::Community => self.render_community_tab(view, p),
            MiyousheTab::Shop => self.render_shop_tab(view, p),
            MiyousheTab::Accounts => self.render_accounts_tab(view, p),
        };
        root = root.child(animate_enter(
            v_flex().w_full().relative().child(content),
            ("miyoushe-tab-content", self.miyoushe.tab as usize),
            8.0,
            200,
        ));
        root.into_any_element()
    }

    fn render_account_strip(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let user = self.config.selected_user();
        let (status_text, status_bg, status_fg) = match user {
            None => ("未登录", p.orange_soft, p.orange),
            Some(user) if user.is_oversea => ("国际服账号", p.orange_soft, p.orange),
            Some(user) if !user.has_stoken() => ("已登录 · 缺少 SToken", p.chip_bg, p.muted),
            Some(_) => ("已登录", with_alpha(p.green, 0.14), p.green),
        };
        let view_switch = view.clone();
        let mut strip = card(p).p(px(12.)).child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .flex_wrap()
                .child(icon_tile(
                    IconName::UserRound,
                    p.accent_soft,
                    p.accent_bright,
                    32.,
                ))
                .child(
                    v_flex()
                        .gap(px(1.))
                        .flex_1()
                        .min_w(px(180.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.faint)
                                .child("当前米游社账号"),
                        )
                        .child(match user {
                            Some(user) => div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(format!(
                                    "{}  ·  米游社 ID {}",
                                    if user.nickname.is_empty() {
                                        "未命名账号"
                                    } else {
                                        user.nickname.as_str()
                                    },
                                    user.mid
                                )),
                            None => div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("尚未登录米游社账号"),
                        }),
                )
                .child(chip(status_text, status_bg, status_fg))
                .child(
                    Button::new("miyoushe-switch-account")
                        .label("账号管理")
                        .icon(IconName::UserRound)
                        .outline()
                        .compact()
                        .on_click(move |_, _, cx| {
                            view_switch.update(cx, |this, cx| {
                                this.open_account_manager_dialog(cx);
                            });
                        }),
                ),
        );
        if user
            .map(|user| !user.is_oversea && !user.has_stoken())
            .unwrap_or(false)
        {
            strip = strip.child(div().text_size(px(11.)).text_color(p.orange).child(
                "社区签到需要包含 SToken 的米游社扫码登录账号；当前账号仍可浏览与兑换商城商品。",
            ));
        }
        strip.into_any_element()
    }

    fn render_tabs(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let tab = |label: &'static str,
                   target: MiyousheTab,
                   active: bool,
                   id: &'static str,
                   view: Entity<AppView>|
         -> AnyElement {
            v_flex()
                .id(id)
                .cursor_pointer()
                .rounded(px(8.))
                .hover(move |style| style.bg(p.card_hover))
                .child(
                    div()
                        .px(px(14.))
                        .py(px(9.))
                        .text_size(px(13.5))
                        .when(active, |el| {
                            el.font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.accent_bright)
                        })
                        .when(!active, |el| el.text_color(p.muted))
                        .child(label),
                )
                .child(div().w_full().h(px(2.5)).rounded(px(999.)).bg(if active {
                    p.accent
                } else {
                    rgba(0x00000000)
                }))
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        this.miyoushe.tab = target;
                        match target {
                            MiyousheTab::Community => this.ensure_community_status(cx),
                            MiyousheTab::Shop => this.ensure_shop_loaded(cx),
                            MiyousheTab::Accounts => {}
                        }
                        cx.notify();
                    });
                })
                .into_any_element()
        };
        v_flex()
            .w_full()
            .gap(px(0.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(2.))
                    .child(tab(
                        "社区签到",
                        MiyousheTab::Community,
                        self.miyoushe.tab == MiyousheTab::Community,
                        "miyoushe-tab-community",
                        view.clone(),
                    ))
                    .child(tab(
                        "兑换中心",
                        MiyousheTab::Shop,
                        self.miyoushe.tab == MiyousheTab::Shop,
                        "miyoushe-tab-shop",
                        view.clone(),
                    ))
                    .child(tab(
                        "账号管理",
                        MiyousheTab::Accounts,
                        self.miyoushe.tab == MiyousheTab::Accounts,
                        "miyoushe-tab-accounts",
                        view.clone(),
                    )),
            )
            .child(div().w_full().h(px(1.)).bg(p.border))
            .into_any_element()
    }

    fn render_community_tab(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let user = self.config.selected_user();
        let state = &self.miyoushe.community;
        let has_user = user.is_some() && !user.map(|u| u.is_oversea).unwrap_or(false);
        let has_stoken = user
            .map(|u| !u.is_oversea && u.has_stoken())
            .unwrap_or(false);
        let signed = state.is_signed;
        let status_text = if state.status_loading {
            "正在查询签到状态…"
        } else {
            match signed {
                Some(true) => "今日已签到",
                Some(false) => "今日尚未签到",
                None => "尚未查询",
            }
        };
        let (status_bg, status_fg) = match signed {
            Some(true) => (with_alpha(p.green, 0.14), p.green),
            Some(false) => (p.orange_soft, p.orange),
            None => (p.chip_bg, p.muted),
        };
        let view_refresh = view.clone();
        let view_sign = view.clone();
        let view_auto = view.clone();
        let mut card_el = card(p)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(icon_tile(
                        IconName::MessagesSquare,
                        p.accent_soft,
                        p.accent_bright,
                        36.,
                    ))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(title("米游社社区签到", p))
                            .child(muted_text(
                                "在米游社原神板块每日打卡获取米游币，与游戏内签到相互独立。",
                                p,
                            )),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .flex_wrap()
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(160.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(p.faint)
                                    .child("今日社区签到状态"),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(status_text),
                                    )
                                    .child(chip(
                                        match signed {
                                            Some(true) => "已签到",
                                            Some(false) => "未签到",
                                            None => "未查询",
                                        },
                                        status_bg,
                                        status_fg,
                                    )),
                            )
                            .child(div().text_size(px(11.)).text_color(p.muted).child(
                                match user {
                                    Some(user) if !user.is_oversea => format!(
                                        "账号：{} · 米游社 ID {}",
                                        if user.nickname.is_empty() {
                                            "未命名账号"
                                        } else {
                                            user.nickname.as_str()
                                        },
                                        user.mid
                                    ),
                                    Some(_) => "当前为国际服账号，暂不支持社区签到".to_owned(),
                                    None => "登录米游社账号后可查询状态并签到".to_owned(),
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Button::new("community-refresh")
                                    .label("刷新状态")
                                    .icon(IconName::RefreshCw)
                                    .outline()
                                    .compact()
                                    .disabled(state.status_loading || state.busy)
                                    .on_click(move |_, _, cx| {
                                        view_refresh.update(cx, |this, cx| {
                                            this.refresh_community_status(cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("community-sign-in")
                                    .label(if signed == Some(true) {
                                        "今日已签到"
                                    } else if state.busy {
                                        "签到中…"
                                    } else {
                                        "立即社区签到"
                                    })
                                    .icon(IconName::CircleCheck)
                                    .primary()
                                    .compact()
                                    .disabled(
                                        state.busy
                                            || state.status_loading
                                            || !has_user
                                            || !has_stoken
                                            || signed == Some(true),
                                    )
                                    .on_click(move |_, _, cx| {
                                        view_sign.update(cx, |this, cx| {
                                            this.do_community_sign_in(cx);
                                        });
                                    }),
                            ),
                    ),
            );

        card_el = card_el.child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .px(px(12.))
                .py(px(9.))
                .rounded(px(12.))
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
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("打开程序时自动社区签到"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(p.muted)
                                .child("登录含 SToken 的国服账号后，启动程序或登录账号时自动完成社区签到，同一天不会重复执行。"),
                        ),
                )
                .child(
                    Switch::new("community-auto-sign-in")
                        .checked(self.config.auto_community_sign_in)
                        .small()
                        .on_click(move |value, _, cx| {
                            let value = *value;
                            view_auto.update(cx, |this, cx| {
                                this.config.auto_community_sign_in = value;
                                this.save_config();
                                if value {
                                    this.auto_community_sign_in(cx);
                                }
                                cx.notify();
                            });
                        }),
                ),
        );

        if !state.notice.is_empty() {
            let tone = if state.notice_error {
                NoticeTone::Error
            } else if state.busy {
                NoticeTone::Info
            } else {
                NoticeTone::Success
            };
            let (bg, fg) = notice_colors(tone, p);
            card_el = card_el.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(bg)
                    .child(icon(IconName::Info, 13., fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(12.))
                            .text_color(fg)
                            .child(state.notice.clone()),
                    ),
            );
        }

        if user.is_none() {
            card_el = card_el.child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.orange)
                    .child("请先前往「启动游戏 → 米游社账号」登录米游社账号。"),
            );
        } else if !has_stoken && has_user {
            card_el = card_el.child(div().text_size(px(11.5)).text_color(p.orange).child(
                "当前账号缺少 SToken：社区签到需要使用米游社扫码登录；重新扫码登录后再试。",
            ));
        }

        let tips = card(p)
            .child(title("说明", p))
            .child(muted_text(
                "· 社区签到是米游社原神板块打卡，成功后获得米游币，与游戏内签到互不影响。",
                p,
            ))
            .child(muted_text(
                "· 若签到提示需要安全验证，请打开米游社 App 完成验证后再点击签到。",
                p,
            ))
            .child(muted_text(
                "· 米游币可在「兑换中心」兑换原石、摩拉、周边等商品。",
                p,
            ));

        v_flex()
            .w_full()
            .gap(px(14.))
            .child(card_el)
            .child(tips)
            .into_any_element()
    }

    fn render_accounts_tab(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        self.render_account_management_content(view, p)
    }

    fn render_shop_tab(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let state = &self.miyoushe.shop;
        let filter_games = shop_filter_games(&state.games);
        let view_refresh = view.clone();
        let view_plans = view.clone();
        let plan_count = self.config.shop_plans.len();
        let mut filters = h_flex().items_center().gap(px(6.)).flex_wrap();
        for (index, game) in filter_games.iter().enumerate() {
            let active = state.selected_game == game.key;
            let key = game.key.clone();
            let view_filter = view.clone();
            filters = filters.child(
                h_flex()
                    .id(("shop-game-filter", index))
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
                    .child(game.name.clone())
                    .on_click(move |_, _, cx| {
                        view_filter.update(cx, |this, cx| {
                            this.select_shop_game(key.clone(), cx);
                        });
                    }),
            );
        }

        let pages = shop_total_pages(state.total);
        let mut controls = card(p).p(px(12.)).gap(px(8.)).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .flex_wrap()
                .child(filters)
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().text_size(px(11.5)).text_color(p.muted).child(format!(
                            "共 {} 件商品 · 第 {} / {} 页",
                            state.total,
                            state.page + 1,
                            pages
                        )))
                        .child(
                            Button::new("shop-plans-toggle")
                                .label(if state.show_plans {
                                    "返回商品".to_owned()
                                } else {
                                    format!("兑换计划（{plan_count}）")
                                })
                                .icon(if state.show_plans {
                                    IconName::ShoppingBag
                                } else {
                                    IconName::Clock
                                })
                                .outline()
                                .compact()
                                .on_click(move |_, _, cx| {
                                    view_plans.update(cx, |this, cx| {
                                        this.miyoushe.shop.show_plans =
                                            !this.miyoushe.shop.show_plans;
                                        if !this.miyoushe.shop.show_plans {
                                            this.miyoushe.shop.notice = None;
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("shop-refresh")
                                .label("刷新")
                                .icon(IconName::RefreshCw)
                                .outline()
                                .compact()
                                .disabled(state.loading)
                                .on_click(move |_, _, cx| {
                                    view_refresh.update(cx, |this, cx| this.refresh_shop(cx));
                                }),
                        ),
                ),
        );
        if !state.list_error.is_empty() {
            let (bg, fg) = notice_colors(NoticeTone::Error, p);
            controls = controls.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(bg)
                    .child(icon(IconName::Info, 13., fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(12.))
                            .text_color(fg)
                            .child(state.list_error.clone()),
                    ),
            );
        }

        let body = if state.show_plans {
            self.render_shop_plans(p, view)
        } else {
            h_flex()
                .w_full()
                .items_start()
                .gap(px(14.))
                .flex_wrap()
                .child(self.render_shop_list(view, p))
                .child(self.render_shop_detail(view, p))
                .into_any_element()
        };
        v_flex()
            .w_full()
            .gap(px(14.))
            .child(controls)
            .child(body)
            .into_any_element()
    }

    fn render_shop_plans(&self, p: Palette, view: &Entity<AppView>) -> AnyElement {
        let mut card_el = card(p)
            .gap(px(8.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(title("到点自动兑换计划", p))
                    .child(chip(
                        format!("{} 个计划", self.config.shop_plans.len()),
                        p.chip_bg,
                        p.accent2,
                    )),
            )
            .child(muted_text(
                "计划会在开售/补货前 25 秒自动预检，并在计划时间（北京时间）提交兑换；需要保持程序运行且账号登录有效。",
                p,
            ))
            .child(muted_text(
                "若提交过程中程序退出，计划会标记为「结果待确认」，请先到米游社官方兑换记录核对后再移除。",
                p,
            ));

        if self.config.shop_plans.is_empty() {
            card_el = card_el.child(h_flex().w_full().justify_center().py(px(24.)).child(
                muted_text(
                    "暂无自动兑换计划。可在商品详情中选择未开售/已售罄商品添加。",
                    p,
                ),
            ));
            return card_el.into_any_element();
        }

        let mut rows = v_flex().w_full().gap(px(8.));
        for (index, plan) in self.config.shop_plans.iter().enumerate() {
            let (status_bg, status_fg) = plan_status_colors(plan.status, p);
            let target_text = plan
                .target
                .as_ref()
                .map(|target| target.label.clone())
                .unwrap_or_else(|| "未选择兑换目标".to_owned());
            let plan_id = plan.id.clone();
            let view_resolve = view.clone();
            let view_remove = view.clone();
            let mut row = h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .p(px(10.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .size(px(32.))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(px(10.))
                        .bg(p.chip_bg)
                        .child(icon(IconName::Clock, 16., p.accent_bright)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(6.))
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(plan.goods_name.clone()),
                                )
                                .child(chip(plan.status.label(), status_bg, status_fg)),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.accent2)
                                .child(format!(
                                    "计划时间：{}（北京时间）",
                                    beijing_time(Some(plan.opens_at), "%Y-%m-%d %H:%M:%S")
                                )),
                        )
                        .child(div().text_size(px(11.)).text_color(p.muted).child(format!(
                            "账号：{} · 兑换到：{}",
                            plan.account_name, target_text
                        )))
                        .when(!plan.result.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(if plan.status == ShopPlanStatus::Failed {
                                        p.danger
                                    } else {
                                        p.muted
                                    })
                                    .child(format!("结果：{}", plan.result)),
                            )
                        }),
                );

            if plan.status == ShopPlanStatus::Unknown {
                row = row.child(
                    Button::new(("shop-plan-resolve", index))
                        .label("标记已核对")
                        .icon(IconName::CircleCheck)
                        .outline()
                        .compact()
                        .on_click(move |_, _, cx| {
                            view_resolve.update(cx, |this, cx| {
                                this.resolve_shop_plan(&plan_id, cx);
                            });
                        }),
                );
            }
            if !matches!(
                plan.status,
                ShopPlanStatus::Submitting | ShopPlanStatus::Unknown
            ) {
                let remove_id = plan.id.clone();
                row = row.child(
                    Button::new(("shop-plan-remove", index))
                        .label("移除")
                        .icon(IconName::Trash)
                        .outline()
                        .danger()
                        .compact()
                        .on_click(move |_, _, cx| {
                            view_remove.update(cx, |this, cx| {
                                this.remove_shop_plan(&remove_id, cx);
                            });
                        }),
                );
            }
            rows = rows.child(row);
        }
        card_el = card_el.child(rows);

        if let Some(notice) = &self.miyoushe.shop.notice {
            let (bg, fg) = notice_colors(notice.tone, p);
            card_el = card_el.child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(7.))
                    .p(px(9.))
                    .rounded(px(10.))
                    .bg(bg)
                    .child(icon(IconName::Info, 13., fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(11.5))
                            .text_color(fg)
                            .child(notice.text.clone()),
                    ),
            );
        }
        card_el.into_any_element()
    }

    fn render_shop_list(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let state = &self.miyoushe.shop;
        let pages = shop_total_pages(state.total);
        let view_prev = view.clone();
        let view_next = view.clone();
        let pager = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pt(px(2.))
            .child(div().text_size(px(11.5)).text_color(p.muted).child(
                if state.loading && state.goods.is_empty() {
                    "正在加载商品列表…".to_owned()
                } else {
                    format!("共 {} 件商品 · 每页 {} 件", state.total, SHOP_PAGE_SIZE)
                },
            ))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Button::new("shop-prev-page")
                            .label("上一页")
                            .icon(IconName::ChevronLeft)
                            .outline()
                            .compact()
                            .disabled(state.loading || state.page == 0)
                            .on_click(move |_, _, cx| {
                                view_prev.update(cx, |this, cx| this.change_shop_page(-1, cx));
                            }),
                    )
                    .child(
                        Button::new("shop-next-page")
                            .label("下一页")
                            .icon(IconName::ChevronRight)
                            .outline()
                            .compact()
                            .disabled(state.loading || state.page + 1 >= pages)
                            .on_click(move |_, _, cx| {
                                view_next.update(cx, |this, cx| this.change_shop_page(1, cx));
                            }),
                    ),
            );

        let mut list_card = card(p).flex_1().min_w(px(430.)).gap(px(8.)).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(title("米游币兑换中心", p))
                .child(chip(format!("共 {} 件", state.total), p.chip_bg, p.accent2)),
        );

        if state.loading && state.goods.is_empty() {
            list_card = list_card.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(28.))
                    .child(muted_text("正在加载商品列表…", p)),
            );
        } else if state.goods.is_empty() {
            list_card = list_card.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(28.))
                    .child(muted_text("这个分区暂时没有商品。", p)),
            );
        } else {
            let mut grid = h_flex().w_full().flex_wrap().gap(px(8.));
            for (index, goods) in state.goods.iter().enumerate() {
                let selected = state.selected_id.as_deref() == Some(goods.id.as_str());
                let goods_id = goods.id.clone();
                let view_goods = view.clone();
                let (status_label, _) = goods_status(goods);
                let (status_bg, status_fg) = status_chip_style(goods, p);
                let sub_line = match goods.next_opening() {
                    Some(opening) => format!(
                        "{} · 下次 {}（北京时间）",
                        goods.stock_text(),
                        beijing_time(Some(opening), "%m-%d %H:%M")
                    ),
                    None => goods.stock_text(),
                };
                grid = grid.child(
                    h_flex()
                        .id(("shop-goods", index))
                        .flex_1()
                        .min_w(px(226.))
                        .items_center()
                        .gap(px(9.))
                        .p(px(10.))
                        .rounded(px(12.))
                        .cursor_pointer()
                        .border_1()
                        .when(selected, |el| el.bg(p.accent_soft).border_color(p.accent))
                        .when(!selected, |el| el.bg(p.card_alt).border_color(p.border))
                        .hover(move |style| {
                            style.border_color(p.border_strong).bg(if selected {
                                p.accent_soft
                            } else {
                                p.card_hover
                            })
                        })
                        .child(goods_icon(goods, 42., p))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(goods.name.clone()),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .flex_wrap()
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.accent2)
                                                .child(format!("{} 米游币", goods.price)),
                                        )
                                        .child(chip(status_label, status_bg, status_fg)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(p.faint)
                                        .child(sub_line),
                                ),
                        )
                        .on_click(move |_, _, cx| {
                            view_goods.update(cx, |this, cx| {
                                this.select_shop_goods(goods_id.clone(), cx);
                            });
                        }),
                );
            }
            list_card = list_card.child(grid);
        }
        list_card = list_card.child(pager);
        list_card.into_any_element()
    }

    fn render_shop_detail(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let state = &self.miyoushe.shop;
        let mut detail_card = card(p).w(px(340.)).flex_shrink_0().gap(px(9.)).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(title("商品详情", p))
                .when_some(state.detail.as_ref(), |el, detail| {
                    let view_link = view.clone();
                    let goods_id = detail.id.clone();
                    el.child(
                        Button::new("shop-official-link")
                            .label("官方商品页")
                            .icon(IconName::ExternalLink)
                            .ghost()
                            .compact()
                            .on_click(move |_, _, cx| {
                                let url = miyoushe::official_shop_url(Some(&goods_id));
                                view_link.update(cx, |this, cx| {
                                    this.open_external_link(&url, cx);
                                });
                            }),
                    )
                }),
        );

        if state.detail_loading {
            detail_card = detail_card.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(24.))
                    .child(muted_text("正在加载商品详情…", p)),
            );
            return detail_card.into_any_element();
        }
        if !state.detail_error.is_empty() {
            let (bg, fg) = notice_colors(NoticeTone::Error, p);
            let view_retry = view.clone();
            detail_card = detail_card.child(
                v_flex()
                    .w_full()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(px(10.))
                    .bg(bg)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(fg)
                            .child(state.detail_error.clone()),
                    )
                    .child(
                        Button::new("shop-detail-retry")
                            .label("重试")
                            .icon(IconName::RefreshCw)
                            .outline()
                            .compact()
                            .on_click(move |_, _, cx| {
                                view_retry.update(cx, |this, cx| this.load_selected_detail(cx));
                            }),
                    ),
            );
            return detail_card.into_any_element();
        }
        let Some(detail) = state.detail.as_ref() else {
            detail_card = detail_card.child(
                h_flex()
                    .w_full()
                    .justify_center()
                    .py(px(26.))
                    .child(muted_text("选择左侧商品查看详情与兑换。", p)),
            );
            return detail_card.into_any_element();
        };

        let (status_label, _) = goods_status(detail);
        let (status_bg, status_fg) = status_chip_style(detail, p);
        detail_card = detail_card.child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .child(goods_icon(detail, 56., p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(detail.name.clone()),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(5.))
                                .flex_wrap()
                                .child(chip(detail.type_label(), p.chip_bg, p.muted))
                                .child(chip(detail.game_label(), p.chip_bg, p.muted))
                                .child(chip(status_label, status_bg, status_fg)),
                        ),
                ),
        );
        detail_card = detail_card.child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent2)
                        .child(format!("{} 米游币", detail.price)),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .child(detail.stock_text()),
                ),
        );

        let mut info_lines = Vec::new();
        if let Some(start) = detail.sale_start {
            info_lines.push(format!(
                "开始兑换：{}（北京时间）",
                beijing_time(Some(start), "%Y-%m-%d %H:%M")
            ));
        }
        if let Some(restock) = detail.restock {
            let quantity = if detail.restock_quantity > 0 {
                format!("，本批 {} 件", detail.restock_quantity)
            } else {
                String::new()
            };
            info_lines.push(format!(
                "下次开售/补货：{}（北京时间）{}",
                beijing_time(Some(restock), "%Y-%m-%d %H:%M"),
                quantity
            ));
        }
        if let Some(end) = detail.end {
            info_lines.push(format!(
                "兑换截止：{}（北京时间）",
                beijing_time(Some(end), "%Y-%m-%d %H:%M")
            ));
        }
        if !info_lines.is_empty() {
            let mut info_box = v_flex()
                .w_full()
                .gap(px(2.))
                .p(px(9.))
                .rounded(px(10.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border);
            for line in info_lines {
                info_box = info_box.child(div().text_size(px(11.)).text_color(p.muted).child(line));
            }
            detail_card = detail_card.child(info_box);
        }

        let plain_detail = {
            let details = miyoushe::strip_html(&detail.details);
            if details.is_empty() {
                detail.description.clone()
            } else {
                details
            }
        };
        if !plain_detail.is_empty() {
            detail_card = detail_card.child(
                div()
                    .w_full()
                    .p(px(9.))
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.5))
                    .text_color(p.muted)
                    .child(plain_detail),
            );
        }

        let user = self.config.selected_user();
        let logged_in = user
            .map(|user| !user.is_oversea && !user.aid.is_empty())
            .unwrap_or(false);

        if detail.account_limit_reached {
            detail_card = detail_card.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(7.))
                    .p(px(9.))
                    .rounded(px(10.))
                    .bg(p.orange_soft)
                    .child(icon(IconName::Info, 13., p.orange))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(11.5))
                            .text_color(p.orange)
                            .child("该账号已达到此商品的限兑次数。"),
                    ),
            );
        } else if !detail.supports_exchange() {
            detail_card = detail_card.child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.muted)
                    .child("此商品需在米游社官方商城兑换，可通过上方「官方商品页」前往。"),
            );
        } else if logged_in {
            if !state.targets_error.is_empty() {
                let (bg, fg) = notice_colors(NoticeTone::Error, p);
                detail_card = detail_card.child(
                    div()
                        .w_full()
                        .p(px(9.))
                        .rounded(px(10.))
                        .bg(bg)
                        .text_size(px(11.5))
                        .text_color(fg)
                        .child(state.targets_error.clone()),
                );
            } else if state.targets.is_empty() {
                detail_card =
                    detail_card.child(div().text_size(px(11.5)).text_color(p.orange).child(
                        if detail.requires_address() {
                            "未找到可用的收货地址，请先在米游社 App 中添加并重试。"
                        } else {
                            "未找到可用的绑定角色，请先在米游社 App 中确认绑定后重试。"
                        },
                    ));
            } else {
                detail_card = detail_card.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .child("兑换到"),
                );
                let mut targets_row = h_flex().w_full().items_center().gap(px(6.)).flex_wrap();
                for (index, target) in state.targets.iter().enumerate() {
                    let active = state.selected_target == Some(index);
                    let view_target = view.clone();
                    targets_row = targets_row.child(
                        h_flex()
                            .id(("shop-target", index))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(9.))
                            .cursor_pointer()
                            .text_size(px(11.5))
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
                            .child(target.label.clone())
                            .on_click(move |_, _, cx| {
                                view_target.update(cx, |this, cx| {
                                    this.select_shop_target(index, cx);
                                });
                            }),
                    );
                }
                detail_card = detail_card.child(targets_row);
            }

            let now = Utc::now().timestamp();
            if let Some(opens_at) = detail.next_opening().filter(|time| *time > now) {
                if !detail.account_limit_reached
                    && detail.supports_exchange()
                    && !state.targets.is_empty()
                {
                    let account_mid = user.map(|u| u.mid.as_str()).unwrap_or("");
                    let duplicate = self.config.shop_plans.iter().any(|plan| {
                        plan.account_mid == account_mid
                            && plan.goods_id == detail.id
                            && plan.opens_at == opens_at
                            && matches!(
                                plan.status,
                                ShopPlanStatus::Pending
                                    | ShopPlanStatus::Submitting
                                    | ShopPlanStatus::Unknown
                            )
                    });
                    let view_plan = view.clone();
                    detail_card = detail_card.child(
                        v_flex()
                            .w_full()
                            .gap(px(7.))
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(p.accent_soft)
                            .border_1()
                            .border_color(with_alpha(p.accent, 0.35))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.accent_bright)
                                    .child(format!(
                                        "下次开售/补货：{}（北京时间）",
                                        beijing_time(Some(opens_at), "%Y-%m-%d %H:%M:%S")
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(p.muted)
                                    .child("可提前添加到点自动兑换计划：开售前 25 秒自动预检，到点自动提交；需要保持程序运行。"),
                            )
                            .child(
                                Button::new("shop-add-plan")
                                    .label(if duplicate {
                                        "已添加兑换计划"
                                    } else {
                                        "添加到点自动兑换"
                                    })
                                    .icon(IconName::Clock)
                                    .primary()
                                    .compact()
                                    .disabled(duplicate || state.exchange_busy)
                                    .on_click(move |_, _, cx| {
                                        view_plan.update(cx, |this, cx| {
                                            this.add_shop_plan(cx);
                                        });
                                    }),
                            ),
                    );
                }
            }

            if detail.is_available() && !detail.account_limit_reached && !state.targets.is_empty() {
                let view_exchange = view.clone();
                if state.confirm_exchange {
                    let target_label = state
                        .selected_target
                        .and_then(|index| state.targets.get(index))
                        .map(|target| target.label.clone())
                        .unwrap_or_default();
                    let view_cancel = view.clone();
                    detail_card = detail_card.child(
                        v_flex()
                            .w_full()
                            .gap(px(7.))
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(p.orange_soft)
                            .border_1()
                            .border_color(with_alpha(p.orange, 0.5))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!("确认兑换：{} × 1", detail.name)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.orange)
                                    .child(format!("将消耗 {} 米游币", detail.price)),
                            )
                            .child(div().text_size(px(11.5)).text_color(p.muted).child(format!(
                                "兑换到：{} · {}",
                                user.map(|u| u.nickname.as_str()).unwrap_or("当前账号"),
                                target_label
                            )))
                            .child(
                                div().text_size(px(10.5)).text_color(p.faint).child(
                                    "提交后将立即扣除米游币，请确认商品、账号与收货信息无误。",
                                ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        Button::new("shop-exchange-confirm")
                                            .label(if state.exchange_busy {
                                                "提交中…"
                                            } else {
                                                "确认兑换"
                                            })
                                            .icon(IconName::CircleCheck)
                                            .primary()
                                            .compact()
                                            .disabled(state.exchange_busy)
                                            .on_click(move |_, _, cx| {
                                                view_exchange.update(cx, |this, cx| {
                                                    this.do_shop_exchange(cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("shop-exchange-cancel")
                                            .label("取消")
                                            .outline()
                                            .compact()
                                            .disabled(state.exchange_busy)
                                            .on_click(move |_, _, cx| {
                                                view_cancel.update(cx, |this, cx| {
                                                    this.miyoushe.shop.confirm_exchange = false;
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    );
                } else {
                    let view_confirm = view.clone();
                    detail_card = detail_card.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Button::new("shop-exchange-now")
                                    .label(if state.exchange_busy {
                                        "提交中…"
                                    } else {
                                        "立即兑换"
                                    })
                                    .icon(IconName::CircleCheck)
                                    .primary()
                                    .disabled(state.exchange_busy)
                                    .on_click(move |_, _, cx| {
                                        view_confirm.update(cx, |this, cx| {
                                            this.miyoushe.shop.confirm_exchange = true;
                                            this.miyoushe.shop.notice = None;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(p.faint)
                                    .child("每次兑换 1 件，提交前会再次确认"),
                            ),
                    );
                }
            } else if !detail.is_available() && !detail.account_limit_reached {
                detail_card =
                    detail_card.child(div().text_size(px(11.5)).text_color(p.orange).child(
                        format!(
                            "当前不可兑换：{}。可等待补货/开售后再试。",
                            detail.stock_text()
                        ),
                    ));
            }
        } else {
            detail_card = detail_card.child(div().text_size(px(11.5)).text_color(p.orange).child(
                if user.map(|u| u.is_oversea).unwrap_or(false) {
                    "兑换中心仅支持国服米游社账号。"
                } else {
                    "登录米游社账号后可选择兑换角色/收货地址并提交兑换。"
                },
            ));
        }

        if let Some(notice) = &state.notice {
            let (bg, fg) = notice_colors(notice.tone, p);
            detail_card = detail_card.child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(7.))
                    .p(px(9.))
                    .rounded(px(10.))
                    .bg(bg)
                    .child(icon(IconName::Info, 13., fg))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(11.5))
                            .text_color(fg)
                            .child(notice.text.clone()),
                    ),
            );
        }

        let view_history = view.clone();
        detail_card = detail_card.child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .flex_wrap()
                .child(
                    Button::new("shop-history-link")
                        .label("官方兑换记录")
                        .icon(IconName::ExternalLink)
                        .ghost()
                        .compact()
                        .on_click(move |_, _, cx| {
                            let url = miyoushe::official_shop_url(None);
                            view_history.update(cx, |this, cx| {
                                this.open_external_link(&url, cx);
                            });
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.faint)
                        .child("数据来自米游社兑换中心"),
                ),
        );

        detail_card.into_any_element()
    }
}

fn goods_icon(goods: &ShopGoods, size: f32, p: Palette) -> AnyElement {
    let mut tile = div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(size * 0.24))
        .bg(p.chip_bg)
        .border_1()
        .border_color(p.border)
        .overflow_hidden()
        .child(
            h_flex()
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .items_center()
                .justify_center()
                .child(icon(IconName::Gift, size * 0.45, p.faint)),
        );
    if !goods.icon.trim().is_empty() {
        tile = tile.child(
            img(ImageSource::from(goods.icon.clone()))
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .object_fit(ObjectFit::Contain),
        );
    }
    tile.into_any_element()
}
