//! 内置可复用资产（启动辅助程序、Island DLL、元数据包、图标）。
//!
//! 第三方游戏插件取自 C# 版 Snap.Hutao.Remastered；
//! Island DLL 由同级项目 `CitlaliIsland` 独立构建，启动辅助程序由 `helper/CitlaliHelper` 构建，Rust 侧只负责投递与通信。

pub const HELPER_EXE: &[u8] = include_bytes!("../assets/content_delivery/CitlaliHelper.exe");
pub const ISLAND_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/CitlaliIsland_7.3.0.dll");
pub const ISLAND_VERSION: &str = "7.3.0";
pub const AUTOPICKUP_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/Autopickup.dll");
pub const AUTOPICKUP_VERSION: &str = "1.0.0";
pub const DISPLAY_CD_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/DisplayCD.dll");
pub const DISPLAY_CD_VERSION: &str = "1.1.8";
pub const METADATA_JSON: &[u8] = include_bytes!("../assets/metadata/genshin_metadata.json");
pub const APP_LOGO_PNG: &[u8] = include_bytes!("../assets/icons/InAppLogo.png");
