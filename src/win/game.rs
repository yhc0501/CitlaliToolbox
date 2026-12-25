//! 游戏定位、config.ini 读取、启动参数拼装，以及 FullTrust + Island 注入启动链路。

use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use md5::{Digest, Md5};
use regex::Regex;
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY,
};
use windows_sys::Win32::System::Threading::GetProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::assets;
use crate::config::{DelayedProgram, LaunchSettings};
use crate::paths;
use crate::win::fulltrust::FullTrustClient;
use crate::win::island::{IslandEnvironment, IslandShared};
use crate::win::system::{
    close_handle, is_elevated, open_process, process_alive, shell_execute_ex, shell_open,
    terminate_process, to_wide, SendHandle,
};
use super::convert;

pub const CONFIG_FILE: &str = "config.ini";
const YUANSHEN_EXE: &str = "YuanShen.exe";
const GENSHIN_IMPACT_EXE: &str = "GenshinImpact.exe";
const SCRIPT_VERSION_REL: &str = "Persistent\\ScriptVersion";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme {
    pub id: &'static str,
    pub label: &'static str,
    pub is_oversea: bool,
    pub channel: i32,
    pub sub_channel: i32,
    pub launcher_id: &'static str,
    pub game_id: &'static str,
}

/// 与原版非兼容专用方案一致的区服列表。
pub const SCHEMES: &[Scheme] = &[
    Scheme {
        id: "cn-official",
        label: "国服 · 官方",
        is_oversea: false,
        channel: 1,
        sub_channel: 1,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-default",
        label: "国服 · 官方（默认渠道）",
        is_oversea: false,
        channel: 1,
        sub_channel: 0,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-no-taptap",
        label: "国服 · 官方（无 TapTap）",
        is_oversea: false,
        channel: 1,
        sub_channel: 2,
        launcher_id: "jGHBHlcOq1",
        game_id: "1Z8W5NHUQb",
    },
    Scheme {
        id: "cn-bilibili",
        label: "国服 · B 站",
        is_oversea: false,
        channel: 14,
        sub_channel: 0,
        launcher_id: "umfgRO5gh5",
        game_id: "T2S0Gz4Dr2",
    },
    Scheme {
        id: "os-default",
        label: "国际服 · 官方（默认渠道）",
        is_oversea: true,
        channel: 1,
        sub_channel: 0,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-official",
        label: "国际服 · 官方",
        is_oversea: true,
        channel: 1,
        sub_channel: 1,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-epic",
        label: "国际服 · Epic",
        is_oversea: true,
        channel: 1,
        sub_channel: 3,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
    Scheme {
        id: "os-google",
        label: "国际服 · Google",
        is_oversea: true,
        channel: 1,
        sub_channel: 6,
        launcher_id: "VYTpXlbWo8",
        game_id: "gopR6Cufr3",
    },
];

pub fn scheme_by_id(id: &str) -> Option<&'static Scheme> {
    SCHEMES.iter().find(|scheme| scheme.id == id)
}

fn remove_if_exists(path: &Path) {
    if path.is_file() {
        let _ = fs::remove_file(path);
    }
}

fn remove_dir_if_exists(path: &Path) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    }
}

fn md5_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Md5::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn http_get_json(url: &str, timeout: Duration) -> Result<serde_json::Value> {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(timeout))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent = config.new_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "CitlaliToolbox/0.1")
        .call()
        .map_err(|error| anyhow!("网络请求失败: {error}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| anyhow!("读取响应失败: {error}"))?;
    serde_json::from_str(&text).map_err(|error| anyhow!("解析响应失败: {error}"))
}

fn download_file(url: &str, destination: &Path) -> Result<()> {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent = config.new_agent();
    let mut response = agent
        .get(url)
        .header("User-Agent", "CitlaliToolbox/0.1")
        .call()
        .map_err(|error| anyhow!("网络请求失败: {error}"))?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = destination.with_extension("download");
    {
        let mut output = File::create(&tmp)?;
        let mut reader = response.body_mut().as_reader();
        io::copy(&mut reader, &mut output)?;
    }
    if destination.exists() {
        let _ = fs::remove_file(destination);
    }
    fs::rename(&tmp, destination)?;
    Ok(())
}

fn extract_zip(zip_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).with_context(|| format!("无法打开压缩包: {}", zip_path.display()))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
            continue;
        };
        let out_path = target_dir.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = File::create(&out_path)?;
        io::copy(&mut entry, &mut output)?;
    }
    Ok(())
}

