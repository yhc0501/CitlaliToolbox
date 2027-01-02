use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config::HostedUser;
use crate::hoyolab;

use super::theme::Palette;
use super::widgets::*;
use super::AppView;

#[derive(Clone)]
pub(super) struct QrLoginUi {
    ticket: String,
    url: String,
    status: String,
    matrix: Vec<bool>,
    width: usize,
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

pub(super) struct AccountState {
    pub(super) qr_login: Option<QrLoginUi>,
    pub(super) login_status: String,
    pub(super) login_busy: bool,
    pub(super) login_epoch: u64,
    pub(super) show_cookie_input: bool,
    pub(super) cookie_input: Entity<InputState>,
    /// 其他页面通过弹窗展示账号管理；「米游社 → 账号管理」仍为完整页面入口
    pub(super) manager_open: bool,
}

impl AccountState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppView>) -> Self {
        let cookie_input: Entity<InputState> = cx.new(|cx| {
            InputState::new(window, cx).placeholder("粘贴米游社 Cookie（包含 stoken、stuid、mid）")
        });
        Self {
            qr_login: None,
            login_status: String::new(),
            login_busy: false,
            login_epoch: 0,
            show_cookie_input: false,
            cookie_input,
            manager_open: false,
        }
    }
}

impl AppView {
    fn apply_user_login(&mut self, user: HostedUser, cx: &mut Context<Self>) {
        let nickname = user.nickname.clone();
        let role_count = user.roles.len();
        let has_stoken = user.has_stoken();
        let user_key = format!("{}:{}", user.mid, user.aid);
        self.config.community_sign_in_last_failure.remove(&user_key);
        self.config.upsert_user(user);
        self.account.qr_login = None;
        self.account.login_busy = false;
        self.account.show_cookie_input = false;
        self.account.login_status = if role_count == 0 {
            format!("已登录米游社账号：{nickname}（该账号下未找到原神角色）")
        } else if !has_stoken {
            format!(
                "已登录米游社账号：{nickname}（当前登录方式未提供 SToken，无法使用启动游戏自动登录；如需自动登录请使用「米游社扫码登录」重新登录）"
            )
        } else {
            format!("已登录米游社账号：{nickname}")
        };
        self.notice = self.account.login_status.clone();
        self.save_config();
        self.load_sign_info(cx);
        self.reset_daily_note_for_selection(cx);
        self.auto_sign_in(cx);
        self.auto_community_sign_in(cx);
    }

