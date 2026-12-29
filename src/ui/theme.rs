use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) bg: Rgba,
    pub(super) bg2: Rgba,
    pub(super) glow: Rgba,
    pub(super) sidebar: Rgba,
    pub(super) card: Rgba,
    pub(super) card_alt: Rgba,
    pub(super) card_hover: Rgba,
    pub(super) border: Rgba,
    pub(super) border_strong: Rgba,
    pub(super) text: Rgba,
    pub(super) muted: Rgba,
    pub(super) faint: Rgba,
    pub(super) accent: Rgba,
    pub(super) accent_bright: Rgba,
    pub(super) accent_soft: Rgba,
    pub(super) accent2: Rgba,
    pub(super) orange: Rgba,
    pub(super) orange_soft: Rgba,
    pub(super) purple: Rgba,
    pub(super) blue: Rgba,
    pub(super) green: Rgba,
    pub(super) pink: Rgba,
    pub(super) danger: Rgba,
    pub(super) input_bg: Rgba,
    pub(super) chip_bg: Rgba,
    pub(super) on_accent: Rgba,
    pub(super) shadow: Rgba,
}

/// 设置页提供的预设主题色（#RRGGBB）。
pub(super) const THEME_COLOR_PRESETS: &[&str] = &[
    "#8B5CF6", "#3B82F6", "#06B6D4", "#10B981", "#F59E0B", "#F97316", "#EF4444", "#EC4899",
];

const DEFAULT_DARK_ACCENT: u32 = 0x8B5CF6;
const DEFAULT_LIGHT_ACCENT: u32 = 0x7B4DDF;

/// 独立于 GPUI 的 RGB 颜色，用于解析配置中的主题色并派生强调色阶。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ThemeColor {
    pub(super) r: u8,
    pub(super) g: u8,
    pub(super) b: u8,
}

impl ThemeColor {
    pub(super) fn from_rgb_u32(value: u32) -> Self {
        Self {
            r: ((value >> 16) & 0xFF) as u8,
            g: ((value >> 8) & 0xFF) as u8,
            b: (value & 0xFF) as u8,
        }
    }

    pub(super) fn to_rgb_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    /// 解析 `#RRGGBB`、`RRGGBB` 或 `#RGB` 格式；无效时返回 None。
    pub(super) fn parse_hex(input: &str) -> Option<Self> {
        let hex = input.trim().strip_prefix('#').unwrap_or(input.trim());
        if !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        let (r, g, b) = match hex.len() {
            3 => {
                let expand = |index: usize| {
                    let digit = hex.as_bytes()[index] as char;
                    u8::from_str_radix(&format!("{digit}{digit}"), 16).ok()
                };
                (expand(0)?, expand(1)?, expand(2)?)
            }
            6 => (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
            ),
            _ => return None,
        };
        Some(Self { r, g, b })
    }

    pub(super) fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn to_rgba(self) -> Rgba {
        rgb(self.to_rgb_u32())
    }

