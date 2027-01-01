//! 插件诊断页：展示 CitlaliIsland 的运行日志、偏移解析结果与失效特征码。

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::plugins::diagnostics::{self, IslandDiagnostics};
use crate::win::system;

use super::theme::{gradient, mono_font, with_alpha, Palette};
use super::widgets::*;
use super::{AppView, Page};

/// 日志区最多展示的行数（从最新一行向前取）。
const MAX_LOG_LINES: usize = 300;
/// 停留在数据库诊断页时的自动轮询间隔。
const POLL_INTERVAL: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(super) struct DiagnosticsState {
    data: Option<IslandDiagnostics>,
    data_error: Option<String>,
    data_exists: bool,
    data_mtime: Option<SystemTime>,
    log_text: String,
    log_error: Option<String>,
    log_exists: bool,
    log_len: u64,
    log_mtime: Option<SystemTime>,
    loaded_dir: Option<PathBuf>,
    last_poll: Option<Instant>,
}

impl AppView {
    /// 进入诊断页：忽略缓存立即重读。
    pub(super) fn enter_diagnostics(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Diagnostics;
        self.refresh_diagnostics(true);
        self.diagnostics.last_poll = Some(Instant::now());
        cx.notify();
    }

    /// 重新读取诊断文件与日志；`force = false` 时只在文件变化时重读。
    /// 返回是否发生了数据更新。
    pub(super) fn refresh_diagnostics(&mut self, force: bool) -> bool {
        let data_dir = self.data_dir();
        let dir_changed = self.diagnostics.loaded_dir.as_deref() != Some(data_dir.as_path());
        let force = force || dir_changed;
        if dir_changed {
            self.diagnostics.loaded_dir = Some(data_dir.clone());
        }
        let mut changed = false;

        let diag_path = diagnostics::diagnostics_path(&data_dir);
        let diag_meta = std::fs::metadata(&diag_path).ok();
        let diag_exists = diag_meta.is_some();
        let diag_mtime = diag_meta.as_ref().and_then(|meta| meta.modified().ok());
        if force
            || diag_exists != self.diagnostics.data_exists
            || diag_mtime != self.diagnostics.data_mtime
        {
            self.diagnostics.data_exists = diag_exists;
            self.diagnostics.data_mtime = diag_mtime;
            match diagnostics::load(&data_dir) {
                Ok(data) => {
                    self.diagnostics.data = data;
                    self.diagnostics.data_error = None;
                }
                Err(error) => {
                    self.diagnostics.data = None;
                    self.diagnostics.data_error = Some(error);
                }
            }
            changed = true;
        }

        let log_path = diagnostics::log_path(&data_dir);
        let log_meta = std::fs::metadata(&log_path).ok();
        let log_exists = log_meta.is_some();
        let log_len = log_meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
        let log_mtime = log_meta.as_ref().and_then(|meta| meta.modified().ok());
        if force
            || log_exists != self.diagnostics.log_exists
            || log_len != self.diagnostics.log_len
            || log_mtime != self.diagnostics.log_mtime
        {
            self.diagnostics.log_exists = log_exists;
            self.diagnostics.log_len = log_len;
            self.diagnostics.log_mtime = log_mtime;
            if log_exists {
                match diagnostics::read_log_tail(&log_path, diagnostics::LOG_TAIL_BYTES) {
                    Ok(text) => {
                        self.diagnostics.log_text = text;
                        self.diagnostics.log_error = None;
                    }
                    Err(error) => {
                        self.diagnostics.log_text.clear();
                        self.diagnostics.log_error = Some(error);
                        // 下次轮询再试一次
                        self.diagnostics.log_mtime = None;
                    }
                }
            } else {
                self.diagnostics.log_text.clear();
                self.diagnostics.log_error = None;
            }
            changed = true;
        }

        changed
    }

    /// 周期轮询（由主循环调用）；距离上次检查不足 POLL_INTERVAL 时跳过。
    pub(super) fn poll_diagnostics(&mut self) -> bool {
        let due = self
            .diagnostics
            .last_poll
            .map(|at| at.elapsed() >= POLL_INTERVAL)
            .unwrap_or(true);
        if !due {
            return false;
        }
        self.diagnostics.last_poll = Some(Instant::now());
        self.refresh_diagnostics(false)
    }