/// 切换区服前确保游戏目录中的渠道 SDK 与目标区服一致。
/// 国服官方与 B 站使用相同的游戏资源，但 B 站需要额外的渠道 SDK。
fn ensure_channel_sdk(data_dir: &Path, game_dir: &Path, scheme: &Scheme) -> Result<()> {
    let delete_sdk_files = |game_dir: &Path| {
        for data_dir_name in ["YuanShen_Data", "GenshinImpact_Data"] {
            let plugins = game_dir.join(data_dir_name).join("Plugins");
            remove_if_exists(&plugins.join("PCGameSDK.dll"));
            remove_if_exists(&plugins.join("EOSSDK-Win64-Shipping.dll"));
            remove_if_exists(&plugins.join("PluginEOSSDK.dll"));
            remove_dir_if_exists(&plugins.join("BLPlatform64"));
        }
        remove_if_exists(&game_dir.join("sdk_pkg_version"));
    };

    let is_bilibili = !scheme.is_oversea && scheme.channel == 14;
    if !is_bilibili {
        // 官方渠道与国际服都不需要渠道 SDK，清理上一次切换到 B 站时留下的文件。
        delete_sdk_files(game_dir);
        return Ok(());
    }

    let sdk_path = game_dir
        .join("YuanShen_Data")
        .join("Plugins")
        .join("PCGameSDK.dll");
    if sdk_path.is_file() {
        return Ok(());
    }

    set_status(|status| {
        status.message = "正在准备 B 站区服组件…".to_owned();
    });

    let url = format!(
        "https://hyp-api.mihoyo.com/hyp/hyp-connect/api/getGameChannelSDKs?channel={}&game_ids%5B%5D={}&launcher_id={}&sub_channel={}",
        scheme.channel, scheme.game_id, scheme.launcher_id, scheme.sub_channel
    );
    let value = http_get_json(&url, Duration::from_secs(30)).context("获取区服组件信息失败")?;
    let retcode = value.get("retcode").and_then(serde_json::Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        let message = value
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("未知错误");
        bail!("获取区服组件信息失败: {message} (retcode={retcode})");
    }
    let sdk = value
        .get("data")
        .and_then(|data| data.get("game_channel_sdks"))
        .and_then(serde_json::Value::as_array)
        .and_then(|list| list.first())
        .ok_or_else(|| anyhow!("未找到 B 站区服组件信息"))?;
    let pkg = sdk
        .get("channel_sdk_pkg")
        .ok_or_else(|| anyhow!("B 站区服组件信息不完整"))?;
    let pkg_url = pkg
        .get("url")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| anyhow!("B 站区服组件下载地址缺失"))?;
    let expected_md5 = pkg
        .get("md5")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let expected_size = pkg
        .get("size")
        .and_then(|size| {
            size.as_u64()
                .or_else(|| size.as_str().and_then(|text| text.parse::<u64>().ok()))
        })
        .unwrap_or(0);

    let cache_dir = data_dir.join("ServerCache").join("ChannelSDK");
    fs::create_dir_all(&cache_dir)?;
    let cache_name = if expected_md5.is_empty() {
        "bilibili-sdk.zip".to_owned()
    } else {
        format!("{expected_md5}.zip")
    };
    let zip_path = cache_dir.join(cache_name);
    let cache_ok = zip_path
        .metadata()
        .map(|meta| expected_size == 0 || meta.len() == expected_size)
        .unwrap_or(false)
        && (expected_md5.is_empty()
            || md5_file(&zip_path)
                .map(|actual| actual.eq_ignore_ascii_case(&expected_md5))
                .unwrap_or(false));
    if !cache_ok {
        download_file(pkg_url, &zip_path).context("下载 B 站区服组件失败")?;
        if expected_size != 0 {
            let actual_size = zip_path.metadata().map(|meta| meta.len()).unwrap_or(0);
            if actual_size != expected_size {
                let _ = fs::remove_file(&zip_path);
                bail!("下载的 B 站区服组件大小不正确");
            }
        }
        if !expected_md5.is_empty() {
            let actual_md5 = md5_file(&zip_path).unwrap_or_default();
            if !actual_md5.eq_ignore_ascii_case(&expected_md5) {
                let _ = fs::remove_file(&zip_path);
                bail!("下载的 B 站区服组件校验失败");
            }
        }
    }

    delete_sdk_files(game_dir);
    extract_zip(&zip_path, game_dir).context("解压 B 站区服组件失败")?;
    if !sdk_path.is_file() {
        bail!("B 站区服组件解压后未找到 PCGameSDK.dll");
    }
    set_status(|status| {
        status.message = "区服组件已就绪".to_owned();
    });
    Ok(())
}

/// 目标区服在指定游戏目录下对应的可执行文件路径。
pub fn target_exe_path(game_dir: &Path, scheme: &Scheme) -> PathBuf {
    game_dir.join(if scheme.is_oversea {
        GENSHIN_IMPACT_EXE
    } else {
        YUANSHEN_EXE
    })
}

/// 根据目标区服选择对应的游戏可执行文件（仅在同一目录下查找）。
pub fn exe_for_scheme(game_exe: &Path, scheme: &Scheme) -> Result<PathBuf> {
    let wanted = if scheme.is_oversea {
        GENSHIN_IMPACT_EXE
    } else {
        YUANSHEN_EXE
    };
    let current = game_exe
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if current.eq_ignore_ascii_case(wanted) {
        return Ok(game_exe.to_path_buf());
    }
    let dir = game_exe
        .parent()
        .ok_or_else(|| anyhow!("无效的游戏路径"))?;
    let candidate = dir.join(wanted);
    if candidate.is_file() {
        return Ok(candidate);
    }
    bail!(
        "当前游戏目录缺少 {wanted}，无法切换到「{}」（需要对应区服的游戏文件）",
        scheme.label
    )
}

