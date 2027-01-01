use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::gacha::api;
use crate::gacha::db::Database;
use crate::gacha::query;
use crate::gacha::uigf;
use crate::hoyolab;
use crate::paths;

use super::super::theme::Palette;
use super::super::widgets::*;
use super::super::AppView;

impl AppView {
    pub(super) fn refresh_stoken(&mut self, cx: &mut Context<Self>) {
        if self.gacha.refreshing {
            return;
        }
        let Some(user) = self.config.selected_user().cloned() else {
            self.notice = "请先登录米游社账号".to_owned();
            cx.notify();
            return;
        };
        let Some(role) = self.config.selected_role().cloned() else {
            self.notice = "所选米游社账号下没有可用的原神角色".to_owned();
            cx.notify();
            return;
        };
        if role.is_oversea() {
            self.notice =
                "国际服账号暂不支持通过米游社账号刷新，请使用游戏内刷新或手动链接".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.gacha.aggressive;
        self.gacha.refreshing = true;
        self.gacha.status = "正在通过米游社账号刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = hoyolab::gacha_query_for_role(&user, &role)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gacha.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha.status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha.status = format!("刷新失败: {error}");
                        this.notice = this.gacha.status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_webcache(&mut self, cx: &mut Context<Self>) {
        if self.gacha.refreshing {
            return;
        }
        let Some(info) = self.launch.game_info.clone() else {
            self.notice = "请先设置有效的游戏路径".to_owned();
            cx.notify();
            return;
        };
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.gacha.aggressive;
        self.gacha.refreshing = true;
        self.gacha.status = "正在读取游戏记录并刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = query::webcache_query(&info.exe_path)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gacha.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha.status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha.status = format!("刷新失败: {error}");
                        this.notice = this.gacha.status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_manual(&mut self, url: String, cx: &mut Context<Self>) {
        if self.gacha.refreshing {
            return;
        }
        if url.trim().is_empty() {
            self.notice = "请先粘贴祈愿历史记录页面的链接".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let lazy = !self.gacha.aggressive;
        self.gacha.refreshing = true;
        self.gacha.status = "正在使用链接刷新祈愿记录…".to_owned();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let query = query::manual_query(&url)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let outcome = api::refresh_gacha(&mut db, &metadata, &query, lazy, |_| {});
                    Ok::<api::RefreshOutcome, anyhow::Error>(outcome)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gacha.refreshing = false;
                match result {
                    Ok(outcome) => {
                        this.gacha.status = outcome.message.clone();
                        this.notice = outcome.message;
                        this.reload_gacha();
                    }
                    Err(error) => {
                        this.gacha.status = format!("刷新失败: {error}");
                        this.notice = this.gacha.status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn import_uigf(&mut self, cx: &mut Context<Self>) {
        if self.gacha.refreshing {
            return;
        }
        let data_dir = self.data_dir();
        self.gacha.refreshing = true;
        self.gacha.status = "正在导入记录文件…".to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let Some(path) = rfd::FileDialog::new()
                        .add_filter("记录文件", &["json"])
                        .pick_file()
                    else {
                        return Ok(None);
                    };
                    let text = std::fs::read_to_string(&path)?;
                    let mut db = Database::open(&paths::database_path(&data_dir))?;
                    let summary = uigf::import_uigf(&mut db, &text)?;
                    Ok::<Option<uigf::ImportSummary>, anyhow::Error>(Some(summary))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gacha.refreshing = false;
                match result {
                    Ok(Some(summary)) => {
                        this.gacha.status = summary.message.clone();
                        this.notice = summary.message;
                        this.reload_gacha();
                    }
                    Ok(None) => {
                        this.gacha.status.clear();
                    }
                    Err(error) => {
                        this.gacha.status = format!("导入失败: {error}");
                        this.notice = this.gacha.status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn export_uigf(&mut self, cx: &mut Context<Self>) {
        if self.gacha.refreshing {
            return;
        }
        if self.gacha.archives.is_empty() {
            self.notice = "没有可导出的祈愿档案，请先刷新或导入记录".to_owned();
            cx.notify();
            return;
        }
        let data_dir = self.data_dir();
        let metadata = self.metadata.clone();
        let uids: Vec<String> = self
            .gacha
            .archives
            .iter()
            .map(|archive| archive.uid.clone())
            .collect();
        self.gacha.refreshing = true;
        self.gacha.status = "正在导出记录文件…".to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let default_name = format!(
                        "祈愿记录_{}.json",
                        chrono::Local::now().format("%Y%m%d_%H%M%S")
                    );
                    let Some(path) = rfd::FileDialog::new()
                        .set_file_name(default_name)
                        .add_filter("记录文件", &["json"])
                        .save_file()
                    else {
                        return Ok(None);
                    };
                    let db = Database::open(&paths::database_path(&data_dir))?;
                    let json = uigf::export_uigf_v4(&db, &metadata, &uids)?;
                    std::fs::write(&path, json)?;
                    Ok::<Option<PathBuf>, anyhow::Error>(Some(path))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gacha.refreshing = false;
                match result {
                    Ok(Some(path)) => {
                        this.gacha.status = format!("已导出到 {}", path.display());
                        this.notice = this.gacha.status.clone();
                    }
                    Ok(None) => {
                        this.gacha.status.clear();
                    }
                    Err(error) => {
                        this.gacha.status = format!("导出失败: {error}");
                        this.notice = this.gacha.status.clone();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_gacha_controls(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let view_manual_toggle = view.clone();
        let view_manual_refresh = view.clone();
        let view_webcache = view.clone();
        let view_stoken = view.clone();
        let view_agg = view.clone();
        let view_account = view.clone();
        let view_prev = view.clone();
        let view_next = view.clone();
        let view_delete = view.clone();
        let stoken_ready = self
            .config
            .selected_role()
            .map(|role| !role.is_oversea())
            .unwrap_or(false);
        let archives: Vec<String> = self
            .gacha
            .archives
            .iter()
            .map(|archive| archive.uid.clone())
            .collect();
        let current_uid = self
            .gacha
            .selected_uid
            .clone()
            .or_else(|| archives.first().cloned());
        let uid_label = current_uid
            .clone()
            .unwrap_or_else(|| "未选择档案".to_owned());
        let total_pulls = self.gacha.statistics.total_pulls;

        let prev_archives = archives.clone();
        let next_archives = archives.clone();
        let delete_uid = current_uid.clone();

        card(p)
            .p(px(12.))
            .gap(px(8.))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .flex_wrap()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon_tile(
                                IconName::UserRound,
                                p.accent_soft,
                                p.accent_bright,
                                30.,
                            ))
                            .child(
                                v_flex()
                                    .gap(px(0.))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(p.faint)
                                            .child("当前 UID"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(uid_label),
                                    ),
                            )
                            .child(
                                Button::new("uid-prev")
                                    .icon(IconName::ChevronLeft)
                                    .ghost()
                                    .compact()
                                    .tooltip("上一个档案")
                                    .disabled(prev_archives.len() <= 1)
                                    .on_click(move |_, _, cx| {
                                        view_prev.update(cx, |this, cx| {
                                            if prev_archives.is_empty() {
                                                return;
                                            }
                                            let current =
                                                this.gacha.selected_uid.clone().unwrap_or_default();
                                            let idx = prev_archives
                                                .iter()
                                                .position(|item| *item == current)
                                                .unwrap_or(0);
                                            let next = &prev_archives[(idx + prev_archives.len()
                                                - 1)
                                                % prev_archives.len()];
                                            this.select_archive(next);
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("uid-next")
                                    .icon(IconName::ChevronRight)
                                    .ghost()
                                    .compact()
                                    .tooltip("下一个档案")
                                    .disabled(next_archives.len() <= 1)
                                    .on_click(move |_, _, cx| {
                                        view_next.update(cx, |this, cx| {
                                            if next_archives.is_empty() {
                                                return;
                                            }
                                            let current =
                                                this.gacha.selected_uid.clone().unwrap_or_default();
                                            let idx = next_archives
                                                .iter()
                                                .position(|item| *item == current)
                                                .unwrap_or(0);
                                            let next =
                                                &next_archives[(idx + 1) % next_archives.len()];
                                            this.select_archive(next);
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("uid-delete")
                                    .icon(IconName::Trash)
                                    .ghost()
                                    .compact()
                                    .tooltip("删除当前档案")
                                    .disabled(delete_uid.is_none())
                                    .on_click(move |_, _, cx| {
                                        let Some(uid) = delete_uid.clone() else {
                                            return;
                                        };
                                        let data_dir = view_delete.read(cx).data_dir();
                                        if let Ok(db) =
                                            Database::open(&paths::database_path(&data_dir))
                                        {
                                            if let Ok(Some(archive)) = db.archive_by_uid(&uid) {
                                                let _ = db.delete_archive(&archive.inner_id);
                                            }
                                        }
                                        view_delete.update(cx, |this, cx| {
                                            this.gacha.selected_uid = None;
                                            this.reload_gacha();
                                            this.notice = format!("已删除 UID {uid} 的祈愿档案");
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(div().w(px(1.)).h(px(24.)).bg(p.border))
                            .child(
                                v_flex()
                                    .items_end()
                                    .gap(px(0.))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(p.faint)
                                            .child("记录总数"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent2)
                                            .child(format!("{total_pulls} 抽")),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Button::new("gacha-webcache")
                                    .label("从游戏内刷新")
                                    .icon(IconName::RefreshCw)
                                    .primary()
                                    .disabled(
                                        self.gacha.refreshing || self.launch.game_info.is_none(),
                                    )
                                    .on_click(move |_, _, cx| {
                                        view_webcache
                                            .update(cx, |this, cx| this.refresh_webcache(cx));
                                    }),
                            )
                            .child(
                                Button::new("gacha-stoken")
                                    .label("米游社刷新")
                                    .icon(IconName::UserRound)
                                    .outline()
                                    .disabled(self.gacha.refreshing || !stoken_ready)
                                    .on_click(move |_, _, cx| {
                                        view_stoken.update(cx, |this, cx| this.refresh_stoken(cx));
                                    }),
                            )
                            .child(
                                Button::new("gacha-manual-toggle")
                                    .label(if self.gacha.show_manual {
                                        "收起链接"
                                    } else {
                                        "手动链接"
                                    })
                                    .icon(IconName::Link)
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        view_manual_toggle.update(cx, |this, cx| {
                                            this.gacha.show_manual = !this.gacha.show_manual;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("gacha-agg")
                                    .label(if self.gacha.aggressive {
                                        "完整刷新"
                                    } else {
                                        "仅新增"
                                    })
                                    .icon(IconName::SlidersHorizontal)
                                    .ghost()
                                    .tooltip("切换刷新方式：仅新增记录 / 完整刷新（较慢）")
                                    .on_click(move |_, _, cx| {
                                        view_agg.update(cx, |this, cx| {
                                            this.gacha.aggressive = !this.gacha.aggressive;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("gacha-account-toggle")
                                    .label(if self.gacha.show_account {
                                        "收起账号"
                                    } else {
                                        "米游社账号"
                                    })
                                    .icon(IconName::UserRound)
                                    .ghost()
                                    .on_click(move |_, _, cx| {
                                        view_account.update(cx, |this, cx| {
                                            this.gacha.show_account = !this.gacha.show_account;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            .when(self.gacha.show_manual, |el| {
                el.child(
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
                                .child(Input::new(&self.gacha.manual_input).w_full()),
                        )
                        .child(
                            Button::new("gacha-manual-refresh")
                                .label("开始刷新")
                                .primary()
                                .disabled(self.gacha.refreshing)
                                .on_click(move |_, _, cx| {
                                    let url = view_manual_refresh
                                        .read(cx)
                                        .gacha
                                        .manual_input
                                        .read(cx)
                                        .value()
                                        .to_string();
                                    view_manual_refresh
                                        .update(cx, |this, cx| this.refresh_manual(url, cx));
                                }),
                        ),
                )
            })
            .when(!self.gacha.status.is_empty(), |el| {
                el.child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(p.accent_soft)
                        .child(icon(IconName::Info, 13., p.accent_bright))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.accent_bright)
                                .child(self.gacha.status.clone()),
                        ),
                )
            })
            .into_any_element()
    }
}