    pub(super) fn render_diagnostics(&self, view: &Entity<AppView>, p: Palette) -> AnyElement {
        let view_refresh = view.clone();
        let view_folder = view.clone();
        let actions = h_flex()
            .gap(px(8.))
            .items_center()
            .child(
                Button::new("diagnostics-refresh")
                    .label("刷新")
                    .icon(IconName::RefreshCw)
                    .outline()
                    .on_click(move |_, _, cx| {
                        view_refresh.update(cx, |this, cx| {
                            this.refresh_diagnostics(true);
                            cx.notify();
                        });
                    }),
            )
            .child(
                Button::new("diagnostics-open-dir")
                    .label("打开日志目录")
                    .icon(IconName::FolderOpen)
                    .outline()
                    .on_click(move |_, _, cx| {
                        view_folder.update(cx, |this, cx| {
                            let dir = diagnostics::delivery_dir(&this.data_dir());
                            let _ = std::fs::create_dir_all(&dir);
                            // 打开资源管理器可能阻塞，放到后台线程避免卡住界面。
                            std::thread::spawn(move || {
                                let _ = system::shell_open(&dir.to_string_lossy(), "", "");
                            });
                            cx.notify();
                        });
                    }),
            );

        let mut root = v_flex()
            .id("diagnostics-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .p(px(24.))
            .gap(px(14.))
            .child(page_header(
                "诊断中心",
                "插件诊断",
                "查看 CitlaliIsland 的运行日志、偏移解析结果与失效特征码，排障无需翻找文件",
                p,
                Some(actions.into_any_element()),
            ))
            .child(self.render_diag_overview(p));

        let state = &self.diagnostics;
        if let Some(error) = &state.data_error {
            root = root.child(warning_card(
                "诊断文件解析失败",
                error,
                p.danger,
                p,
            ));
        }

        match &state.data {
            Some(data) => {
                if !data.error.is_empty() || !data.warnings.is_empty() {
                    root = root.child(self.render_diag_warnings(data, p));
                }
                root = root.child(self.render_diag_signatures(data, p));
                root = root.child(self.render_diag_offsets(data, p));
                root = root.child(self.render_diag_log(Some(data), p));
            }
            None => {
                if state.data_error.is_none() {
                    root = root.child(self.render_diag_empty(p));
                }
                root = root.child(self.render_diag_log(None, p));
            }
        }

        root.into_any_element()
    }

    fn render_diag_overview(&self, p: Palette) -> AnyElement {
        let status = &self.launch.game_status;
        let (status_text, status_fg, status_bg) = if !status.running {
            ("游戏未运行".to_owned(), p.muted, p.chip_bg)
        } else {
            match status.island_state {
                2 => (
                    "Island 已生效".to_owned(),
                    p.green,
                    with_alpha(p.green, 0.16),
                ),
                1 => (
                    "Island 启动失败".to_owned(),
                    p.danger,
                    with_alpha(p.danger, 0.16),
                ),
                3 => ("Island 已停止".to_owned(), p.orange, p.orange_soft),
                _ => ("Island 初始化中".to_owned(), p.orange, p.orange_soft),
            }
        };

        let data = self.diagnostics.data.as_ref();
        let mut chips_row = h_flex()
            .items_center()
            .gap(px(6.))
            .flex_wrap()
            .child(chip(status_text, status_bg, status_fg))
            .child(chip(
                format!("当前插件 v{}", self.plugin_installed),
                p.accent_soft,
                p.accent_bright,
            ));
        if let Some(data) = data {
            chips_row = chips_row.child(if data.debug_mode {
                chip("调试模式 开", with_alpha(p.green, 0.16), p.green)
            } else {
                chip("调试模式 关", p.chip_bg, p.muted)
            });
        }

        let mut info = v_flex()
            .gap(px(3.))
            .flex_1()
            .min_w(px(0.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child("CitlaliIsland 游戏增强插件"),
            )
            .child(muted_text(
                "启动时自动生成偏移解析与特征码匹配诊断，游戏运行中持续写入运行日志。",
                p,
            ));
        if let Some(data) = data {
            let detail = format!(
                "诊断时间 {}  ·  实际运行 v{}  ·  游戏 {}",
                data.timestamp, data.plugin_version, data.game.exe
            );
            info = info.child(
                div()
                    .font(mono_font())
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(detail),
            );
        }

        let mut overview = card(p)
            .bg(gradient(135., p.card, p.card_alt))
            .border_color(p.border_strong)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_tile(
                        IconName::Stethoscope,
                        p.accent_soft,
                        p.accent_bright,
                        44.,
                    ))
                    .child(info)
                    .child(div().flex_shrink_0().child(chips_row)),
            );

        if let Some(data) = data {
            let resolved = data.resolved_slots();
            let total = data.total_slots();
            let failed = data.failed_signatures().len();
            let matched = data.matched_signatures();
            let used = data.used_signatures();
            let warnings = data.warnings.len() + usize::from(!data.error.is_empty());
            let stats = h_flex()
                .w_full()
                .gap(px(8.))
                .flex_wrap()
                .child(diag_stat(
                    "偏移槽位已解析",
                    format!("{resolved}/{total}"),
                    if resolved == total { p.green } else { p.orange },
                    p,
                ))
                .child(diag_stat(
                    "已匹配特征码",
                    format!("{matched}/{used}"),
                    if failed == 0 { p.green } else { p.danger },
                    p,
                ))
                .child(diag_stat(
                    "失效特征码",
                    format!("{failed}"),
                    if failed == 0 { p.green } else { p.danger },
                    p,
                ))
                .child(diag_stat(
                    "警告 / 错误",
                    format!("{warnings}"),
                    if warnings == 0 { p.green } else { p.orange },
                    p,
                ));
            overview = overview.child(stats);
        }

        overview.into_any_element()
    }