/// 将目标区服的 channel / sub_channel 写入游戏 config.ini。
pub fn apply_scheme_config(game_dir: &Path, scheme: &Scheme) -> Result<()> {
    let path = game_dir.join(CONFIG_FILE);
    let text = fs::read_to_string(&path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut changed = false;
    let mut out = String::with_capacity(text.len() + 16);
    for line in text.lines() {
        let trimmed = line.trim_start();
        let indent_len = line.len() - trimmed.len();
        let mut handled = false;
        if let Some((key, value)) = trimmed.split_once('=') {
            let key_trim = key.trim();
            let wanted = if key_trim.eq_ignore_ascii_case("channel") {
                Some(scheme.channel.to_string())
            } else if key_trim.eq_ignore_ascii_case("sub_channel") {
                Some(scheme.sub_channel.to_string())
            } else {
                None
            };
            if let Some(wanted) = wanted {
                if value.trim() != wanted {
                    out.push_str(&line[..indent_len]);
                    out.push_str(key);
                    out.push('=');
                    out.push_str(&wanted);
                    changed = true;
                } else {
                    out.push_str(line);
                }
                handled = true;
            }
        }
        if !handled {
            out.push_str(line);
        }
        out.push_str(newline);
    }
    if changed {
        fs::write(&path, out).with_context(|| format!("写入 {} 失败", path.display()))?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct GameInfo {
    pub exe_path: PathBuf,
    pub game_dir: PathBuf,
    pub is_oversea: bool,
    pub channel: i32,
    pub sub_channel: i32,
    pub config_version: Option<String>,
    pub script_version: Option<String>,
    pub installed_version: Option<String>,
}

impl GameInfo {
    pub fn read(exe_path: &Path) -> Result<Self> {
        if !exe_path.is_file() {
            bail!("未找到游戏可执行文件: {}", exe_path.display());
        }
        let game_dir = exe_path
            .parent()
            .ok_or_else(|| anyhow!("无效的游戏路径"))?
            .to_path_buf();
        let file_name = exe_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_uppercase();
        let is_oversea = match file_name.as_str() {
            "YUANSHEN.EXE" => false,
            "GENSHINIMPACT.EXE" => true,
            _ => bail!("无效的游戏可执行文件名: {file_name}（需要 YuanShen.exe 或 GenshinImpact.exe）"),
        };

        let config_path = game_dir.join(CONFIG_FILE);
        let ini = read_ini(&config_path).unwrap_or_default();
        let channel = ini
            .get("channel")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(1);
        let sub_channel = ini
            .get("sub_channel")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(1);
        let config_version = ini
            .get("game_version")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let data_dir_name = if is_oversea {
            "GenshinImpact_Data"
        } else {
            "YuanShen_Data"
        };
        let script_path = game_dir.join(data_dir_name).join(SCRIPT_VERSION_REL);
        let script_version = fs::read_to_string(&script_path)
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|value| !value.is_empty());

        let installed_version = match (&config_version, &script_version) {
            (Some(a), Some(b)) if normalize_version(a) != normalize_version(b) => None,
            (Some(a), _) => Some(a.clone()),
            (_, Some(b)) => Some(b.clone()),
            _ => None,
        };

        Ok(Self {
            exe_path: exe_path.to_path_buf(),
            game_dir,
            is_oversea,
            channel,
            sub_channel,
            config_version,
            script_version,
            installed_version,
        })
    }

    pub fn scheme_label(&self) -> String {
        let server = if self.is_oversea {
            "国际服"
        } else if self.channel == 14 {
            "Bilibili"
        } else {
            "国服"
        };
        format!("{server} | channel {} | sub_channel {}", self.channel, self.sub_channel)
    }

    pub fn version_label(&self) -> String {
        match &self.installed_version {
            Some(version) => version.clone(),
            None => "未知（config.ini / ScriptVersion 缺失或版本冲突）".to_owned(),
        }
    }
}

fn normalize_version(text: &str) -> String {
    let mut parts: Vec<u32> = text
        .trim()
        .split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3])
}

