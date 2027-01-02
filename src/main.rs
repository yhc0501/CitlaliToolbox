#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod background;
mod config;
mod gacha;
mod home;
mod hoyolab;
mod miyoushe;
mod paths;
mod plugins;
mod redeem;
mod ui;
mod update;
mod win;

use gpui_kit::component::{Theme, ThemeMode, TitleBar};
use gpui_kit::*;

fn main() {
    // 未提权时自动以管理员身份重新启动自身；用户取消 UAC 则继续以普通权限运行，
    // 界面中会提示并在设置页提供“以管理员权限重启”按钮。
    if !win::system::is_elevated() && win::system::elevate_self().is_ok() {
        return;
    }

    let config = config::AppConfig::load();
    // 加载内置清单与数据目录中插件自带的覆盖清单，后续界面按生效清单渲染。
    plugins::reload_registry(&config.resolved_data_dir());
    let dark = config.theme != "light";

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(
                if dark { ThemeMode::Dark } else { ThemeMode::Light },
                None,
                cx,
            );

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(90.), px(70.)),
                    size: size(px(1280.), px(760.)),
                })),
                window_min_size: Some(size(px(980.), px(640.))),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::AppView::new(config, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
