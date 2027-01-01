use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::paths;
use crate::update;
use crate::win::system;

use super::super::theme::{gradient, Palette};
use super::super::widgets::*;
use super::super::AppView;

#[derive(Clone)]
pub(crate) enum UpdateState {
    Idle,
    Checking,
    UpToDate { latest: String },
    Available(update::ReleaseInfo),
    Downloading {
        release: update::ReleaseInfo,
        progress: update::DownloadProgress,
    },
    ReadyToInstall {
        release: update::ReleaseInfo,
        path: PathBuf,
        error: Option<String>,
    },
    DownloadFailed {
        release: update::ReleaseInfo,
        error: String,
    },
    Failed(String),
}

impl Default for UpdateState {
    fn default() -> Self {
        Self::Idle
    }
}

/// 渲染更新安装包的实时下载进度（对话框与设置卡片共用，仅显示进度条与百分比）。
fn render_update_progress(progress: &update::DownloadProgress, p: Palette) -> AnyElement {
    let percent = progress.percent.unwrap_or(0).min(100);
    let ratio = if progress.total_bytes > 0 {
        percent as f32 / 100.0
    } else {
        0.0
    };
    let percent_text = if progress.percent.is_some() {
        format!("{percent}%")
    } else {
        "下载中…".to_owned()
    };

    v_flex()
        .w_full()
        .gap(px(6.))
        .p(px(10.))
        .rounded(px(10.))
        .bg(p.chip_bg)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_end()
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted)
                        .child(percent_text),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(7.))
                .rounded(px(999.))
                .bg(p.card)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(ratio.clamp(0.0, 1.0)))
                        .rounded(px(999.))
                        .bg(gradient(90., p.accent, p.accent_bright)),
                ),
        )
        .into_any_element()
}