pub fn read_ini(path: &Path) -> Result<HashMap<String, String>> {
    let text = fs::read_to_string(path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('[') || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    Ok(map)
}

/// 通过 Unity 的 output_log.txt 自动定位游戏（与 C# 版 `UnityLogGameLocator` 相同思路）。
pub fn auto_locate_game() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let local_low = PathBuf::from(appdata).parent()?.join("LocalLow");

    let candidates = [
        local_low.join("miHoYo").join("Genshin Impact").join("output_log.txt"),
        local_low.join("miHoYo").join("原神").join("output_log.txt"),
    ];

    let regex = Regex::new(r"(?i)[A-Za-z]:[\\/].+?(?:GenshinImpact|YuanShen)(?=_Data)").ok()?;

    for log_path in candidates {
        let Ok(content) = fs::read_to_string(&log_path) else {
            continue;
        };
        if let Some(mat) = regex.find(&content) {
            let exe = PathBuf::from(format!("{}.exe", mat.as_str()));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

/// 拼装 Unity 启动参数，顺序与 C# 版 `GameProcessFactory.CreateForDefault` 一致。
pub fn build_command_line(settings: &LaunchSettings, auth_ticket: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if settings.borderless {
        parts.push("-popupwindow".to_owned());
    }
    if settings.exclusive {
        parts.push("-window-mode".to_owned());
        parts.push("exclusive".to_owned());
    }
    parts.push("-screen-fullscreen".to_owned());
    parts.push(if settings.fullscreen { "1" } else { "0" }.to_owned());
    if settings.width_enabled {
        parts.push("-screen-width".to_owned());
        parts.push(settings.screen_width.to_string());
    }
    if settings.height_enabled {
        parts.push("-screen-height".to_owned());
        parts.push(settings.screen_height.to_string());
    }
    if settings.monitor_enabled {
        parts.push("-monitor".to_owned());
        parts.push(settings.monitor.to_string());
    }
    if settings.platform_enabled {
        parts.push("-platform_type".to_owned());
        parts.push(settings.platform_type.clone());
    }
    if let Some(ticket) = auth_ticket {
        if !ticket.is_empty() {
            parts.push(format!("login_auth_ticket={ticket}"));
        }
    }
    parts.join(" ")
}

#[derive(Debug, Clone, Default)]
pub struct GameStatus {
    pub running: bool,
    pub pid: u32,
    pub island_state: u32,
    pub message: String,
}

static STATUS: OnceLock<Mutex<GameStatus>> = OnceLock::new();
static LIVE_SETTINGS: OnceLock<Mutex<Option<LaunchSettings>>> = OnceLock::new();

fn status_cell() -> &'static Mutex<GameStatus> {
    STATUS.get_or_init(|| Mutex::new(GameStatus::default()))
}

fn live_settings_cell() -> &'static Mutex<Option<LaunchSettings>> {
    LIVE_SETTINGS.get_or_init(|| Mutex::new(None))
}

/// 保存界面最新设置，供游戏运行中的注入环境实时读取。
pub fn set_live_settings(settings: &LaunchSettings) {
    if let Ok(mut guard) = live_settings_cell().lock() {
        *guard = Some(settings.clone());
    }
}

fn current_live_settings(fallback: &LaunchSettings) -> LaunchSettings {
    live_settings_cell()
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_else(|| fallback.clone())
}

pub fn status() -> GameStatus {
    status_cell().lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn set_status(update: impl FnOnce(&mut GameStatus)) {
    if let Ok(mut guard) = status_cell().lock() {
        update(&mut guard);
    }
}

pub fn is_running() -> bool {
    status().running
}

pub fn kill_game() {
    let current = status();
    if current.running && current.pid > 0 {
        match open_process(current.pid) {
            Ok(handle) => {
                terminate_process(handle);
                close_handle(handle);
                set_status(|status| status.message = "已请求结束游戏进程".to_owned());
            }
            Err(error) => set_status(|status| status.message = format!("结束游戏失败: {error}")),
        }
    }
}

fn backup_config(data_dir: &Path, game_dir: &Path, is_oversea: bool) {
    let source = game_dir.join(CONFIG_FILE);
    if !source.is_file() {
        return;
    }
    let cache = data_dir.join("ServerCache");
    let _ = fs::create_dir_all(&cache);
    let name = if is_oversea {
        "config_oversea.ini"
    } else {
        "config_cn.ini"
    };
    let _ = fs::copy(source, cache.join(name));
}

/// 按面板设置生成自动拾取插件读取的配置文件（config.ini / Autopickup.ini）。
fn write_autopickup_config(dir: &Path, settings: &LaunchSettings) -> Result<()> {
    fn bool_value(value: bool) -> &'static str {
        if value {
            "1"
        } else {
            "0"
        }
    }
    fn clean_line(text: &str) -> String {
        text.chars()
            .map(|ch| if ch == '\r' || ch == '\n' { ' ' } else { ch })
            .collect::<String>()
            .trim()
            .to_owned()
    }
    let preset = settings.autopickup_preset.clamp(1, 3);
    let content = format!(
        "[General]\n\
Name = Autopickup\n\
Description = 自动拾取名单中的物品\n\
Developer = 花生\n\
File = Autopickup.dll\n\
Version = {version}\n\
GameVersion = 7.3\n\
\n\
[Option_1]\n\
Name = 总开关\n\
Type = Bool\n\
Value = {master}\n\
\n\
[Option_2]\n\
Name = 1星掉落物\n\
Type = Bool\n\
Value = {star1}\n\
\n\
[Option_3]\n\
Name = 2星掉落物\n\
Type = Bool\n\
Value = {star2}\n\
\n\
[Option_4]\n\
Name = 3星掉落物\n\
Type = Bool\n\
Value = {star3}\n\
\n\
[Option_5]\n\
Name = 4星掉落物\n\
Type = Bool\n\
Value = {star4}\n\
\n\
[Option_6]\n\
Name = 圣遗物\n\
Type = Bool\n\
Value = {artifact}\n\
\n\
[Option_7]\n\
Name = 黑名单预设(1/2/3)\n\
Type = Int\n\
Value = {preset}\n\
\n\
[Option_8]\n\
Name = 采集物品\n\
Type = Bool\n\
Value = {collectible}\n\
\n\
PresetNames1 = {preset1}\n\
PresetNames2 = {preset2}\n\
PresetNames3 = {preset3}\n",
        version = assets::AUTOPICKUP_VERSION,
        master = bool_value(settings.autopickup_enabled),
        star1 = bool_value(settings.autopickup_star1),
        star2 = bool_value(settings.autopickup_star2),
        star3 = bool_value(settings.autopickup_star3),
        star4 = bool_value(settings.autopickup_star4),
        artifact = bool_value(settings.autopickup_artifact),
        collectible = bool_value(settings.autopickup_collectible),
        preset = preset,
        preset1 = clean_line(&settings.autopickup_blacklist1),
        preset2 = clean_line(&settings.autopickup_blacklist2),
        preset3 = clean_line(&settings.autopickup_blacklist3),
    );
    fs::write(dir.join("config.ini"), &content)
        .with_context(|| format!("写入 {} 失败", dir.join("config.ini").display()))?;
    fs::write(dir.join("Autopickup.ini"), &content)
        .with_context(|| format!("写入 {} 失败", dir.join("Autopickup.ini").display()))?;
    Ok(())
}

/// 按面板设置生成「显示全队技能CD」插件读取的配置文件。
fn write_display_cd_config(dir: &Path, settings: &LaunchSettings) -> Result<()> {
    fn bool_value(value: bool) -> &'static str {
        if value {
            "1"
        } else {
            "0"
        }
    }
    let content = format!(
        "[General]\n\
Name = 显示全队技能CD\n\
Description = 可显示前后台角色技能的剩余冷却时间和充能进度\n\
Developer = 风间千雪\n\
File = DisplayCD.dll\n\
Version = {version}\n\
GameVersion = 7.3\n\
\n\
[ShowElementalSkillCD]\n\
Name = 显示元素战技CD\n\
Type = bool\n\
Value = {skill}\n\
\n\
[ShowElementalBurstCD]\n\
Name = 显示元素爆发CD\n\
Type = bool\n\
Value = {burst}\n\
\n\
[ShowChargeIndicators]\n\
Name = 显示战技充能次数\n\
Type = bool\n\
Value = {charge}\n\
\n\
[ShowElementalBurstEnergy]\n\
Name = 显示元素爆发充能\n\
Type = bool\n\
Value = {energy}\n\
\n\
[AlwaysShowElementalBurstIcon]\n\
Name = 始终显示元素爆发图标\n\
Type = bool\n\
Value = {always_icon}\n",
        version = assets::DISPLAY_CD_VERSION,
        skill = bool_value(settings.skill_cd_skill),
        burst = bool_value(settings.skill_cd_burst),
        charge = bool_value(settings.skill_cd_charge),
        energy = bool_value(settings.skill_cd_energy),
        always_icon = bool_value(settings.skill_cd_always_icon),
    );
    let path = dir.join("config.ini");
    fs::write(&path, &content).with_context(|| format!("写入 {} 失败", path.display()))?;
    Ok(())
}

