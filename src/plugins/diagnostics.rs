//! CitlaliIsland 启动诊断（island-diagnostics.json）与运行日志（island.log）的读取。
//!
//! 两个文件都由插件在启动时写入 `{数据目录}\Repository\Snap.ContentDelivery\`，
//! 与 `island-config.json` 位于同一目录。工具箱诊断页只读这些文件，不参与写入。

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const ISLAND_LOG_FILE: &str = "island.log";
pub const ISLAND_DIAGNOSTICS_FILE: &str = "island-diagnostics.json";
/// 诊断页最多读取的日志尾部字节数。
pub const LOG_TAIL_BYTES: u64 = 96 * 1024;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DiagnosticsGame {
    #[serde(default)]
    pub exe: String,
    #[serde(default)]
    pub global_build: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct OffsetSlot {
    #[serde(default)]
    pub slot: usize,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rva: String,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SignatureEntry {
    #[serde(default)]
    pub id: usize,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub used: bool,
    #[serde(default)]
    pub matched: bool,
    #[serde(default)]
    pub rva: String,
}

/// 与 CitlaliIsland `app/Diagnostics.cpp` 写入的 JSON 对应。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IslandDiagnostics {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub plugin_version: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub state: u32,
    #[serde(default)]
    pub game: DiagnosticsGame,
    #[serde(default)]
    pub enhancements_enabled: bool,
    #[serde(default)]
    pub autopickup_enabled: bool,
    #[serde(default)]
    pub host_supplies_offsets: bool,
    #[serde(default)]
    pub debug_mode: bool,
    #[serde(default)]
    pub hooks_enabled: bool,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub offset_slots: Vec<OffsetSlot>,
    #[serde(default)]
    pub signatures: Vec<SignatureEntry>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl IslandDiagnostics {
    pub fn resolved_slots(&self) -> usize {
        self.offset_slots.iter().filter(|slot| slot.resolved).count()
    }

    pub fn total_slots(&self) -> usize {
        self.offset_slots.len()
    }

    pub fn used_signatures(&self) -> usize {
        self.signatures.iter().filter(|entry| entry.used).count()
    }

    pub fn unused_signatures(&self) -> usize {
        self.signatures.iter().filter(|entry| !entry.used).count()
    }

    /// 被实际搜索但未匹配到的特征码（即失效特征码）。
    pub fn failed_signatures(&self) -> Vec<&SignatureEntry> {
        self.signatures
            .iter()
            .filter(|entry| entry.used && !entry.matched)
            .collect()
    }

    pub fn matched_signatures(&self) -> usize {
        self.signatures
            .iter()
            .filter(|entry| entry.used && entry.matched)
            .count()
    }
}

/// 插件投递目录：`{数据目录}\Repository\Snap.ContentDelivery`。
pub fn delivery_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("Repository").join("Snap.ContentDelivery")
}

/// 插件启动时写入的偏移/特征码诊断文件。
pub fn diagnostics_path(data_dir: &Path) -> PathBuf {
    delivery_dir(data_dir).join(ISLAND_DIAGNOSTICS_FILE)
}

/// 插件运行日志文件。
pub fn log_path(data_dir: &Path) -> PathBuf {
    delivery_dir(data_dir).join(ISLAND_LOG_FILE)
}

/// 读取诊断文件；文件尚未生成时返回 `Ok(None)`。
pub fn load(data_dir: &Path) -> Result<Option<IslandDiagnostics>, String> {
    let path = diagnostics_path(data_dir);
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("读取诊断文件失败: {error}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str::<IslandDiagnostics>(text)
        .map(Some)
        .map_err(|error| format!("解析诊断文件失败: {error}"))
}

/// 读取日志末尾最多 `max_bytes` 字节；丢弃开头被截断的半行，保证 UTF-8 可读。
pub fn read_log_tail(path: &Path, max_bytes: u64) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| format!("打开日志文件失败: {error}"))?;
    let length = file
        .metadata()
        .map_err(|error| format!("读取日志文件信息失败: {error}"))?
        .len();
    let start = length.saturating_sub(max_bytes.max(1));
    file.seek(SeekFrom::Start(start))
        .map_err(|error| format!("定位日志文件失败: {error}"))?;
    let mut bytes = Vec::with_capacity((length - start) as usize);
    file.read_to_end(&mut bytes)
        .map_err(|error| format!("读取日志文件失败: {error}"))?;
    if start > 0 {
        // 从字节中间开始时，第一行可能不完整，直接丢掉到第一个换行符为止。
        match bytes.iter().position(|byte| *byte == b'\n') {
            Some(position) => {
                bytes.drain(..=position);
            }
            None => bytes.clear(),
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diagnostics_sample() {
        let sample = r#"{
            "schema": 1,
            "plugin_version": "0.1.2",
            "timestamp": "2026-12-29 21:30:00",
            "state": 2,
            "game": { "exe": "YuanShen.exe", "global_build": false },
            "enhancements_enabled": true,
            "autopickup_enabled": false,
            "host_supplies_offsets": false,
            "debug_mode": true,
            "hooks_enabled": true,
            "error": "",
            "offset_slots": [
                { "slot": 0, "name": "SetUid", "rva": "0x00001000", "resolved": true },
                { "slot": 1, "name": "SetFov", "rva": "0x00000000", "resolved": false }
            ],
            "signatures": [
                { "id": 0, "name": "Fov", "used": true, "matched": true, "rva": "0x00002000" },
                { "id": 1, "name": "Fog", "used": true, "matched": false, "rva": "0x00000000" },
                { "id": 2, "name": "InputTouchOversea", "used": false, "matched": false, "rva": "0x00000000" }
            ],
            "warnings": ["FastSkipTalk: cooldown jump not found"]
        }"#;
        let parsed: IslandDiagnostics = serde_json::from_str(sample).unwrap();
        assert_eq!(parsed.plugin_version, "0.1.2");
        assert_eq!(parsed.game.exe, "YuanShen.exe");
        assert!(parsed.enhancements_enabled);
        assert!(parsed.debug_mode);
        assert_eq!(parsed.resolved_slots(), 1);
        assert_eq!(parsed.total_slots(), 2);
        assert_eq!(parsed.used_signatures(), 2);
        assert_eq!(parsed.matched_signatures(), 1);
        assert_eq!(parsed.unused_signatures(), 1);
        let failed = parsed.failed_signatures();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].name, "Fog");
        assert_eq!(parsed.warnings.len(), 1);
    }

    #[test]
    fn missing_diagnostics_returns_none() {
        let root = std::env::temp_dir().join(format!(
            "citlali-diag-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or_default()
        ));
        assert!(load(&root).unwrap().is_none());
        let dir = delivery_dir(&root);
        fs::create_dir_all(&dir).unwrap();
        let path = diagnostics_path(&root);
        fs::write(
            &path,
            r#"{"schema":1,"plugin_version":"0.1.2","offset_slots":[],"signatures":[],"warnings":[]}"#,
        )
        .unwrap();
        let loaded = load(&root).unwrap().unwrap();
        assert_eq!(loaded.plugin_version, "0.1.2");
        fs::write(&path, "not json").unwrap();
        assert!(load(&root).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_log_tail_without_broken_first_line() {
        let root = std::env::temp_dir().join(format!(
            "citlali-log-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("island.log");
        let mut content = String::new();
        for index in 0..50 {
            content.push_str(&format!("[00:00:{index:02}.000] line {index}\r\n"));
        }
        fs::write(&path, &content).unwrap();
        let tail = read_log_tail(&path, 120).unwrap();
        assert!(!tail.contains("line 0\r\n"));
        assert!(tail.contains("line 49"));
        assert!(tail.starts_with("[00:00:"));
        // 读取完整小文件时保留第一行
        let whole = read_log_tail(&path, 10_000).unwrap();
        assert!(whole.starts_with("[00:00:00.000] line 0"));
        let empty = read_log_tail(&root.join("missing.log"), 100);
        assert!(empty.is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