    fn render_diag_empty(&self, p: Palette) -> AnyElement {
        let diag_path = diagnostics::diagnostics_path(&self.data_dir());
        let plugin_enabled = self.config.plugin_enabled("island")
            || self.config.plugin_enabled("autopickup");
        card(p)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(icon_tile(
                        IconName::FileSearch,
                        p.accent_soft,
                        p.accent_bright,
                        34.,
                    ))
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child("尚未生成诊断信息"),
                            )
                            .child(muted_text(
                                "使用工具箱启动一次游戏后，插件会在启动时把偏移解析与特征码匹配结果写入诊断文件。",
                                p,
                            )),
                    ),
            )
            .when(!plugin_enabled, |el| {
                el.child(diag_warning_row(
                    "当前没有启用「游戏增强」或「自动拾取」，启动游戏时不会加载 CitlaliIsland。".to_owned(),
                    p.orange,
                    p.orange_soft,
                    p,
                ))
            })
            .child(
                div()
                    .font(mono_font())
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(diag_path.display().to_string()),
            )
            .into_any_element()
    }

    fn render_diag_warnings(&self, data: &IslandDiagnostics, p: Palette) -> AnyElement {
        let mut el = card(p).child(title("警告与错误", p));
        if !data.error.is_empty() {
            el = el.child(diag_warning_row(
                data.error.clone(),
                p.danger,
                with_alpha(p.danger, 0.12),
                p,
            ));
        }
        for warning in &data.warnings {
            el = el.child(diag_warning_row(
                warning.clone(),
                p.orange,
                p.orange_soft,
                p,
            ));
        }
        el.into_any_element()
    }

    fn render_diag_signatures(&self, data: &IslandDiagnostics, p: Palette) -> AnyElement {
        let failed = data.failed_signatures();
        let used = data.used_signatures();
        let matched = data.matched_signatures();
        let unused = data.unused_signatures();

        let mut header_chips = h_flex()
            .items_center()
            .gap(px(6.))
            .flex_wrap()
            .child(chip(
                format!("已匹配 {matched}/{used}"),
                with_alpha(p.green, 0.16),
                p.green,
            ));
        if !failed.is_empty() {
            header_chips = header_chips.child(chip(
                format!("失效 {} 条", failed.len()),
                with_alpha(p.danger, 0.16),
                p.danger,
            ));
        }
        if unused > 0 {
            header_chips = header_chips.child(chip(
                format!("未使用 {unused} 条"),
                p.chip_bg,
                p.muted,
            ));
        }

        let mut el = card(p).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(title("特征码匹配", p))
                .child(header_chips),
        );

        if failed.is_empty() {
            let message = if used == 0 {
                "本次未使用特征码（偏移可能由宿主提供）"
            } else {
                "已使用的特征码全部匹配成功"
            };
            el = el.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(with_alpha(p.green, 0.12))
                    .child(icon(IconName::CircleCheck, 15., p.green))
                    .child(div().text_size(px(12.)).text_color(p.green).child(message)),
            );
        } else {
            el = el.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child("以下特征码在当前游戏版本中未匹配到，对应功能会被跳过或禁用："),
            );
            let mut list = v_flex().w_full().gap(px(5.));
            for entry in &failed {
                list = list.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(with_alpha(p.danger, 0.5))
                        .child(icon(IconName::CircleAlert, 13., p.danger))
                        .child(
                            div()
                                .font(mono_font())
                                .text_size(px(12.))
                                .text_color(p.danger)
                                .child(format!("{}  #{}", entry.name, entry.id)),
                        ),
                );
            }
            el = el.child(list);
        }

        el = el.child(div().w_full().h(px(1.)).bg(p.border)).child(
            div()
                .text_size(px(11.5))
                .text_color(p.faint)
                .child("全部特征码（绿=已匹配，红=失效，灰=当前区服未使用）"),
        );

        let mut grid = h_flex().w_full().flex_wrap().gap(px(6.));
        for entry in &data.signatures {
            let (dot, fg) = if !entry.used {
                (p.faint, p.faint)
            } else if entry.matched {
                (p.green, p.text)
            } else {
                (p.danger, p.danger)
            };
            grid = grid.child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(7.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .child(div().size(px(6.)).rounded(px(999.)).bg(dot))
                    .child(
                        div()
                            .font(mono_font())
                            .text_size(px(11.))
                            .text_color(fg)
                            .child(entry.name.clone()),
                    ),
            );
        }
        el = el.child(grid);

        el.into_any_element()
    }

    fn render_diag_offsets(&self, data: &IslandDiagnostics, p: Palette) -> AnyElement {
        let resolved = data.resolved_slots();
        let total = data.total_slots();
        let missing = total.saturating_sub(resolved);

        let mut header_chips = h_flex().items_center().gap(px(6.)).flex_wrap();
        if data.host_supplies_offsets {
            header_chips = header_chips.child(chip("偏移由宿主提供", p.chip_bg, p.muted));
        }
        header_chips = header_chips.child(chip(
            format!("已解析 {resolved}/{total}"),
            if missing == 0 {
                with_alpha(p.green, 0.16)
            } else {
                p.orange_soft
            },
            if missing == 0 { p.green } else { p.orange },
        ));

        let mut el = card(p).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(title("引擎偏移解析", p))
                .child(header_chips),
        );

        if missing > 0 {
            el = el.child(
                div()
                    .text_size(px(12.))
                    .text_color(p.muted)
                    .child("标红的槽位未解析成功，依赖它的功能会被跳过；可在上方特征码列表中定位失效项。"),
            );
        }

        let mut grid = h_flex().w_full().flex_wrap().gap(px(6.));
        for slot in &data.offset_slots {
            let resolved = slot.resolved;
            grid = grid.child(
                h_flex()
                    .w(px(228.))
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .px(px(9.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(if resolved {
                        p.border
                    } else {
                        with_alpha(p.danger, 0.55)
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .font(mono_font())
                            .text_size(px(11.))
                            .text_color(if resolved { p.text } else { p.danger })
                            .child(slot.name.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .font(mono_font())
                            .text_size(px(10.5))
                            .text_color(if resolved { p.accent2 } else { p.danger })
                            .child(if resolved {
                                slot.rva.clone()
                            } else {
                                "未解析".to_owned()
                            }),
                    ),
            );
        }
        el = el.child(grid);

        el.into_any_element()
    }

    fn render_diag_log(&self, data: Option<&IslandDiagnostics>, p: Palette) -> AnyElement {
        let state = &self.diagnostics;
        let log_path = diagnostics::log_path(&self.data_dir());
        let lines: Vec<&str> = state
            .log_text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let total_lines = lines.len();
        let shown: Vec<&str> = lines
            .iter()
            .rev()
            .take(MAX_LOG_LINES)
            .copied()
            .collect();

        let mut header_chips = h_flex().items_center().gap(px(6.)).flex_wrap();
        if total_lines > 0 {
            header_chips = header_chips.child(chip(
                format!("{} 行", total_lines),
                p.chip_bg,
                p.muted,
            ));
        }
        if state.log_error.is_some() {
            header_chips = header_chips.child(chip(
                "读取失败",
                with_alpha(p.danger, 0.16),
                p.danger,
            ));
        }

        let mut el = card(p)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(title("运行日志", p))
                    .child(header_chips),
            )
            .child(
                div()
                    .font(mono_font())
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child(log_path.display().to_string()),
            );

        if let Some(error) = &state.log_error {
            el = el.child(diag_warning_row(
                error.clone(),
                p.danger,
                with_alpha(p.danger, 0.12),
                p,
            ));
        } else if !state.log_exists {
            el = el.child(muted_text(
                "尚未生成日志文件。使用工具箱启动一次游戏后，插件会把启动摘要与调试日志写入这里。",
                p,
            ));
        } else if shown.is_empty() {
            el = el.child(muted_text("日志文件为空。", p));
        } else {
            let mut list = v_flex()
                .id("diagnostics-log-scroll")
                .w_full()
                .h(px(380.))
                .overflow_y_scroll()
                .p(px(10.))
                .gap(px(2.))
                .rounded(px(10.))
                .bg(p.input_bg)
                .border_1()
                .border_color(p.border);
            for line in shown {
                list = list.child(render_log_line(line, p));
            }
            el = el.child(list);
            el = el.child(
                div()
                    .text_size(px(11.))
                    .text_color(p.faint)
                    .child("最新日志显示在最上方；包含 fail / error / not found 的行标红，warning / disabled 标橙。"),
            );
        }

        if let Some(data) = data {
            if !data.debug_mode {
                el = el.child(muted_text(
                    "当前未开启「调试模式」，日志只包含启动摘要与警告；在「启动游戏 → 插件与增强 → 游戏增强 → 调试模式」开启后，下次启动可记录详细日志。",
                    p,
                ));
            }
        }

        el.into_any_element()
    }
}

fn diag_stat(label: &str, value: String, color: Rgba, p: Palette) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(140.))
        .gap(px(2.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(12.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(label.to_owned()),
        )
}

fn warning_card(heading: &str, message: &str, color: Rgba, p: Palette) -> AnyElement {
    card(p)
        .border_color(with_alpha(color, 0.5))
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(icon(IconName::CircleAlert, 15., color))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(heading.to_owned()),
                ),
        )
        .child(div().text_size(px(12.)).text_color(p.muted).child(message.to_owned()))
        .into_any_element()
}