    fn relative_luminance(self) -> f32 {
        fn linear(channel: u8) -> f32 {
            let value = channel as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    fn contrast_with(self, other: ThemeColor) -> f32 {
        let a = self.relative_luminance();
        let b = other.relative_luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

/// 在自定义主题色上选择对比度更高的前景色（白色或深色），避免浅色主题色下文字看不清。
fn foreground_for(color: ThemeColor, dark: bool) -> ThemeColor {
    let white = ThemeColor::from_rgb_u32(0xFFFFFF);
    let dark_fg = if dark {
        ThemeColor::from_rgb_u32(0x0E0B18)
    } else {
        ThemeColor::from_rgb_u32(0x1A1629)
    };
    if color.contrast_with(white) >= color.contrast_with(dark_fg) {
        white
    } else {
        dark_fg
    }
}

fn srgb_to_linear(channel: u8) -> f32 {
    let value = channel as f32 / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.0031308 {
        12.92 * value
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// sRGB -> OKLab 的感知亮度、色度与色相（弧度）。
fn rgb_to_oklch(color: ThemeColor) -> (f32, f32, f32) {
    let r = srgb_to_linear(color.r);
    let g = srgb_to_linear(color.g);
    let b = srgb_to_linear(color.b);
    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;
    let (l_, m_, s_) = (l.cbrt(), m.cbrt(), s.cbrt());
    let lightness = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let b = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;
    (lightness, (a * a + b * b).sqrt(), b.atan2(a))
}

fn oklch_to_linear(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let a = chroma * hue.cos();
    let b = chroma * hue.sin();
    let l_ = lightness + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = lightness - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = lightness - 0.0894841775 * a - 1.2914855480 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

fn oklch_to_rgb(lightness: f32, chroma: f32, hue: f32) -> ThemeColor {
    let in_gamut = |rgb: [f32; 3]| {
        rgb.iter()
            .all(|channel| *channel >= -0.0001 && *channel <= 1.0001)
    };
    let mut mapped_chroma = chroma;
    let mut linear = oklch_to_linear(lightness, mapped_chroma, hue);
    if !in_gamut(linear) {
        let (mut low, mut high) = (0.0_f32, chroma);
        for _ in 0..16 {
            let middle = (low + high) / 2.0;
            if in_gamut(oklch_to_linear(lightness, middle, hue)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        mapped_chroma = low;
        linear = oklch_to_linear(lightness, mapped_chroma, hue);
    }
    ThemeColor {
        r: linear_to_srgb(linear[0]),
        g: linear_to_srgb(linear[1]),
        b: linear_to_srgb(linear[2]),
    }
}

/// 由种子色派生的 OKLCH 色调阶：固定色相，按明度与色度生成深浅色。
struct TonalRamp {
    hue: f32,
    primary_chroma: f32,
    surface_chroma: f32,
}

impl TonalRamp {
    fn from_seed(seed: ThemeColor) -> Self {
        let (_, chroma, hue) = rgb_to_oklch(seed);
        let colored = chroma > 0.008;
        Self {
            hue,
            primary_chroma: if colored {
                (chroma * 1.12 + 0.035).min(0.21)
            } else {
                0.0
            },
            surface_chroma: if colored {
                (chroma * 0.28 + 0.008).min(0.028)
            } else {
                0.0
            },
        }
    }

    fn tone(&self, chroma: f32, lightness: f32) -> ThemeColor {
        oklch_to_rgb(lightness, chroma, self.hue)
    }
}

fn apply_seed_palette(palette: &mut Palette, seed: ThemeColor, dark: bool) {
    let ramp = TonalRamp::from_seed(seed);
    let cp = ramp.primary_chroma;
    let cs = ramp.surface_chroma;
    let accent_lightness = if dark { 0.68 } else { 0.52 };
    let accent = ramp.tone(cp, accent_lightness);

    if dark {
        palette.bg = ramp.tone(cs, 0.155).to_rgba();
        palette.bg2 = ramp.tone(cs, 0.20).to_rgba();
        palette.glow = with_alpha(accent.to_rgba(), 0.16);
        palette.sidebar = ramp.tone(cs, 0.18).to_rgba();
        palette.card = ramp.tone(cs, 0.205).to_rgba();
        palette.card_alt = ramp.tone(cs, 0.25).to_rgba();
        palette.card_hover = ramp.tone(cs, 0.30).to_rgba();
        palette.border = ramp.tone(cs, 0.36).to_rgba();
        palette.border_strong = ramp.tone((cs * 1.1).min(0.038), 0.46).to_rgba();
        palette.text = ramp.tone((cs * 0.35).min(0.012), 0.95).to_rgba();
        palette.muted = ramp.tone((cs * 0.5).min(0.02), 0.76).to_rgba();
        palette.faint = ramp.tone((cs * 0.4).min(0.016), 0.62).to_rgba();
        palette.accent = accent.to_rgba();
        palette.accent_bright = ramp.tone(cp * 0.9, 0.80).to_rgba();
        palette.accent_soft = ramp.tone((cp * 0.55).min(0.06), 0.30).to_rgba();
        palette.accent2 = ramp.tone(cp * 0.8, 0.84).to_rgba();
        palette.pink = ramp.tone(cp * 0.85, 0.78).to_rgba();
        palette.input_bg = ramp.tone(cs, 0.19).to_rgba();
        palette.chip_bg = ramp.tone((cs * 1.05).min(0.032), 0.30).to_rgba();
        palette.on_accent = foreground_for(accent, true).to_rgba();
        palette.shadow = rgba(0x00000066);
    } else {
        palette.bg = ramp.tone(cs, 0.972).to_rgba();
        palette.bg2 = ramp.tone(cs, 0.95).to_rgba();
        palette.glow = with_alpha(accent.to_rgba(), 0.10);
        palette.sidebar = ramp.tone(cs, 0.945).to_rgba();
        palette.card = ramp.tone(cs * 0.7, 0.992).to_rgba();
        palette.card_alt = ramp.tone(cs * 0.9, 0.96).to_rgba();
        palette.card_hover = ramp.tone((cs * 1.05).min(0.032), 0.92).to_rgba();
        palette.border = ramp.tone(cs * 0.9, 0.88).to_rgba();
        palette.border_strong = ramp.tone((cs * 1.1).min(0.036), 0.79).to_rgba();
        palette.text = ramp.tone((cs * 0.35).min(0.012), 0.27).to_rgba();
        palette.muted = ramp.tone((cs * 0.5).min(0.02), 0.50).to_rgba();
        palette.faint = ramp.tone((cs * 0.4).min(0.016), 0.64).to_rgba();
        palette.accent = accent.to_rgba();
        palette.accent_bright = ramp.tone(cp, 0.58).to_rgba();
        palette.accent_soft = ramp.tone((cp * 0.65).min(0.07), 0.925).to_rgba();
        palette.accent2 = ramp.tone(cp, 0.48).to_rgba();
        palette.pink = ramp.tone(cp * 0.85, 0.68).to_rgba();
        palette.input_bg = ramp.tone(cs * 0.6, 0.985).to_rgba();
        palette.chip_bg = ramp.tone((cs * 1.05).min(0.032), 0.915).to_rgba();
        palette.on_accent = foreground_for(accent, false).to_rgba();
        palette.shadow =
            with_alpha(ramp.tone((cs * 0.4).min(0.015), 0.25).to_rgba(), 0.14);
    }
}

/// 当前生效的主题色：未配置或配置无效时回退到对应主题的默认强调色。
pub(super) fn resolve_theme_color(configured: &str, dark: bool) -> ThemeColor {
    ThemeColor::parse_hex(configured).unwrap_or_else(|| {
        ThemeColor::from_rgb_u32(if dark {
            DEFAULT_DARK_ACCENT
        } else {
            DEFAULT_LIGHT_ACCENT
        })
    })
}

pub(super) fn palette(dark: bool, custom_accent: &str) -> Palette {
    let mut palette = if dark {
        Palette {
            bg: rgb(0x0E0B18),
            bg2: rgb(0x171226),
            glow: rgba(0x8B5CF626),
            sidebar: rgb(0x13101F),
            card: rgb(0x1A1629),
            card_alt: rgb(0x211B35),
            card_hover: rgb(0x282041),
            border: rgb(0x2C2444),
            border_strong: rgb(0x443663),
            text: rgb(0xF6F2FF),
            muted: rgb(0xA49BBE),
            faint: rgb(0x746A93),
            accent: rgb(0x8B5CF6),
            accent_bright: rgb(0xB79BFF),
            accent_soft: rgb(0x2C2350),
            accent2: rgb(0xFFD8A8),
            orange: rgb(0xFFB454),
            orange_soft: rgb(0x3D2A14),
            purple: rgb(0xC08CFF),
            blue: rgb(0x72B6FF),
            green: rgb(0x63E0AE),
            pink: rgb(0xF472B6),
            danger: rgb(0xFF7B7B),
            input_bg: rgb(0x120F1F),
            chip_bg: rgb(0x282044),
            on_accent: rgb(0xFFFFFF),
            shadow: rgba(0x00000066),
        }
    } else {
        Palette {
            bg: rgb(0xF4F1FA),
            bg2: rgb(0xEEF0FF),
            glow: rgba(0x8B5CF61A),
            sidebar: rgb(0xFAF8FF),
            card: rgb(0xFFFFFF),
            card_alt: rgb(0xF8F5FE),
            card_hover: rgb(0xEFE8FB),
            border: rgb(0xE6DFF2),
            border_strong: rgb(0xD3C6ED),
            text: rgb(0x20182F),
            muted: rgb(0x695F82),
            faint: rgb(0x968DAD),
            accent: rgb(0x7B4DDF),
            accent_bright: rgb(0x8E5FEA),
            accent_soft: rgb(0xEEE4FF),
            accent2: rgb(0xB26A0C),
            orange: rgb(0xE08A12),
            orange_soft: rgb(0xFFF1DC),
            purple: rgb(0x8B55E8),
            blue: rgb(0x2F7BD8),
            green: rgb(0x1F9A67),
            pink: rgb(0xDB4E97),
            danger: rgb(0xD94B4B),
            input_bg: rgb(0xFBF9FF),
            chip_bg: rgb(0xEFE9FC),
            on_accent: rgb(0xFFFFFF),
            shadow: rgba(0x2E1B5E1F),
        }
    };
    if let Some(seed) = ThemeColor::parse_hex(custom_accent) {
        apply_seed_palette(&mut palette, seed, dark);
    }
    palette
}

fn mix_rgba(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    Rgba {
        r: from.r + (to.r - from.r) * amount,
        g: from.g + (to.g - from.g) * amount,
        b: from.b + (to.b - from.b) * amount,
        a: from.a + (to.a - from.a) * amount,
    }
}

/// 把派生出的完整色调同步到 gpui-component 全局主题，让原生组件也跟随深浅色阶。
fn apply_component_theme(cx: &mut App, p: Palette, dark: bool) {
    let hover = mix_rgba(p.accent, p.accent_bright, 0.65);
    let active = p.accent_bright;
    let link = if dark { p.accent_bright } else { p.accent };
    let accent_fg = if dark { p.accent_bright } else { p.accent };
    Theme::update(cx, |theme| {
        theme.background = p.bg.into();
        theme.foreground = p.text.into();
        theme.border = p.border.into();
        theme.input = p.border_strong.into();
        theme.primary = p.accent.into();
        theme.primary_hover = hover.into();
        theme.primary_active = active.into();
        theme.primary_foreground = p.on_accent.into();
        theme.button_primary = p.accent.into();
        theme.button_primary_hover = hover.into();
        theme.button_primary_active = active.into();
        theme.button_primary_foreground = p.on_accent.into();
        theme.ring = link.into();
        theme.link = link.into();
        theme.link_hover = hover.into();
        theme.link_active = active.into();
        theme.accent = p.accent_soft.into();
        theme.accent_foreground = accent_fg.into();
        theme.secondary = p.card_alt.into();
        theme.secondary_hover = p.card_hover.into();
        theme.secondary_active = p.card_hover.into();
        theme.secondary_foreground = p.text.into();
        theme.button = p.card_alt.into();
        theme.button_hover = p.card_hover.into();
        theme.button_active = p.card_hover.into();
        theme.button_foreground = p.text.into();
        theme.button_secondary = p.card_alt.into();
        theme.button_secondary_hover = p.card_hover.into();
        theme.button_secondary_active = p.card_hover.into();
        theme.button_secondary_foreground = p.text.into();
        theme.muted = p.chip_bg.into();
        theme.muted_foreground = p.muted.into();
        theme.popover = p.card.into();
        theme.popover_foreground = p.text.into();
        theme.caret = p.accent.into();
        theme.selection = p.accent_soft.into();
        theme.drop_target = p.accent_soft.into();
        theme.drag_border = p.accent.into();
        theme.progress_bar = p.card_alt.into();
        theme.scrollbar = p.bg.into();
        theme.scrollbar_thumb = p.border_strong.into();
        theme.scrollbar_thumb_hover = p.accent.into();
        theme.sidebar = p.sidebar.into();
        theme.sidebar_foreground = p.text.into();
        theme.sidebar_border = p.border.into();
        theme.sidebar_accent = p.accent_soft.into();
        theme.sidebar_accent_foreground = accent_fg.into();
        theme.sidebar_primary = p.accent.into();
        theme.sidebar_primary_foreground = p.on_accent.into();
        theme.title_bar = p.bg.into();
        theme.title_bar_border = p.border.into();
        theme.status_bar = p.sidebar.into();
        theme.status_bar_border = p.border.into();
        theme.list_hover = p.card_hover.into();
        theme.list_active = p.accent_soft.into();
        theme.list_active_border = p.accent.into();
        theme.list_even = p.card_alt.into();
        theme.list_head = p.card_alt.into();
        theme.table = p.card.into();
        theme.table_hover = p.card_hover.into();
        theme.table_active = p.accent_soft.into();
        theme.table_active_border = p.accent.into();
        theme.table_even = p.card_alt.into();
        theme.table_head = p.card_alt.into();
        theme.table_row_border = p.border.into();
        theme.tab_bar = p.card_alt.into();
        theme.tab = p.card.into();
        theme.tab_active = p.accent_soft.into();
        theme.tab_active_foreground = accent_fg.into();
        theme.tab_foreground = p.muted.into();
        theme.group_box = p.card_alt.into();
        theme.group_box_foreground = p.text.into();
        theme.skeleton = p.card_alt.into();
        theme.description_list_label = p.card_alt.into();
        theme.description_list_label_foreground = p.text.into();
        theme.overlay = if dark {
            with_alpha(p.bg, 0.75)
        } else {
            with_alpha(p.text, 0.35)
        }
        .into();
    });
}

/// 配置了自定义主题色时覆盖组件主题；否则恢复当前深浅模式的内置主题色。
pub(super) fn sync_component_theme(cx: &mut App, dark: bool, configured: &str) {
    if ThemeColor::parse_hex(configured).is_some() {
        let palette = palette(dark, configured);
        apply_component_theme(cx, palette, dark);
    } else {
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
    }
}

pub(super) fn gradient(angle: f32, from: Rgba, to: Rgba) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.0),
        linear_color_stop(to, 1.0),
    )
}

pub(super) fn ui_font() -> Font {
    Font {
        family: "Microsoft YaHei UI".into(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei".into(),
            "SimSun".into(),
            "Segoe UI".into(),
        ])),
        ..Default::default()
    }
}

/// 诊断页日志与标识符使用的等宽字体，中文回退到界面字体。
pub(super) fn mono_font() -> Font {
    Font {
        family: "Consolas".into(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".into(),
            "Microsoft YaHei".into(),
            "SimSun".into(),
        ])),
        ..Default::default()
    }
}


pub(super) fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: alpha,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        palette, resolve_theme_color, ThemeColor, DEFAULT_DARK_ACCENT, DEFAULT_LIGHT_ACCENT,
    };
    use gpui_kit::rgb;

