use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::assets;

pub const APP_NAME: &str = "茜特拉莉工具箱";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CONFIG_FILE_NAME: &str = "rust-config.json";
pub const DB_FILE_NAME: &str = "Userdata.db";

/// 旧版（C#）与新版共用的本地数据根目录。
pub fn local_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("CitlaliToolbox")
}

pub fn config_path() -> PathBuf {
    local_root().join(CONFIG_FILE_NAME)
}

/// 默认数据目录：优先 Documents\CitlaliToolbox（C# 版行为），否则 LOCALAPPDATA\CitlaliToolbox。
pub fn default_data_dir() -> PathBuf {
    if let Some(docs) = directories_documents() {
        let candidate = docs.join("CitlaliToolbox");
        if candidate.exists() {
            return candidate;
        }
    }

    let root = local_root();
    let _ = fs::create_dir_all(&root);
    root
}

fn directories_documents() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|profile| PathBuf::from(profile).join("Documents"))
}

pub fn data_dir_selected(configured: &str) -> PathBuf {
    if configured.trim().is_empty() {
        default_data_dir()
    } else {
        PathBuf::from(configured.trim())
    }
}

pub fn ensure_data_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("无法创建数据目录: {}", path.display()))?;
    fs::create_dir_all(path.join("Repository").join("Snap.ContentDelivery"))?;
    fs::create_dir_all(path.join("ServerCache"))?;
    Ok(())
}

pub fn database_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DB_FILE_NAME)
}

/// 把内置的 FullTrust.exe、UnlockerIsland DLL 与第三方游戏插件投递到数据目录。
/// 每个插件放在独立子目录，避免不同插件都读取同目录的 config.ini 时互相覆盖。
pub fn deliver_content(data_dir: &Path) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let dir = data_dir.join("Repository").join("Snap.ContentDelivery");
    fs::create_dir_all(&dir)?;

    let fulltrust = dir.join("Snap.Hutao.Remastered.FullTrust.exe");
    let island = dir.join(format!("Snap.Hutao.Remastered.UnlockerIsland_{}.dll", assets::UNLOCKER_ISLAND_VERSION));

    let autopickup_dir = dir.join("Autopickup");
    fs::create_dir_all(&autopickup_dir)?;
    let autopickup = autopickup_dir.join("Autopickup.dll");

    let display_cd_dir = dir.join("DisplayCD");
    fs::create_dir_all(&display_cd_dir)?;
    let display_cd = display_cd_dir.join("DisplayCD.dll");

    write_if_changed(&fulltrust, assets::FULLTRUST_EXE)?;
    write_if_changed(&island, assets::UNLOCKER_ISLAND_DLL)?;
    write_if_changed(&autopickup, assets::AUTOPICKUP_DLL)?;
    write_if_changed(&display_cd, assets::DISPLAY_CD_DLL)?;

    Ok((fulltrust, island, autopickup, display_cd))
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Ok(existing) = fs::read(path) {
        if existing == bytes {
            return Ok(());
        }
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}