fn resolve_island_dll(data_dir: &Path, info: &GameInfo) -> Result<PathBuf> {
    let repo = data_dir.join("Repository").join("Snap.ContentDelivery");
    let wanted_version = info
        .installed_version
        .clone()
        .unwrap_or_else(|| assets::UNLOCKER_ISLAND_VERSION.to_owned());
    let wanted = repo.join(format!(
        "Snap.Hutao.Remastered.UnlockerIsland_{wanted_version}.dll"
    ));
    if wanted.is_file() {
        return Ok(wanted);
    }

    let fallback = repo.join(format!(
        "Snap.Hutao.Remastered.UnlockerIsland_{}.dll",
        assets::UNLOCKER_ISLAND_VERSION
    ));
    if fallback.is_file() && info.installed_version.is_none() {
        return Ok(fallback);
    }

    bail!(
        "当前游戏版本（{wanted_version}）暂不支持增强功能（内置支持 {built} 版本）。\n请更新工具箱以匹配游戏版本。",
        built = assets::UNLOCKER_ISLAND_VERSION
    );
}

/// 启动游戏。`island_enabled` 时启用增强功能，否则普通启动。
pub fn launch_game(
    data_dir: &Path,
    settings: &LaunchSettings,
    game_exe: &Path,
    advanced_start_enabled: bool,
    advanced_program: &str,
    delayed_programs: &[DelayedProgram],
    auth_ticket: Option<&str>,
) -> Result<u32> {
    if is_running() {
        bail!("游戏已经在运行中");
    }
    set_live_settings(settings);

    let scheme = scheme_by_id(settings.scheme.trim());
    paths::ensure_data_dir(data_dir)?;
    let mut input_exe = game_exe.to_path_buf();
    if !input_exe.is_file() {
        if let Some(scheme) = scheme {
            if let Some(dir) = game_exe.parent() {
                let candidate = target_exe_path(dir, scheme);
                if candidate.is_file() {
                    input_exe = candidate;
                }
            }
        }
    }
    let initial_info = GameInfo::read(&input_exe)?;
    let effective_exe = match scheme {
        Some(scheme) if initial_info.is_oversea == scheme.is_oversea => {
            exe_for_scheme(&input_exe, scheme)?
        }
        Some(scheme) => {
            convert::ensure_target_executable(data_dir, &initial_info, scheme, &|message| {
                set_status(|status| status.message = message);
            })?
        }
        None => input_exe,
    };
    let info = GameInfo::read(&effective_exe)?;
    if let Some(scheme) = scheme {
        ensure_channel_sdk(data_dir, &info.game_dir, scheme)?;
        apply_scheme_config(&info.game_dir, scheme)?;
    }
    let (fulltrust_path, _, autopickup_path, display_cd_path) =
        paths::deliver_content(data_dir)?;
    backup_config(data_dir, &info.game_dir, info.is_oversea);

    let args = build_command_line(settings, auth_ticket);
    let exe = info.exe_path.to_string_lossy().into_owned();
    let game_dir = info.game_dir.to_string_lossy().into_owned();

    // 米游社账号登录会改写注册表中的自动登录凭据，记录快照并在游戏退出后恢复。
    let registry_restore = if settings.use_hoyolab_account && auth_ticket.is_some() {
        snapshot_registry(info.is_oversea).map(|data| (info.is_oversea, data))
    } else {
        None
    };

    let run_as = !is_elevated();
    let result: Result<u32> = (|| {
        let use_fulltrust = settings.island_enabled
            || settings.autopickup_enabled
            || settings.skill_cd_enabled;
        if !use_fulltrust {
            let handle = shell_execute_ex(&exe, &args, &game_dir, run_as)?
                .ok_or_else(|| anyhow!("未能获取游戏进程句柄"))?;
            let pid = unsafe { GetProcessId(handle) };
            spawn_monitor(
                pid,
                handle,
                None,
                settings.clone(),
                registry_restore.clone(),
            );
            return Ok(pid);
        }

        let island_dll = if settings.island_enabled {
            Some(resolve_island_dll(data_dir, &info)?)
        } else {
            None
        };

        let fulltrust_w = fulltrust_path.to_string_lossy().into_owned();
        let data_dir_w = data_dir.to_string_lossy().into_owned();
        if let Some(handle) = shell_execute_ex(&fulltrust_w, "", &data_dir_w, run_as)
            .context("启动游戏增强组件失败")?
        {
            close_handle(handle);
        }

        let mut client = FullTrustClient::connect(Duration::from_secs(15))?;
        client.create(&exe, &args, &game_dir)?;
        let pid = client.start_process()?;
        let handle = open_process(pid)?;

        let mut shared = None;
        if let Some(island_dll) = island_dll {
            let env = IslandEnvironment::init(settings, info.is_oversea);
            let island_shared = IslandShared::create(env)?;
            let island_dll_w = island_dll.to_string_lossy().into_owned();
            client.load_library("Island", &island_dll_w)?;
            shared = Some(island_shared);
        }

        if settings.autopickup_enabled {
            let autopickup_dir = autopickup_path
                .parent()
                .ok_or_else(|| anyhow!("无效的自动拾取插件路径"))?;
            write_autopickup_config(autopickup_dir, settings)
                .context("写入自动拾取插件配置失败")?;
            let autopickup_w = autopickup_path.to_string_lossy().into_owned();
            client
                .load_library("Autopickup::Autopickup.dll", &autopickup_w)
                .context("加载自动拾取插件失败")?;
        }

        if settings.skill_cd_enabled {
            let display_cd_dir = display_cd_path
                .parent()
                .ok_or_else(|| anyhow!("无效的技能 CD 显示插件路径"))?;
            write_display_cd_config(display_cd_dir, settings)
                .context("写入技能 CD 显示插件配置失败")?;
            let display_cd_w = display_cd_path.to_string_lossy().into_owned();
            client
                .load_library("DisplayCD::DisplayCD.dll", &display_cd_w)
                .context("加载技能 CD 显示插件失败")?;
        }

        client.resume_main_thread()?;

        spawn_monitor(
            pid,
            handle,
            shared,
            settings.clone(),
            registry_restore.clone(),
        );
        Ok(pid)
    })();

    match result {
        Ok(pid) => {
            set_status(|status| {
                status.running = true;
                status.pid = pid;
                status.island_state = 0;
                status.message = "游戏已启动".to_owned();
            });
            spawn_extra_programs(advanced_start_enabled, advanced_program, delayed_programs);
            spawn_bettergi(pid, settings.bettergi_enabled, &settings.bettergi_path);
            Ok(pid)
        }
        Err(error) => {
            if let Some((is_oversea, data)) = &registry_restore {
                restore_registry(*is_oversea, data);
            }
            set_status(|status| {
                status.running = false;
                status.pid = 0;
                status.message = format!("启动失败: {error}");
            });
            Err(error)
        }
    }
}

