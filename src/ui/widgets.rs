use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::animation::{ease_in_out_cubic, ease_out_cubic, EffectTransition};
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config::{AppConfig, LaunchSettings};

use super::theme::{gradient, Palette};
use super::AppView;

/// 元素进入时的淡入 + 上滑动画。
pub(super) fn animate_enter(
    element: impl IntoElement + Styled + 'static,
    id: impl Into<ElementId>,
    offset_y: f32,
    duration_ms: u64,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(duration_ms))
        .ease(ease_out_cubic)
        .slide_y(px(offset_y), px(0.))
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// 仅淡入动画（用于遮罩层等不适合位移的元素）。
pub(super) fn animate_fade(
    element: impl IntoElement + Styled + 'static,
    id: impl Into<ElementId>,
    duration_ms: u64,
) -> AnyElement {
    EffectTransition::new(Duration::from_millis(duration_ms))
        .ease(ease_out_cubic)
        .fade(0.0, 1.0)
        .apply(element, id)
        .into_any_element()
}

/// 宽度过渡动画（用于侧边栏折叠/展开）。
pub(super) fn animate_width(
    element: impl IntoElement + Styled + 'static,
    id: impl Into<ElementId>,
    from: f32,
    to: f32,
    duration_ms: u64,
) -> AnyElement {
    element
        .with_animation(
            id,
            Animation::new(Duration::from_millis(duration_ms)).with_easing(ease_in_out_cubic),
            move |el, t| el.w(px(from + (to - from) * t)),
        )
        .into_any_element()
}

pub(super) fn icon(name: IconName, size: f32, color: Rgba) -> Icon {
    Icon::new(name).with_size(px(size)).text_color(color)
}

pub(super) fn icon_tile(name: IconName, bg: Rgba, fg: Rgba, size: f32) -> Div {
    h_flex()
        .size(px(size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.3))
        .bg(bg)
        .child(icon(name, size * 0.5, fg))
}

pub(super) fn chip(text: impl Into<SharedString>, bg: Rgba, fg: Rgba) -> Div {
    div()
        .px(px(9.))
        .py(px(2.5))
        .rounded(px(999.))
        .bg(bg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(text.into())
}

pub(super) fn soft_pill(text: impl Into<SharedString>, dot: Rgba, bg: Rgba, fg: Rgba) -> Div {
    h_flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(999.))
        .bg(bg)
        .child(div().size(px(6.)).rounded(px(999.)).bg(dot))
        .child(div().text_size(px(12.)).text_color(fg).child(text.into()))
}

pub(super) fn card(p: Palette) -> Div {
    v_flex()
        .w_full()
        .p(px(18.))
        .gap(px(10.))
        .rounded(px(16.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow(vec![
            BoxShadow::new(px(0.), px(8.), p.shadow.into()).blur_radius(px(24.))
        ])
}

pub(super) fn title(text: impl Into<SharedString>, p: Palette) -> Div {
    h_flex()
        .items_center()
        .gap(px(8.))
        .child(div().w(px(3.)).h(px(14.)).rounded(px(2.)).bg(gradient(
            180.,
            p.accent_bright,
            p.accent,
        )))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(text.into()),
        )
}

pub(super) fn local_time(time: chrono::DateTime<chrono::Utc>, format: &str) -> String {
    time.with_timezone(&chrono::Local)
        .format(format)
        .to_string()
}

pub(super) fn muted_text(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(12.))
        .text_color(p.muted)
        .child(text.into())
}

pub(super) fn page_header(
    eyebrow: &str,
    heading: &str,
    subtitle: &str,
    p: Palette,
    actions: Option<AnyElement>,
) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            v_flex()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent2)
                        .child(eyebrow.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(heading.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(subtitle.to_owned()),
                ),
        )
        .when_some(actions, |el, actions| el.child(actions))
        .into_any_element()
}

pub(super) type LaunchBoolSetter = fn(&mut LaunchSettings) -> &mut bool;
pub(super) type LaunchStep = fn(&mut LaunchSettings, i32);
pub(super) type ConfigBoolSetter = fn(&mut AppConfig) -> &mut bool;

pub(super) fn setting_row(p: Palette) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(12.))
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .hover(move |style| style.bg(p.card_hover).border_color(p.border_strong))
}

pub(super) fn launch_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    checked: bool,
    view: &Entity<AppView>,
    setter: LaunchBoolSetter,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let desc = desc.into();
    let view = view.clone();
    setting_row(p)
        .child(
            v_flex()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(div().text_size(px(14.)).text_color(p.text).child(label))
                .when(!desc.is_empty(), |el| {
                    el.child(div().text_size(px(11.5)).text_color(p.muted).child(desc))
                }),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .on_click(move |value, _window, cx| {
                    let value = *value;
                    view.update(cx, |this, cx| {
                        *setter(&mut this.config.launch) = value;
                        this.save_config();
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

pub(super) fn config_switch(
    id: &'static str,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
    checked: bool,
    view: &Entity<AppView>,
    setter: ConfigBoolSetter,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let desc = desc.into();
    let view = view.clone();
    setting_row(p)
        .child(
            v_flex()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(div().text_size(px(14.)).text_color(p.text).child(label))
                .when(!desc.is_empty(), |el| {
                    el.child(div().text_size(px(11.5)).text_color(p.muted).child(desc))
                }),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .on_click(move |value, _window, cx| {
                    let value = *value;
                    view.update(cx, |this, cx| {
                        *setter(&mut this.config) = value;
                        this.save_config();
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

pub(super) fn launch_stepper(
    id_prefix: &'static str,
    label: impl Into<SharedString>,
    value: String,
    view: &Entity<AppView>,
    step: LaunchStep,
    p: Palette,
) -> AnyElement {
    let label = label.into();
    let view_dec = view.clone();
    let view_inc = view.clone();
    let dec_id = format!("{id_prefix}-dec");
    let inc_id = format!("{id_prefix}-inc");
    setting_row(p)
        .child(div().text_size(px(14.)).text_color(p.text).child(label))
        .child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(Button::new(dec_id).label("−").compact().outline().on_click(
                    move |_, _, cx| {
                        view_dec.update(cx, |this, cx| {
                            step(&mut this.config.launch, -1);
                            this.save_config();
                            cx.notify();
                        });
                    },
                ))
                .child(
                    div()
                        .w(px(84.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(p.chip_bg)
                        .text_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent2)
                        .child(value),
                )
                .child(Button::new(inc_id).label("+").compact().outline().on_click(
                    move |_, _, cx| {
                        view_inc.update(cx, |this, cx| {
                            step(&mut this.config.launch, 1);
                            this.save_config();
                            cx.notify();
                        });
                    },
                )),
        )
        .into_any_element()
}