impl AppView {
    pub(crate) fn check_update(&mut self, silent: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::ReadyToInstall { .. }
        ) {
            return;
        }
        self.update = UpdateState::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { update::check(paths::APP_VERSION) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.update = match result {
                    Ok(update::CheckOutcome::UpToDate { latest }) => {
                        UpdateState::UpToDate { latest }
                    }
                    Ok(update::CheckOutcome::Available(info)) => {
                        this.notice =
                            format!("发现新版本 v{}，可在「设置」中立即下载更新", info.version);
                        this.update_prompt = true;
                        UpdateState::Available(info)
                    }
                    Err(_) if silent => UpdateState::Idle,
                    Err(error) => UpdateState::Failed(format!("{error}")),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// 轮询后台更新下载进度，有变化时返回 true 以触发界面重绘。
    pub(crate) fn sync_update_progress(&mut self) -> bool {
        if !matches!(self.update, UpdateState::Downloading { .. }) {
            return false;
        }
        let snapshot = update::download_progress();
        if let UpdateState::Downloading { progress, .. } = &mut self.update {
            if *progress != snapshot {
                *progress = snapshot;
                return true;
            }
        }
        false
    }

    /// 立即下载更新安装包；下载完成后自动启动安装程序并退出当前程序。
    pub(crate) fn start_update_download(
        &mut self,
        release: update::ReleaseInfo,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.update,
            UpdateState::Downloading { .. } | UpdateState::ReadyToInstall { .. }
        ) {
            return;
        }
        if release.download_url.is_none() {
            self.notice = "该版本未提供可下载的安装包，请前往发布页下载".to_owned();
            cx.notify();
            return;
        }
        let version = release.version.clone();
        self.update = UpdateState::Downloading {
            release: release.clone(),
            progress: update::DownloadProgress {
                busy: true,
                stage: "准备下载".to_owned(),
                ..Default::default()
            },
        };
        self.notice = format!("正在下载 v{version} 更新安装包…");
        cx.notify();

        let dest_dir = paths::local_root().join("updates");
        cx.spawn(async move |this, cx| {
            let task_release = release.clone();
            let result = cx
                .background_spawn(async move {
                    update::download_installer(&task_release, &dest_dir)
                })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(path) => {
                    this.update = UpdateState::ReadyToInstall {
                        release: release.clone(),
                        path: path.clone(),
                        error: None,
                    };
                    this.notice = format!(
                        "v{} 更新安装包已下载，正在启动安装程序…",
                        release.version
                    );
                    cx.notify();
                    this.launch_downloaded_installer(path, cx);
                }
                Err(error) => {
                    let message = format!("{error}");
                    this.update = UpdateState::DownloadFailed {
                        release: release.clone(),
                        error: message.clone(),
                    };
                    this.notice = format!("下载更新失败: {message}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 启动已下载的更新安装程序，成功后退出当前程序。
    pub(crate) fn launch_downloaded_installer(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path_text = path.to_string_lossy().into_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { system::shell_open(&path_text, "", "") })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => {
                    if let UpdateState::ReadyToInstall { error, .. } = &mut this.update {
                        *error = None;
                    }
                    this.update_prompt = false;
                    this.notice = "正在启动更新安装程序…".to_owned();
                    cx.notify();
                    this.quit_app();
                }
                Err(error) => {
                    let message = format!("启动安装程序失败: {error}");
                    if let UpdateState::ReadyToInstall { error: slot, .. } = &mut this.update {
                        *slot = Some(message.clone());
                    }
                    this.notice = message;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 在后台线程打开链接，避免 ShellExecuteEx 阻塞界面线程导致卡死。
    fn open_link_async(
        &mut self,
        url: String,
        failure: &'static str,
        dismiss_prompt: bool,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { system::shell_open(&url, "", "") })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if dismiss_prompt {
                            this.update_prompt = false;
                        }
                    }
                    Err(error) => {
                        this.notice = format!("{failure}: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_update_dialog(
        &self,
        view: &Entity<AppView>,
        p: Palette,
    ) -> AnyElement {
        let (title, version, subtitle) = match &self.update {
            UpdateState::Available(info) => (
                "发现新版本",
                info.version.clone(),
                "新版本已发布，点击「立即下载」由软件自动下载并安装。",
            ),
            UpdateState::Downloading { release, .. } => (
                "正在下载新版本",
                release.version.clone(),
                "下载完成后将自动启动安装程序，本地数据不会丢失。",
            ),
            UpdateState::ReadyToInstall { release, error, .. } => (
                "更新已下载",
                release.version.clone(),
                if error.is_some() {
                    "启动安装程序失败，可重试安装或打开所在文件夹。"
                } else {
                    "正在启动安装程序…"
                },
            ),
            UpdateState::DownloadFailed { release, .. } => (
                "下载更新失败",
                release.version.clone(),
                "各加速线路与 GitHub 原始地址均未能完成下载，可重试或前往发布页。",
            ),
            _ => return div().into_any_element(),
        };

        let body: AnyElement = match &self.update {
            UpdateState::Available(_) => v_flex()
                .w_full()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text)
                        .child(format!(
                            "当前版本 v{}  →  最新版本 v{version}",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(muted_text(
                    "下载完成后将自动启动安装程序，本地数据不会丢失。",
                    p,
                ))
                .into_any_element(),
            UpdateState::Downloading { progress, .. } => v_flex()
                .w_full()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text)
                        .child(format!(
                            "当前版本 v{}  →  最新版本 v{version}",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(render_update_progress(progress, p))
                .into_any_element(),
            UpdateState::ReadyToInstall { path, error, .. } => v_flex()
                .w_full()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text)
                        .child(format!(
                            "当前版本 v{}  →  最新版本 v{version}",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(muted_text(
                    format!("安装包位置：{}", path.display()),
                    p,
                ))
                .when_some(error.clone(), |el, error| {
                    el.child(div().text_size(px(12.)).text_color(p.danger).child(error))
                })
                .into_any_element(),
            UpdateState::DownloadFailed { error, .. } => v_flex()
                .w_full()
                .gap(px(4.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.text)
                        .child(format!(
                            "当前版本 v{}  →  最新版本 v{version}",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(div().text_size(px(12.)).text_color(p.danger).child(error.clone()))
                .into_any_element(),
            _ => div().into_any_element(),
        };

        let actions: AnyElement = match &self.update {
            UpdateState::Available(info) => {
                let page = info.page_url.clone();
                let release = info.clone();
                let can_download = info.download_url.is_some();
                let view_later = view.clone();
                let view_page = view.clone();
                let view_download = view.clone();
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("update-dialog-later")
                            .label("稍后再说")
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_later.update(cx, |this, cx| {
                                    this.update_prompt = false;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-page")
                            .label("前往发布页")
                            .icon(IconName::ExternalLink)
                            .outline()
                            .on_click(move |_, _, cx| {
                                let page = page.clone();
                                view_page.update(cx, |this, cx| {
                                    this.open_link_async(page, "打开发布页失败", true, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-download")
                            .label("立即下载")
                            .icon(IconName::Download)
                            .primary()
                            .disabled(!can_download)
                            .on_click(move |_, _, cx| {
                                let release = release.clone();
                                view_download.update(cx, |this, cx| {
                                    this.start_update_download(release, cx);
                                });
                            }),
                    )
                    .into_any_element()
            }
            UpdateState::Downloading { .. } => {
                let view_later = view.clone();
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("update-dialog-later")
                            .label("后台下载")
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_later.update(cx, |this, cx| {
                                    this.update_prompt = false;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-downloading")
                            .label("下载中…")
                            .icon(IconName::Download)
                            .primary()
                            .disabled(true),
                    )
                    .into_any_element()
            }
            UpdateState::ReadyToInstall { path, error, .. } => {
                let path = path.clone();
                let has_error = error.is_some();
                let folder = path
                    .parent()
                    .map(|dir| dir.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let view_later = view.clone();
                let view_folder = view.clone();
                let view_install = view.clone();
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("update-dialog-later")
                            .label("稍后再说")
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_later.update(cx, |this, cx| {
                                    this.update_prompt = false;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-folder")
                            .label("打开所在文件夹")
                            .icon(IconName::FolderOpen)
                            .outline()
                            .on_click(move |_, _, cx| {
                                let folder = folder.clone();
                                view_folder.update(cx, |this, cx| {
                                    this.open_link_async(folder, "打开文件夹失败", false, cx);
                                });
                            }),
                    )
                    .when(has_error, |el| {
                        el.child(
                            Button::new("update-dialog-install")
                                .label("重试安装")
                                .icon(IconName::Download)
                                .primary()
                                .on_click(move |_, _, cx| {
                                    let path = path.clone();
                                    view_install.update(cx, |this, cx| {
                                        this.launch_downloaded_installer(path, cx);
                                    });
                                }),
                        )
                    })
                    .into_any_element()
            }
            UpdateState::DownloadFailed { release, .. } => {
                let page = release.page_url.clone();
                let release = release.clone();
                let view_later = view.clone();
                let view_page = view.clone();
                let view_retry = view.clone();
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("update-dialog-later")
                            .label("稍后再说")
                            .ghost()
                            .on_click(move |_, _, cx| {
                                view_later.update(cx, |this, cx| {
                                    this.update_prompt = false;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-page")
                            .label("前往发布页")
                            .icon(IconName::ExternalLink)
                            .outline()
                            .on_click(move |_, _, cx| {
                                let page = page.clone();
                                view_page.update(cx, |this, cx| {
                                    this.open_link_async(page, "打开发布页失败", true, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("update-dialog-retry")
                            .label("重试下载")
                            .icon(IconName::Download)
                            .primary()
                            .on_click(move |_, _, cx| {
                                let release = release.clone();
                                view_retry.update(cx, |this, cx| {
                                    this.start_update_download(release, cx);
                                });
                            }),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        };

        let panel = v_flex()
            .relative()
            .w(px(460.))
            .p(px(22.))
            .gap(px(14.))
            .rounded(px(18.))
            .bg(p.card)
            .border_1()
            .border_color(p.border_strong)
            .shadow(vec![
                BoxShadow::new(px(0.), px(18.), p.shadow.into())
                    .blur_radius(px(40.))
            ])
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_tile(
                        IconName::Sparkles,
                        p.accent_soft,
                        p.accent_bright,
                        44.,
                    ))
                    .child(
                        v_flex()
                            .gap(px(3.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(title),
                                    )
                                    .child(chip(
                                        format!("v{version}"),
                                        p.orange_soft,
                                        p.orange,
                                    )),
                            )
                            .child(muted_text(subtitle, p)),
                    ),
            )
            .child(body)
            .child(actions);
        let overlay = h_flex()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .occlude()
            .items_center()
            .justify_center()
            .bg(rgba(0x0A0714A6))
            .child(animate_enter(panel, "update-dialog-panel", 12.0, 200));
        animate_fade(overlay, "update-dialog-overlay", 140)
    }

    pub(super) fn render_update_card(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let (heading, detail) = match &self.update {
            UpdateState::Idle => (
                "更新检查".to_owned(),
                "自动检测 GitHub 上的最新版本".to_owned(),
            ),
            UpdateState::Checking => (
                "正在检查更新".to_owned(),
                "正在获取最新版本信息…".to_owned(),
            ),
            UpdateState::UpToDate { latest } => (
                "已是最新版本".to_owned(),
                format!(
                    "当前版本 v{}，GitHub 最新版本 v{}",
                    env!("CARGO_PKG_VERSION"),
                    latest
                ),
            ),
            UpdateState::Available(info) => (
                format!("发现新版本 v{}", info.version),
                format!(
                    "当前版本 v{}，可立即下载并自动安装",
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            UpdateState::Downloading { release, .. } => (
                format!("正在下载 v{}", release.version),
                "下载完成后将自动启动安装程序".to_owned(),
            ),
            UpdateState::ReadyToInstall { release, error, .. } => (
                format!("新版本 v{} 已下载", release.version),
                error
                    .clone()
                    .unwrap_or_else(|| "正在启动安装程序…".to_owned()),
            ),
            UpdateState::DownloadFailed { release, error } => (
                format!("v{} 下载失败", release.version),
                error.clone(),
            ),
            UpdateState::Failed(error) => ("检查更新失败".to_owned(), error.clone()),
        };

        let chip_el = match &self.update {
            UpdateState::Available(_) => Some(chip("有新版本", p.orange_soft, p.orange)),
            UpdateState::Downloading { progress, .. } => Some(chip(
                match progress.percent {
                    Some(percent) => format!("{}%", percent.min(100)),
                    None => "下载中".to_owned(),
                },
                p.accent_soft,
                p.accent_bright,
            )),
            UpdateState::DownloadFailed { .. } => Some(chip("下载失败", p.orange_soft, p.orange)),
            _ => None,
        };

        let actions: AnyElement = match &self.update {
            UpdateState::Checking => Button::new("settings-update-checking")
                .label("检查中…")
                .icon(IconName::RefreshCw)
                .outline()
                .disabled(true)
                .into_any_element(),
            UpdateState::Available(info) => {
                let page = info.page_url.clone();
                let release = info.clone();
                let can_download = info.download_url.is_some();
                let view_download = view.clone();
                let view_page = view.clone();
                h_flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(
                        Button::new("settings-update-download")
                            .label("立即下载")
                            .icon(IconName::Download)
                            .primary()
                            .disabled(!can_download)
                            .on_click(move |_, _, cx| {
                                let release = release.clone();
                                view_download.update(cx, |this, cx| {
                                    this.start_update_download(release, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("settings-update-release")
                            .label("前往发布页")
                            .icon(IconName::ExternalLink)
                            .ghost()
                            .on_click(move |_, _, cx| {
                                let page = page.clone();
                                view_page.update(cx, |this, cx| {
                                    this.open_link_async(page, "打开发布页失败", false, cx);
                                });
                            }),
                    )
                    .into_any_element()
            }
            UpdateState::Downloading { progress, .. } => {
                let label = match progress.percent {
                    Some(percent) => format!("下载中 {}%", percent.min(100)),
                    None => "下载中…".to_owned(),
                };
                Button::new("settings-update-downloading")
                    .label(label)
                    .icon(IconName::Download)
                    .primary()
                    .disabled(true)
                    .into_any_element()
            }
            UpdateState::ReadyToInstall { path, error, .. } => {
                if error.is_some() {
                    let path = path.clone();
                    let view_install = view.clone();
                    h_flex()
                        .gap(px(8.))
                        .flex_wrap()
                        .child(
                            Button::new("settings-update-install")
                                .label("重试安装")
                                .icon(IconName::Download)
                                .primary()
                                .on_click(move |_, _, cx| {
                                    let path = path.clone();
                                    view_install.update(cx, |this, cx| {
                                        this.launch_downloaded_installer(path, cx);
                                    });
                                }),
                        )
                        .into_any_element()
                } else {
                    Button::new("settings-update-installing")
                        .label("正在启动安装程序…")
                        .icon(IconName::Download)
                        .primary()
                        .disabled(true)
                        .into_any_element()
                }
            }
            UpdateState::DownloadFailed { release, .. } => {
                let page = release.page_url.clone();
                let release = release.clone();
                let view_retry = view.clone();
                let view_page = view.clone();
                h_flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(
                        Button::new("settings-update-retry")
                            .label("重试下载")
                            .icon(IconName::Download)
                            .primary()
                            .on_click(move |_, _, cx| {
                                let release = release.clone();
                                view_retry.update(cx, |this, cx| {
                                    this.start_update_download(release, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("settings-update-release")
                            .label("前往发布页")
                            .icon(IconName::ExternalLink)
                            .ghost()
                            .on_click(move |_, _, cx| {
                                let page = page.clone();
                                view_page.update(cx, |this, cx| {
                                    this.open_link_async(page, "打开发布页失败", false, cx);
                                });
                            }),
                    )
                    .into_any_element()
            }
            _ => {
                let label = match &self.update {
                    UpdateState::Failed(_) => "重试",
                    _ => "检查更新",
                };
                let view_check = view.clone();
                h_flex()
                    .child(
                        Button::new("settings-update-check")
                            .label(label)
                            .icon(IconName::RefreshCw)
                            .outline()
                            .on_click(move |_, _, cx| {
                                view_check.update(cx, |this, cx| {
                                    this.check_update(false, cx);
                                });
                            }),
                    )
                    .into_any_element()
            }
        };

        let mut card_el = v_flex()
            .w_full()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(p.card_alt)
            .border_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_tile(
                        IconName::RefreshCw,
                        p.accent_soft,
                        p.accent_bright,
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
                                            .child(heading),
                                    )
                                    .when_some(chip_el, |el, chip_el| el.child(chip_el)),
                            )
                            .child(muted_text(detail, p)),
                    )
                    .child(actions),
            );

        if let UpdateState::Downloading { progress, .. } = &self.update {
            card_el = card_el.child(render_update_progress(progress, p));
        }

        card_el.into_any_element()
    }
}