fn registry_target(is_oversea: bool) -> (&'static str, &'static str) {
    if is_oversea {
        (
            "Software\\miHoYo\\Genshin Impact",
            "MIHOYOSDK_ADL_PROD_OVERSEA_h1158948810",
        )
    } else {
        ("Software\\miHoYo\\原神", "MIHOYOSDK_ADL_PROD_CN_h3123967166")
    }
}

fn snapshot_registry(is_oversea: bool) -> Option<Vec<u8>> {
    unsafe {
        let (subkey, value) = registry_target(is_oversea);
        let subkey_w = to_wide(subkey);
        let value_w = to_wide(value);
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return None;
        }
        let mut kind = 0u32;
        let mut size = 0u32;
        let query_size = RegQueryValueExW(
            key,
            value_w.as_ptr(),
            null(),
            &mut kind,
            null_mut(),
            &mut size,
        );
        if query_size != 0 || size == 0 {
            RegCloseKey(key);
            return None;
        }
        let mut data = vec![0u8; size as usize];
        let ok = RegQueryValueExW(
            key,
            value_w.as_ptr(),
            null(),
            &mut kind,
            data.as_mut_ptr(),
            &mut size,
        ) == 0;
        RegCloseKey(key);
        if ok {
            data.truncate(size as usize);
            Some(data)
        } else {
            None
        }
    }
}