    #[test]
    fn parses_theme_colors_and_falls_back() {
        assert_eq!(
            ThemeColor::parse_hex("#3b82f6"),
            Some(ThemeColor { r: 0x3B, g: 0x82, b: 0xF6 })
        );
        assert_eq!(
            ThemeColor::parse_hex("0aF"),
            Some(ThemeColor { r: 0x00, g: 0xAA, b: 0xFF })
        );
        assert_eq!(ThemeColor::parse_hex("#12345"), None);
        assert_eq!(ThemeColor::parse_hex("#GGGGGG"), None);
        assert_eq!(
            resolve_theme_color("", true),
            ThemeColor::from_rgb_u32(DEFAULT_DARK_ACCENT)
        );
    }

    #[test]
    fn custom_theme_color_builds_tonal_palette() {
        let default_dark = palette(true, "");
        let default_light = palette(false, "");
        let blue_dark = palette(true, "#3B82F6");
        assert_ne!(blue_dark.accent, default_dark.accent);
        assert_ne!(blue_dark.bg, default_dark.bg);
        assert_ne!(blue_dark.card, default_dark.card);
        assert_ne!(blue_dark.card_alt, default_dark.card_alt);
        assert_ne!(blue_dark.sidebar, default_dark.sidebar);
        assert_ne!(blue_dark.border, default_dark.border);
        assert!(blue_dark.card.b > blue_dark.card.r);

        // 低饱和度的种子色也会得到协调的暖色/冷色背景，而不是只改变强调色。
        let taupe_light = palette(false, "#A89C8A");
        assert_ne!(taupe_light.card_alt, default_light.card_alt);
        assert_ne!(taupe_light.sidebar, default_light.sidebar);
        assert_ne!(taupe_light.border, default_light.border);
        assert!(taupe_light.card_alt.r > taupe_light.card_alt.b);

        // 无效配置回退到默认主题；浅色主题色自动使用深色前景。
        assert_eq!(palette(true, "invalid").bg, default_dark.bg);
        assert_eq!(palette(false, "").accent, rgb(DEFAULT_LIGHT_ACCENT));
        assert_eq!(palette(true, "#FFE066").on_accent, rgb(0x0E0B18));
    }
}
