//! 内置可复用资产（注入器、Island DLL、元数据包、图标）。
//!
//! 这些文件原样取自 C# 版 Snap.Hutao.Remastered，Rust 侧只负责投递与通信。

pub const FULLTRUST_EXE: &[u8] = include_bytes!("../assets/content_delivery/Snap.Hutao.Remastered.FullTrust.exe");
pub const UNLOCKER_ISLAND_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/Snap.Hutao.Remastered.UnlockerIsland_7.3.0.dll");
pub const UNLOCKER_ISLAND_VERSION: &str = "7.3.0";
pub const AUTOPICKUP_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/Autopickup.dll");
pub const AUTOPICKUP_VERSION: &str = "1.0.0";
pub const DISPLAY_CD_DLL: &[u8] =
    include_bytes!("../assets/content_delivery/DisplayCD.dll");
pub const DISPLAY_CD_VERSION: &str = "1.1.8";
pub const METADATA_BUNDLE: &[u8] = include_bytes!("../assets/metadata/GenshinMetadata.CHS.hutaobin");
pub const APP_LOGO_PNG: &[u8] = include_bytes!("../assets/icons/InAppLogo.png");