fn restore_registry(is_oversea: bool, data: &[u8]) {
    unsafe {
        let (subkey, value) = registry_target(is_oversea);
        let subkey_w = to_wide(subkey);
        let value_w = to_wide(value);
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return;
        }
        RegSetValueExW(
            key,
            value_w.as_ptr(),
            0,
            REG_BINARY,
            data.as_ptr(),
            data.len() as u32,
        );
        RegCloseKey(key);
    }
}

struct WindowSearch {
    pid: u32,
    found: bool,
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam as *mut WindowSearch);
    if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == search.pid {
            search.found = true;
            return 0;
        }
    }
    1
}

fn process_has_window(pid: u32) -> bool {
    let mut search = WindowSearch { pid, found: false };
    unsafe {
        EnumWindows(
            Some(enum_window_proc),
            (&mut search as *mut WindowSearch) as LPARAM,
        );
    }
    search.found
}

/// 等待游戏主窗口出现后启动 BetterGI。
fn spawn_bettergi(pid: u32, enabled: bool, path: &str) {
    if !enabled {
        return;
    }
    let custom_path = path.trim().to_owned();
    thread::spawn(move || {
        let Ok(handle) = open_process(pid) else {
            set_status(|status| {
                status.message = "启动 BetterGI 失败：无法获取游戏进程".to_owned();
            });
            return;
        };
        let deadline = Instant::now() + Duration::from_secs(180);
        let mut window_found = false;
        while Instant::now() < deadline {
            if process_has_window(pid) {
                window_found = true;
                break;
            }
            if !process_alive(handle) {
                break;
            }
            thread::sleep(Duration::from_millis(300));
        }
        close_handle(handle);
        if !window_found {
            set_status(|status| {
                status.message = "启动 BetterGI 失败：未检测到游戏窗口".to_owned();
            });
            return;
        }

        let result = if custom_path.is_empty() {
            shell_open("bettergi://start", "", "")
        } else if Path::new(&custom_path).is_file() {
            shell_open(&custom_path, "", "")
        } else {
            Err(anyhow!("未找到 BetterGI 程序: {custom_path}"))
        };
        match result {
            Ok(()) => set_status(|status| {
                status.message = "BetterGI 已启动".to_owned();
            }),
            Err(error) => set_status(|status| {
                status.message = format!("启动 BetterGI 失败: {error}");
            }),
        }
    });
}

fn spawn_monitor(
    pid: u32,
    handle: HANDLE,
    island: Option<IslandShared>,
    settings: LaunchSettings,
    registry_restore: Option<(bool, Vec<u8>)>,
) {
    let handle = SendHandle(handle);
    thread::spawn(move || {
        let mut bad_state_count = 0u32;
        loop {
            if !process_alive(handle.get()) {
                break;
            }

            if let Some(shared) = &island {
                let current_settings = current_live_settings(&settings);
                shared.update(&current_settings, pid);
                let view = shared.view();
                set_status(|status| {
                    status.running = true;
                    status.pid = pid;
                    status.island_state = view.state;
                });
                if view.state == 0 || view.state == 3 {
                    bad_state_count += 1;
                    if bad_state_count >= 10 {
                        set_status(|status| {
                            status.message = "增强功能未能正常初始化，请尝试重新启动游戏".to_owned();
                        });
                    }
                } else {
                    bad_state_count = 0;
                }
            }

            thread::sleep(Duration::from_millis(500));
        }

        close_handle(handle.get());
        if let Some((is_oversea, data)) = &registry_restore {
            restore_registry(*is_oversea, data);
        }
        set_status(|status| {
            status.running = false;
            status.pid = 0;
            status.island_state = 0;
            status.message = "游戏进程已退出".to_owned();
        });
    });
}