fn diag_warning_row(text: String, color: Rgba, bg: Rgba, p: Palette) -> AnyElement {
    h_flex()
        .w_full()
        .items_start()
        .gap(px(8.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(10.))
        .bg(bg)
        .child(icon(IconName::CircleAlert, 14., color))
        .child(div().flex_1().min_w(px(0.)).text_size(px(12.)).text_color(p.text).child(text))
        .into_any_element()
}

fn render_log_line(line: &str, p: Palette) -> AnyElement {
    let trimmed = line.trim_end_matches('\r');
    let (stamp, message) = match trimmed.strip_prefix('[') {
        Some(rest) => match rest.find("] ") {
            Some(end) => (Some(&trimmed[..end + 3]), &rest[end + 2..]),
            None => (None, trimmed),
        },
        None => (None, trimmed),
    };
    let lower = message.to_ascii_lowercase();
    let color = if lower.contains("failed") || lower.contains("error") || lower.contains("not found") {
        p.danger
    } else if lower.contains("warning") || lower.contains("disabled") {
        p.orange
    } else if message.starts_with("===") {
        p.accent_bright
    } else {
        p.muted
    };

    let mut row = h_flex().w_full().items_start().gap(px(8.));
    if let Some(stamp) = stamp {
        row = row.child(
            div()
                .flex_shrink_0()
                .font(mono_font())
                .text_size(px(11.))
                .text_color(p.faint)
                .child(stamp.to_owned()),
        );
    }
    row.child(
        div()
            .flex_1()
            .min_w(px(0.))
            .font(mono_font())
            .text_size(px(11.5))
            .text_color(color)
            .child(message.to_owned()),
    )
    .into_any_element()
}