    fn start_qr_login(&mut self, cx: &mut Context<Self>) {
        self.account.login_epoch += 1;
        let epoch = self.account.login_epoch;
        self.account.login_busy = true;
        self.account.show_cookie_input = false;
        self.account.qr_login = None;
        self.account.login_status = "正在获取登录二维码…".to_owned();
        self.notice = self.account.login_status.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let created = cx
                .background_spawn(async { hoyolab::create_qr_login() })
                .await;
            let (ticket, url) = match created {
                Ok(login) => (login.ticket, login.url),
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.account.login_epoch == epoch {
                            this.account.login_busy = false;
                            this.account.login_status = format!("获取登录二维码失败: {error}");
                            this.notice = this.account.login_status.clone();
                            cx.notify();
                        }
                    });
                    return;
                }
            };
            let Some((width, matrix)) = qr_matrix(&url) else {
                let _ = this.update(cx, |this, cx| {
                    if this.account.login_epoch == epoch {
                        this.account.login_busy = false;
                        this.account.login_status = "生成登录二维码失败，请重试".to_owned();
                        this.notice = this.account.login_status.clone();
                        cx.notify();
                    }
                });
                return;
            };
            let shown = this
                .update(cx, |this, cx| {
                    if this.account.login_epoch != epoch {
                        return false;
                    }
                    let status = "请使用米游社 App 扫码登录".to_owned();
                    this.account.qr_login = Some(QrLoginUi {
                        ticket: ticket.clone(),
                        url: url.clone(),
                        status: status.clone(),
                        matrix,
                        width,
                    });
                    this.account.login_status = status;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !shown {
                return;
            }

            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let active = this
                    .update(cx, |this, _cx| {
                        this.account.login_epoch == epoch && this.account.qr_login.is_some()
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
                            if this.account.login_epoch != epoch {
                                return;
                            }
                            let status = "已扫码，请在手机上确认登录".to_owned();
                            if let Some(qr) = &mut this.account.qr_login {
                                qr.status = status.clone();
                            }
                            this.account.login_status = status;
                            cx.notify();
                        });
                    }
                    Ok(hoyolab::QrQueryResult::Expired) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.account.login_epoch != epoch {
                                return;
                            }
                            this.account.login_busy = false;
                            this.account.qr_login = None;
                            this.account.login_status = "二维码已过期，请重新获取".to_owned();
                            this.notice = this.account.login_status.clone();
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
                            if this.account.login_epoch != epoch {
                                return;
                            }
                            let status = "已确认登录，正在获取账号信息…".to_owned();
                            if let Some(qr) = &mut this.account.qr_login {
                                qr.status = status.clone();
                            }
                            this.account.login_status = status;
                            cx.notify();
                        });
                        let completed = cx
                            .background_spawn(async move {
                                hoyolab::complete_login(mid, aid, stoken, account_name)
                            })
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            if this.account.login_epoch != epoch {
                                return;
                            }
                            match completed {
                                Ok(user) => this.apply_user_login(user, cx),
                                Err(error) => {
                                    this.account.login_busy = false;
                                    this.account.login_status = format!("登录失败: {error}");
                                    this.notice = this.account.login_status.clone();
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(error) => {
                        let _ = this.update(cx, |this, cx| {
                            if this.account.login_epoch != epoch {
                                return;
                            }
                            this.account.login_busy = false;
                            this.account.qr_login = None;
                            this.account.login_status = format!("查询登录状态失败: {error}");
                            this.notice = this.account.login_status.clone();
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn start_web_login(&mut self, cx: &mut Context<Self>) {
        self.account.login_epoch += 1;
        let epoch = self.account.login_epoch;
        self.account.login_busy = true;
        self.account.qr_login = None;
        self.account.show_cookie_input = false;
        self.account.login_status = "正在打开米游社网页登录…".to_owned();
        self.notice = self.account.login_status.clone();
        cx.notify();

        let data_dir = self.data_dir();
        cx.spawn(async move |this, cx| {
            let dir = data_dir.join("WebView2Login");
            let cookies = cx
                .background_spawn(async move {
                    crate::win::webview::login(&dir, Duration::from_secs(300))
                })
                .await;
            let result = match cookies {
                Ok(cookies) => cx
                    .background_spawn(async move { hoyolab::login_from_web_cookies(&cookies) })
                    .await,
                Err(error) => Err(error),
            };
            let _ = this.update(cx, |this, cx| {
                if this.account.login_epoch != epoch {
                    return;
                }
                match result {
                    Ok(user) => this.apply_user_login(user, cx),
                    Err(error) => {
                        this.account.login_busy = false;
                        this.account.login_status = format!("网页登录失败: {error}");
                        this.notice = this.account.login_status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel_qr_login(&mut self, cx: &mut Context<Self>) {
        self.account.login_epoch += 1;
        self.account.login_busy = false;
        self.account.qr_login = None;
        self.account.login_status = "已取消登录".to_owned();
        self.notice = self.account.login_status.clone();
        cx.notify();
    }

    fn submit_cookie_login(&mut self, cx: &mut Context<Self>) {
        let input = self.account.cookie_input.read(cx).value().to_string();
        if input.trim().is_empty() {
            self.notice = "请先粘贴米游社 Cookie".to_owned();
            cx.notify();
            return;
        }
        self.account.login_epoch += 1;
        let epoch = self.account.login_epoch;
        self.account.login_busy = true;
        self.account.qr_login = None;
        self.account.login_status = "正在校验账号信息…".to_owned();
        self.notice = self.account.login_status.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { hoyolab::login_from_cookie(&input) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.account.login_epoch != epoch {
                    return;
                }
                match result {
                    Ok(user) => this.apply_user_login(user, cx),
                    Err(error) => {
                        this.account.login_busy = false;
                        this.account.login_status = format!("登录失败: {error}");
                        this.notice = this.account.login_status.clone();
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
        self.sign.info = None;
        self.sign.info_key.clear();
        self.sign.status.clear();
        self.account.login_status = if name.is_empty() {
            "已退出米游社账号".to_owned()
        } else {
            format!("已退出账号：{name}")
        };
        self.notice = self.account.login_status.clone();
        self.save_config();
        self.load_sign_info(cx);
        self.reset_daily_note_for_selection(cx);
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
        self.sign.info = None;
        self.sign.info_key.clear();
        self.save_config();
        self.load_sign_info(cx);
        self.reset_daily_note_for_selection(cx);
    }

    fn select_account_role(&mut self, game_uid: &str, cx: &mut Context<Self>) {
        self.config.selected_game_uid = game_uid.to_owned();
        self.sign.info = None;
        self.sign.info_key.clear();
        self.save_config();
        self.load_sign_info(cx);
        self.reset_daily_note_for_selection(cx);
    }

    /// 其他页面通过弹窗展示账号管理，不切换当前页面。
    pub(super) fn open_account_manager_dialog(&mut self, cx: &mut Context<Self>) {
        self.account.manager_open = true;
        cx.notify();
    }

    /// 「米游社 → 账号管理」完整页面与其他页面弹窗共用的账号管理内容。
    pub(super) fn render_account_management_content(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
        self.render_account_manager_card(view, p)
    }

    /// 其他页面触发的账号管理弹窗，内容与「米游社 → 账号管理」完整页面一致。
    pub(super) fn render_account_manager_dialog(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
        let view_close = view.clone();
        let view_done = view.clone();
        let panel = v_flex()
            .w(px(760.))
            .h(px(740.))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .overflow_hidden()
            .rounded(px(18.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
            .shadow(vec![
                BoxShadow::new(px(0.), px(18.), p.shadow.into()).blur_radius(px(40.))
            ])
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .px(px(18.))
                    .py(px(13.))
                    .child(icon_tile(
                        IconName::UserCog,
                        p.accent_soft,
                        p.accent_bright,
                        34.,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child("账号管理"),
                    )
                    .child(
                        Button::new("account-modal-close")
                            .label("关闭")
                            .icon(IconName::X)
                            .ghost()
                            .compact()
                            .on_click(move |_, _, cx| {
                                view_close.update(cx, |this, cx| {
                                    this.account.manager_open = false;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(p.border))
            .child(
                v_flex()
                    .id("account-modal-scroll")
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p(px(18.))
                    .gap(px(14.))
                    .child(self.render_account_management_content(view, p)),
            )
            .child(div().w_full().h(px(1.)).bg(p.border))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(18.))
                    .py(px(10.))
                    .child(
                        Button::new("account-modal-done")
                            .label("完成")
                            .icon(IconName::CircleCheck)
                            .primary()
                            .compact()
                            .on_click(move |_, _, cx| {
                                view_done.update(cx, |this, cx| {
                                    this.account.manager_open = false;
                                    cx.notify();
                                });
                            }),
                    ),
            );
        let overlay = h_flex()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .occlude()
            .items_center()
            .justify_center()
            .bg(rgba(0x0A0714A6))
            .child(animate_enter(panel, "account-manager-dialog", 12.0, 180));
        animate_fade(overlay, "account-manager-dialog-overlay", 140)
    }

    /// 其他页面使用的账号摘要条：只展示当前账号/角色，账号与角色管理通过弹窗打开。
    pub(super) fn render_account_quick_strip(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
        let user = self.config.selected_user();
        let role = self.config.selected_role();
        let view_manage = view.clone();
        let title_text = match (user, role) {
            (Some(user), Some(role)) => format!("{} · {}", user.nickname, role.nickname),
            (Some(user), None) => user.nickname.clone(),
            _ => "尚未登录米游社账号".to_owned(),
        };

        let detail = match (user, role) {
            (Some(_), Some(role)) => format!(
                "UID {} · {} · {}",
                role.game_uid,
                if role.region_name.is_empty() {
                    role.region.as_str()
                } else {
                    role.region_name.as_str()
                },
                if role.is_oversea() { "国际服" } else { "国服" }
            ),
            (Some(user), None) => format!("米游社 ID {}", user.mid),
            _ => "登录后可切换账号与角色、扫码登录或手动输入 Cookie".to_owned(),
        };
        card(p)
            .p(px(12.))
            .child(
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
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(title_text),
                            )
                            .child(div().text_size(px(11.)).text_color(p.muted).child(detail)),
                    )
                    .child(
                        Button::new("account-quick-manage")
                            .label(if user.is_some() {
                                "管理账号与角色"
                            } else {
                                "登录 / 管理账号"
                            })
                            .icon(IconName::UserCog)
                            .outline()
                            .compact()
                            .on_click(move |_, _, cx| {
                                view_manage.update(cx, |this, cx| {
                                    this.open_account_manager_dialog(cx);
                                });
                            }),
                    ),
            )
            .into_any_element()
    }

    /// 完整的米游社账号与角色管理面板（统一展示在「米游社 → 账号管理」）。
    pub(super) fn render_account_manager_card(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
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
                        .child(title("米游社账号与角色", p)),
                )
                .when(self.account.login_busy, |el| {
                    el.child(chip("处理中…", p.accent_soft, p.accent_bright))
                }),
        );

        if let Some(qr) = &self.account.qr_login {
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
                                        view_refresh.update(cx, |this, cx| this.start_qr_login(cx));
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
                                this.account.login_status = format!("已切换账号：{nickname}");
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
                                        .disabled(self.account.login_busy)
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
                        let label = format!("{} · {} · Lv.{}", role.nickname, region, role.level);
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

        if let Some(sign_box) = self.render_sign_box(view, p) {
            el = el.child(sign_box);
        }

        if self.account.show_cookie_input {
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
                            .child(Input::new(&self.account.cookie_input).w_full()),
                    )
                    .child(
                        Button::new("cookie-login")
                            .label("登录")
                            .primary()
                            .disabled(self.account.login_busy)
                            .on_click(move |_, _, cx| {
                                view_submit.update(cx, |this, cx| this.submit_cookie_login(cx));
                            }),
                    ),
            );
        }

        if self.account.qr_login.is_none() {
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
                            .disabled(self.account.login_busy)
                            .on_click(move |_, _, cx| {
                                view_qr.update(cx, |this, cx| this.start_qr_login(cx));
                            }),
                    )
                    .child(
                        Button::new("account-web-login")
                            .label("网页登录")
                            .icon(IconName::Globe)
                            .outline()
                            .disabled(self.account.login_busy)
                            .on_click({
                                let view_web = view.clone();
                                move |_, _, cx| {
                                    view_web.update(cx, |this, cx| this.start_web_login(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("account-cookie-toggle")
                            .label(if self.account.show_cookie_input {
                                "收起手动输入"
                            } else {
                                "手动输入 Cookie"
                            })
                            .icon(IconName::LogIn)
                            .outline()
                            .on_click(move |_, _, cx| {
                                view_toggle.update(cx, |this, cx| {
                                    this.account.show_cookie_input =
                                        !this.account.show_cookie_input;
                                    cx.notify();
                                });
                            }),
                    ),
            );
        }

        if !self.account.login_status.is_empty() {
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
                            .child(self.account.login_status.clone()),
                    ),
            );
        }

        el.into_any_element()
    }
}