fn spawn_extra_programs(
    advanced_start_enabled: bool,
    advanced_program: &str,
    delayed_programs: &[DelayedProgram],
) {
    if advanced_start_enabled && !advanced_program.trim().is_empty() {
        let program = advanced_program.to_owned();
        thread::spawn(move || {
            let path = Path::new(program.trim());
            if path.is_file() {
                let _ = shell_open(&program, "", "");
            }
        });
    }

    let programs: Vec<DelayedProgram> = delayed_programs.to_vec();
    if programs.is_empty() {
        return;
    }
    thread::spawn(move || {
        for program in programs {
            let delay = program.delay_seconds;
            let path = program.path.trim().to_owned();
            if path.is_empty() {
                continue;
            }
            thread::spawn(move || {
                if delay > 0 {
                    thread::sleep(Duration::from_secs(delay as u64));
                }
                if Path::new(&path).is_file() {
                    let _ = shell_open(&path, "", "");
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn reads_config_and_version() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("citlali-game-{nanos}"));
        let exe = root.join("YuanShen.exe");
        let script_dir = root.join("YuanShen_Data").join("Persistent");
        std::fs::create_dir_all(&script_dir).unwrap();
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(
            root.join("config.ini"),
            "[general]\nchannel=1\nsub_channel=1\ngame_version=7.3.0\n",
        )
        .unwrap();
        std::fs::write(script_dir.join("ScriptVersion"), "7.3.0").unwrap();

        let info = GameInfo::read(&exe).unwrap();
        assert!(!info.is_oversea);
        assert_eq!(info.channel, 1);
        assert_eq!(info.sub_channel, 1);
        assert_eq!(info.installed_version.as_deref(), Some("7.3.0"));
        assert_eq!(info.scheme_label(), "国服 | channel 1 | sub_channel 1");

        let args = build_command_line(&LaunchSettings::default(), None);
        assert_eq!(
            args,
            "-screen-fullscreen 1 -screen-width 1920 -screen-height 1080 -monitor 1"
        );

        let mut custom = LaunchSettings::default();
        custom.borderless = true;
        custom.exclusive = true;
        custom.platform_enabled = true;
        custom.platform_type = "ANDROID".to_owned();
        let args = build_command_line(&custom, Some("ticket123"));
        assert!(args.starts_with("-popupwindow -window-mode exclusive -screen-fullscreen 1"));
        assert!(args.ends_with("-platform_type ANDROID login_auth_ticket=ticket123"));

        // 切换区服会写入 config.ini 并保留其他内容
        let bilibili = scheme_by_id("cn-bilibili").unwrap();
        apply_scheme_config(&root, bilibili).unwrap();
        let ini = std::fs::read_to_string(root.join("config.ini")).unwrap();
        assert!(ini.contains("channel=14"));
        assert!(ini.contains("sub_channel=0"));
        assert!(ini.contains("game_version=7.3.0"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn writes_autopickup_plugin_config() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("citlali-autopickup-{nanos}"));
        std::fs::create_dir_all(&root).unwrap();
        let mut settings = LaunchSettings::default();
        settings.autopickup_enabled = true;
        settings.autopickup_star1 = false;
        settings.autopickup_preset = 2;
        settings.autopickup_blacklist2 = "异界生命核 混沌炉心".to_owned();
        write_autopickup_config(&root, &settings).unwrap();

        let text = std::fs::read_to_string(root.join("config.ini")).unwrap();
        assert!(text.contains("Value = 1\n\n[Option_2]"));
        assert!(text.contains("[Option_2]\nName = 1星掉落物\nType = Bool\nValue = 0"));
        assert!(text.contains("[Option_7]\nName = 黑名单预设(1/2/3)\nType = Int\nValue = 2"));
        assert!(text.contains("PresetNames2 = 异界生命核 混沌炉心"));
        assert!(root.join("Autopickup.ini").is_file());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn island_environment_layout_and_values() {
        assert_eq!(std::mem::size_of::<IslandEnvironment>(), 140);
        let mut settings = LaunchSettings::default();
        settings.island_enabled = true;
        settings.target_fov = 60.0;
        settings.target_fps = 120;
        settings.background_fps_enabled = true;
        settings.background_fps = 15;
        let env = IslandEnvironment::init(&settings, false);
        assert_eq!(env.is_oversea, 0);
        assert_eq!(env.enable_set_field_of_view, 1);
        assert_eq!(env.field_of_view, 60.0);
        assert_eq!(env.enable_set_target_frame_rate, 1);
        // game_process_id == 0 时不进入后台帧率判断
        assert_eq!(env.target_frame_rate, 120);
        assert_eq!(env.resin_000106_allowed, 1);
    }
}
