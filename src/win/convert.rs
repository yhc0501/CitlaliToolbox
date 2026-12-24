//! 国服 / 国际服游戏资源转换。
//!
//! 思路与原版 `PackageConverter` 一致：分别获取当前区服与目标区服的官方资源清单，
//! 对比文件差异后只下载有变化的区块，在本地缓存中拼装出目标区服的文件，
//! 最后备份旧文件、切换数据目录并写入新文件。

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use md5::{Digest, Md5};
use prost::Message;
use xxhash_rust::xxh64::xxh64;

use super::game::{GameInfo, Scheme};

const USER_AGENT: &str = "CitlaliToolbox/0.2";
const YUANSHEN_DATA: &str = "YuanShen_Data";
const GENSHIN_IMPACT_DATA: &str = "GenshinImpact_Data";
const YUANSHEN_EXE: &str = "YuanShen.exe";
const GENSHIN_IMPACT_EXE: &str = "GenshinImpact.exe";
const CONCURRENT_DOWNLOADS: usize = 8;
const HTTP_TIMEOUT: Duration = Duration::from_secs(180);
const ERROR_NOT_SAME_DEVICE: i32 = 17;

#[derive(Clone, PartialEq, Message)]
struct SophonManifestProto {
    #[prost(message, repeated, tag = "1")]
    assets: Vec<AssetProperty>,
}

#[derive(Clone, PartialEq, Message)]
struct AssetProperty {
    #[prost(string, tag = "1")]
    asset_name: String,
    #[prost(message, repeated, tag = "2")]
    asset_chunks: Vec<AssetChunk>,
    #[prost(int32, tag = "3")]
    asset_type: i32,
    #[prost(int64, tag = "4")]
    asset_size: i64,
    #[prost(string, tag = "5")]
    asset_hash_md5: String,
}

#[derive(Clone, PartialEq, Message)]
struct AssetChunk {
    #[prost(string, tag = "1")]
    chunk_name: String,
    #[prost(string, tag = "2")]
    chunk_decompressed_hash_md5: String,
    #[prost(int64, tag = "3")]
    chunk_on_file_offset: i64,
    #[prost(int64, tag = "4")]
    chunk_size: i64,
    #[prost(int64, tag = "5")]
    chunk_size_decompressed: i64,
}

struct BranchInfo {
    package_id: String,
    branch: String,
    password: String,
    tag: String,
}

struct BuildManifest {
    field: String,
    manifest_id: String,
    checksum: String,
    compressed_size: u64,
    manifest_url_prefix: String,
    manifest_url_suffix: String,
    chunk_url_prefix: String,
    chunk_url_suffix: String,
}

struct BuildInfo {
    manifests: Vec<BuildManifest>,
}

struct LoadedManifest {
    entry: BuildManifest,
    proto: SophonManifestProto,
}

#[derive(Clone)]
struct ChunkRef {
    name: String,
    md5: String,
    offset: i64,
    compressed_size: i64,
    decompressed_size: i64,
}

#[derive(Clone)]
struct AssetRef {
    name: String,
    size: i64,
    md5: String,
    chunks: Vec<ChunkRef>,
}

struct ReplaceOp {
    old_name: String,
    old_chunks: HashMap<String, ChunkRef>,
    new: AssetRef,
    url_prefix: String,
    url_suffix: String,
}

struct AddOp {
    new: AssetRef,
    url_prefix: String,
    url_suffix: String,
}

#[derive(Default)]
struct Plan {
    backups: Vec<String>,
    replaces: Vec<ReplaceOp>,
    adds: Vec<AddOp>,
}

struct DownloadChunk {
    name: String,
    url: String,
    size: u64,
}

enum BuildJob {
    Add(usize),
    Replace(usize),
}

/// 确保 `scheme` 对应的游戏可执行文件存在；跨国服/国际服时自动转换游戏资源。
pub fn ensure_target_executable<F>(
    data_dir: &Path,
    info: &GameInfo,
    scheme: &Scheme,
    progress: &F,
) -> Result<PathBuf>
where
    F: Fn(String) + Sync,
{
    let wanted_exe = if scheme.is_oversea {
        GENSHIN_IMPACT_EXE
    } else {
        YUANSHEN_EXE
    };
    let target_exe = info.game_dir.join(wanted_exe);

    if info.is_oversea == scheme.is_oversea {
        if target_exe.is_file() {
            return Ok(target_exe);
        }
        bail!(
            "当前游戏目录缺少 {wanted_exe}，无法切换到「{}」（需要对应区服的游戏文件）",
            scheme.label
        );
    }

    convert_game_region(data_dir, info, scheme, progress)?;
    if !target_exe.is_file() {
        bail!("切换区服后未找到 {wanted_exe}，请检查游戏目录是否完整");
    }
    Ok(target_exe)
}

fn convert_game_region<F>(
    data_dir: &Path,
    info: &GameInfo,
    target: &Scheme,
    progress: &F,
) -> Result<()>
where
    F: Fn(String) + Sync,
{
    let game_dir = &info.game_dir;
    let from_folder = if info.is_oversea {
        GENSHIN_IMPACT_DATA
    } else {
        YUANSHEN_DATA
    };
    let to_folder = if target.is_oversea {
        GENSHIN_IMPACT_DATA
    } else {
        YUANSHEN_DATA
    };
    let from_data = game_dir.join(from_folder);
    let to_data = game_dir.join(to_folder);

    if !from_data.is_dir() {
        bail!("未找到游戏数据目录: {}", from_data.display());
    }
    if to_data.exists() {
        if !to_data.is_dir() || directory_has_files(&to_data)? {
            bail!(
                "游戏目录中同时存在 {from_folder} 与 {to_folder}，请先检查游戏安装状态"
            );
        }
        let _ = fs::remove_dir_all(&to_data);
    }

    // 当前区服对应的官方启动器 / 游戏 ID。
    let (cur_launcher_id, cur_game_id, cur_oversea) = if info.is_oversea {
        ("VYTpXlbWo8", "gopR6Cufr3", true)
    } else if info.channel == 14 {
        ("umfgRO5gh5", "T2S0Gz4Dr2", false)
    } else {
        ("jGHBHlcOq1", "1Z8W5NHUQb", false)
    };

    progress("正在切换区服：获取区服信息…".to_owned());
    let cur_branch = fetch_main_branch(cur_oversea, cur_launcher_id, cur_game_id)
        .context("获取当前区服信息失败")?;
    let target_branch = fetch_main_branch(
        target.is_oversea,
        target.launcher_id,
        target.game_id,
    )
    .context("获取目标区服信息失败")?;

    if let Some(version) = &info.installed_version {
        if !version.trim().is_empty()
            && normalize_version(version) != normalize_version(&cur_branch.tag)
        {
            bail!(
                "当前游戏版本（{version}）与官方清单（{}）不一致，请先更新游戏后再切换区服",
                cur_branch.tag
            );
        }
    }

    progress("正在切换区服：下载资源清单…".to_owned());
    let cur_build = fetch_build(cur_oversea, &cur_branch).context("获取当前区服清单失败")?;
    let target_build =
        fetch_build(target.is_oversea, &target_branch).context("获取目标区服清单失败")?;

    let agent = new_agent(HTTP_TIMEOUT);
    let cur_manifests = fetch_manifests(&agent, &cur_build).context("下载当前区服清单失败")?;
    let target_manifests =
        fetch_manifests(&agent, &target_build).context("下载目标区服清单失败")?;

    let plan = build_plan(game_dir, &cur_manifests, &target_manifests)?;

    let cache_root = data_dir.join("ServerCache");
    let target_cache = cache_root.join(if target.is_oversea { "Oversea" } else { "Chinese" });
    let backup_cache = cache_root.join(if target.is_oversea { "Chinese" } else { "Oversea" });
    let chunk_dir = cache_root.join("Chunks");
    fs::create_dir_all(&target_cache).context("创建资源缓存目录失败")?;
    fs::create_dir_all(&backup_cache).context("创建备份目录失败")?;
    fs::create_dir_all(&chunk_dir).context("创建区块缓存目录失败")?;

    prepare_target_cache(
        &plan,
        game_dir,
        &target_cache,
        &chunk_dir,
        progress,
    )?;

    progress("正在切换区服：替换游戏资源…".to_owned());
    apply_plan(
        &plan,
        game_dir,
        &from_data,
        &to_data,
        &target_cache,
        &backup_cache,
    )?;

    let _ = fs::remove_dir_all(&chunk_dir);
    progress("区服切换完成".to_owned());
    Ok(())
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

fn directory_has_files(dir: &Path) -> Result<bool> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if directory_has_files(&entry.path())? {
                return Ok(true);
            }
        } else {
            return Ok(true);
        }
    }
    Ok(false)
}

fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn new_agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(timeout))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    config.new_agent()
}

fn http_get_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let mut response = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| anyhow!("网络请求失败: {error}"))?;
    let mut reader = response.body_mut().as_reader();
    let mut data = Vec::new();
    reader
        .read_to_end(&mut data)
        .map_err(|error| anyhow!("读取响应失败: {error}"))?;
    Ok(data)
}

fn http_get_bytes_retry(agent: &ureq::Agent, url: &str, attempts: usize) -> Result<Vec<u8>> {
    let mut last_error = String::new();
    for attempt in 0..attempts {
        match http_get_bytes(agent, url) {
            Ok(data) => return Ok(data),
            Err(error) => {
                last_error = error.to_string();
                if attempt + 1 < attempts {
                    thread::sleep(Duration::from_millis(600 * (attempt as u64 + 1)));
                }
            }
        }
    }
    bail!("{last_error}");
}

fn get_json(agent: &ureq::Agent, url: &str, context: &str) -> Result<serde_json::Value> {
    let data = http_get_bytes_retry(agent, url, 3).with_context(|| context.to_owned())?;
    serde_json::from_slice(&data).with_context(|| format!("{context}：解析响应失败"))
}

fn ensure_retcode_zero(value: &serde_json::Value, context: &str) -> Result<()> {
    let retcode = value
        .get("retcode")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(-1);
    if retcode != 0 {
        let message = value
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("未知错误");
        bail!("{context}：{message} (retcode={retcode})");
    }
    Ok(())
}

fn json_string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

fn json_u64(value: &serde_json::Value, key: &str) -> u64 {
    value
        .get(key)
        .and_then(|item| {
            item.as_u64()
                .or_else(|| item.as_str().and_then(|text| text.trim().parse::<u64>().ok()))
        })
        .unwrap_or(0)
}

fn fetch_main_branch(
    oversea: bool,
    launcher_id: &str,
    game_id: &str,
) -> Result<BranchInfo> {
    let base = if oversea {
        "https://sg-hyp-api.hoyoverse.com"
    } else {
        "https://hyp-api.mihoyo.com"
    };
    let url = format!(
        "{base}/hyp/hyp-connect/api/getGameBranches?game_ids%5B%5D={}&launcher_id={}",
        encode_query(game_id),
        encode_query(launcher_id)
    );
    let agent = new_agent(Duration::from_secs(45));
    let value = get_json(&agent, &url, "获取区服信息失败")?;
    ensure_retcode_zero(&value, "获取区服信息失败")?;
    let branches = value
        .get("data")
        .and_then(|data| data.get("game_branches"))
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| anyhow!("获取区服信息失败：响应中缺少 game_branches"))?;
    let branch = branches
        .iter()
        .find(|item| {
            item.get("game")
                .and_then(|game| game.get("id"))
                .and_then(serde_json::Value::as_str)
                == Some(game_id)
        })
        .or_else(|| branches.first())
        .and_then(|item| item.get("main"))
        .ok_or_else(|| anyhow!("获取区服信息失败：未找到可用分支"))?;

    let package_id = json_string(branch, "package_id")
        .ok_or_else(|| anyhow!("获取区服信息失败：缺少 package_id"))?;
    let branch_name =
        json_string(branch, "branch").ok_or_else(|| anyhow!("获取区服信息失败：缺少 branch"))?;
    let password = json_string(branch, "password")
        .ok_or_else(|| anyhow!("获取区服信息失败：缺少 password"))?;
    let tag = json_string(branch, "tag").unwrap_or_default();
    Ok(BranchInfo {
        package_id,
        branch: branch_name,
        password,
        tag,
    })
}

fn fetch_build(oversea: bool, branch: &BranchInfo) -> Result<BuildInfo> {
    let base = if oversea {
        "https://sg-downloader-api.hoyoverse.com"
    } else {
        "https://downloader-api.mihoyo.com"
    };
    let mut url = format!(
        "{base}/downloader/sophon_chunk/api/getBuild?branch={}&package_id={}&password={}",
        encode_query(&branch.branch),
        encode_query(&branch.package_id),
        encode_query(&branch.password)
    );
    if !branch.tag.is_empty() {
        url.push_str(&format!("&tag={}", encode_query(&branch.tag)));
    }
    let agent = new_agent(Duration::from_secs(45));
    let value = get_json(&agent, &url, "获取资源清单失败")?;
    ensure_retcode_zero(&value, "获取资源清单失败")?;
    let data = value
        .get("data")
        .ok_or_else(|| anyhow!("获取资源清单失败：响应中缺少 data"))?;
    let list = data
        .get("manifests")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| anyhow!("获取资源清单失败：响应中缺少 manifests"))?;

    let mut manifests = Vec::with_capacity(list.len());
    for item in list {
        let field = json_string(item, "matching_field")
            .or_else(|| json_string(item, "category_id"))
            .unwrap_or_default();
        let manifest = item
            .get("manifest")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少 manifest"))?;
        let manifest_id = json_string(manifest, "id")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少 id"))?;
        let checksum = json_string(manifest, "checksum").unwrap_or_default();
        let compressed_size = json_u64(manifest, "compressed_size");
        let manifest_download = item
            .get("manifest_download")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少 manifest_download"))?;
        let manifest_url_prefix = json_string(manifest_download, "url_prefix")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少清单下载地址"))?;
        let manifest_url_suffix = json_string(manifest_download, "url_suffix").unwrap_or_default();
        let chunk_download = item
            .get("chunk_download")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少 chunk_download"))?;
        let chunk_url_prefix = json_string(chunk_download, "url_prefix")
            .ok_or_else(|| anyhow!("资源清单信息不完整：缺少区块下载地址"))?;
        let chunk_url_suffix = json_string(chunk_download, "url_suffix").unwrap_or_default();
        manifests.push(BuildManifest {
            field,
            manifest_id,
            checksum,
            compressed_size,
            manifest_url_prefix,
            manifest_url_suffix,
            chunk_url_prefix,
            chunk_url_suffix,
        });
    }
    if manifests.is_empty() {
        bail!("获取资源清单失败：未返回任何清单");
    }
    Ok(BuildInfo { manifests })
}

fn fetch_manifests(
    agent: &ureq::Agent,
    build: &BuildInfo,
) -> Result<HashMap<String, LoadedManifest>> {
    let mut result = HashMap::new();
    for entry in &build.manifests {
        let key = if entry.field.is_empty() {
            entry.manifest_id.clone()
        } else {
            entry.field.clone()
        };
        let url = format!(
            "{}/{}{}",
            entry.manifest_url_prefix.trim_end_matches('/'),
            entry.manifest_id,
            entry.manifest_url_suffix
        );
        let compressed = http_get_bytes_retry(agent, &url, 3)
            .with_context(|| format!("下载资源清单失败: {}", entry.manifest_id))?;
        if entry.compressed_size != 0 && compressed.len() as u64 != entry.compressed_size {
            bail!(
                "资源清单大小不正确: {}（期望 {}，实际 {}）",
                entry.manifest_id,
                entry.compressed_size,
                compressed.len()
            );
        }
        let decoded = zstd::stream::decode_all(compressed.as_slice())
            .with_context(|| format!("解压资源清单失败: {}", entry.manifest_id))?;
        if !entry.checksum.is_empty() {
            let actual = md5_hex_bytes(&decoded);
            if !actual.eq_ignore_ascii_case(&entry.checksum) {
                bail!("资源清单校验失败: {}", entry.manifest_id);
            }
        }
        let proto = SophonManifestProto::decode(decoded.as_slice())
            .with_context(|| format!("解析资源清单失败: {}", entry.manifest_id))?;
        result.insert(
            key,
            LoadedManifest {
                entry: BuildManifest {
                    field: entry.field.clone(),
                    manifest_id: entry.manifest_id.clone(),
                    checksum: entry.checksum.clone(),
                    compressed_size: entry.compressed_size,
                    manifest_url_prefix: entry.manifest_url_prefix.clone(),
                    manifest_url_suffix: entry.manifest_url_suffix.clone(),
                    chunk_url_prefix: entry.chunk_url_prefix.clone(),
                    chunk_url_suffix: entry.chunk_url_suffix.clone(),
                },
                proto,
            },
        );
    }
    Ok(result)
}

fn asset_key(name: &str) -> String {
    let relative = match name.find('/') {
        Some(index) => &name[index + 1..],
        None => name,
    };
    relative.to_ascii_lowercase()
}

fn asset_ref(asset: &AssetProperty) -> Result<AssetRef> {
    if asset.asset_size < 0 {
        bail!("资源信息不完整: {}", asset.asset_name);
    }
    let mut chunks = Vec::with_capacity(asset.asset_chunks.len());
    for chunk in &asset.asset_chunks {
        if chunk.chunk_name.is_empty()
            || chunk.chunk_name.contains('/')
            || chunk.chunk_name.contains('\\')
            || chunk.chunk_name.contains("..")
        {
            bail!("资源区块名称无效: {}", chunk.chunk_name);
        }
        if chunk.chunk_on_file_offset < 0
            || chunk.chunk_size < 0
            || chunk.chunk_size_decompressed < 0
        {
            bail!("资源区块信息无效: {}", chunk.chunk_name);
        }
        chunks.push(ChunkRef {
            name: chunk.chunk_name.clone(),
            md5: chunk.chunk_decompressed_hash_md5.to_ascii_lowercase(),
            offset: chunk.chunk_on_file_offset,
            compressed_size: chunk.chunk_size,
            decompressed_size: chunk.chunk_size_decompressed,
        });
    }
    Ok(AssetRef {
        name: asset.asset_name.clone(),
        size: asset.asset_size,
        md5: asset.asset_hash_md5.to_ascii_lowercase(),
        chunks,
    })
}

fn build_plan(
    game_dir: &Path,
    current: &HashMap<String, LoadedManifest>,
    target: &HashMap<String, LoadedManifest>,
) -> Result<Plan> {
    if target.is_empty() {
        bail!("目标区服资源清单为空");
    }
    let mut plan = Plan::default();
    for (field, target_loaded) in target {
        let current_loaded = current.get(field).ok_or_else(|| {
            anyhow!("当前区服缺少资源分类「{field}」，无法自动切换，请先更新游戏")
        })?;
        let mut old_map: HashMap<String, &AssetProperty> = HashMap::new();
        for asset in &current_loaded.proto.assets {
            old_map.insert(asset_key(&asset.asset_name), asset);
        }
        for target_asset in &target_loaded.proto.assets {
            let key = asset_key(&target_asset.asset_name);
            let Some(old_asset) = old_map.remove(&key) else {
                plan.adds.push(AddOp {
                    new: asset_ref(target_asset)?,
                    url_prefix: target_loaded.entry.chunk_url_prefix.clone(),
                    url_suffix: target_loaded.entry.chunk_url_suffix.clone(),
                });
                continue;
            };
            if old_asset
                .asset_hash_md5
                .eq_ignore_ascii_case(&target_asset.asset_hash_md5)
            {
                continue;
            }
            let old_path = join_asset_path(game_dir, &old_asset.asset_name)?;
            if !old_path.is_file() {
                // 未安装的语言包等旧文件不存在时跳过，与原版行为一致。
                continue;
            }
            let mut old_chunks = HashMap::with_capacity(old_asset.asset_chunks.len());
            for chunk in &old_asset.asset_chunks {
                if chunk.chunk_size_decompressed < 0 || chunk.chunk_on_file_offset < 0 {
                    bail!("旧资源区块信息无效: {}", chunk.chunk_name);
                }
                old_chunks.insert(
                    chunk.chunk_decompressed_hash_md5.to_ascii_lowercase(),
                    ChunkRef {
                        name: chunk.chunk_name.clone(),
                        md5: chunk.chunk_decompressed_hash_md5.to_ascii_lowercase(),
                        offset: chunk.chunk_on_file_offset,
                        compressed_size: chunk.chunk_size,
                        decompressed_size: chunk.chunk_size_decompressed,
                    },
                );
            }
            plan.replaces.push(ReplaceOp {
                old_name: old_asset.asset_name.clone(),
                old_chunks,
                new: asset_ref(target_asset)?,
                url_prefix: target_loaded.entry.chunk_url_prefix.clone(),
                url_suffix: target_loaded.entry.chunk_url_suffix.clone(),
            });
        }
        for old_asset in old_map.values() {
            let old_path = join_asset_path(game_dir, &old_asset.asset_name)?;
            if old_path.is_file() {
                plan.backups.push(old_asset.asset_name.clone());
            }
        }
    }
    Ok(plan)
}

fn safe_relative(asset_name: &str) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for component in Path::new(asset_name).components() {
        match component {
            Component::Normal(part) => out.push(part),
            _ => bail!("无效的游戏资源路径: {asset_name}"),
        }
    }
    if out.as_os_str().is_empty() {
        bail!("无效的游戏资源路径: {asset_name}");
    }
    Ok(out)
}

fn join_asset_path(root: &Path, asset_name: &str) -> Result<PathBuf> {
    Ok(root.join(safe_relative(asset_name)?))
}

fn md5_hex_bytes(data: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(data);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn md5_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("无法读取文件: {}", path.display()))?;
    let mut hasher = Md5::new();
    let mut buffer = [0u8; 256 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("读取文件失败: {}", path.display()))?;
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

fn file_xxh64_hex(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut buffer = [0u8; 256 * 1024];
    let mut hasher = xxhash_rust::xxh64::Xxh64::new(0);
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:016x}", hasher.digest()))
}

fn chunk_name_matches_hash(name: &str, bytes: &[u8]) -> bool {
    let expected = name.split('_').next().unwrap_or_default();
    let actual = format!("{:016x}", xxh64(bytes, 0));
    actual.eq_ignore_ascii_case(expected)
}

fn chunk_file_valid(path: &Path, chunk_name: &str) -> bool {
    if !path.is_file() {
        return false;
    }
    let Ok(actual) = file_xxh64_hex(path) else {
        return false;
    };
    let expected = chunk_name.split('_').next().unwrap_or_default();
    actual.eq_ignore_ascii_case(expected)
}

fn cache_valid(path: &Path, asset: &AssetRef) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != asset.size as u64 {
        return false;
    }
    md5_file(path)
        .map(|actual| actual.eq_ignore_ascii_case(&asset.md5))
        .unwrap_or(false)
}

fn ensure_chunk_spec(
    needed: &mut HashMap<String, DownloadChunk>,
    chunk: &ChunkRef,
    url_prefix: &str,
    url_suffix: &str,
) {
    needed.entry(chunk.name.clone()).or_insert_with(|| DownloadChunk {
        name: chunk.name.clone(),
        url: format!("{}/{}{}", url_prefix.trim_end_matches('/'), chunk.name, url_suffix),
        size: chunk.compressed_size.max(0) as u64,
    });
}

fn prepare_target_cache<F>(
    plan: &Plan,
    game_dir: &Path,
    target_cache: &Path,
    chunk_dir: &Path,
    progress: &F,
) -> Result<()>
where
    F: Fn(String) + Sync,
{
    let mut needed: HashMap<String, DownloadChunk> = HashMap::new();
    let mut jobs: Vec<BuildJob> = Vec::new();

    for (index, add) in plan.adds.iter().enumerate() {
        let cache_path = join_asset_path(target_cache, &add.new.name)?;
        if cache_valid(&cache_path, &add.new) {
            continue;
        }
        if cache_path.exists() {
            let _ = fs::remove_file(&cache_path);
        }
        jobs.push(BuildJob::Add(index));
        for chunk in &add.new.chunks {
            ensure_chunk_spec(&mut needed, chunk, &add.url_prefix, &add.url_suffix);
        }
    }

    for (index, replace) in plan.replaces.iter().enumerate() {
        let cache_path = join_asset_path(target_cache, &replace.new.name)?;
        if cache_valid(&cache_path, &replace.new) {
            continue;
        }
        if cache_path.exists() {
            let _ = fs::remove_file(&cache_path);
        }
        jobs.push(BuildJob::Replace(index));
        for chunk in &replace.new.chunks {
            if !replace.old_chunks.contains_key(&chunk.md5) {
                ensure_chunk_spec(&mut needed, chunk, &replace.url_prefix, &replace.url_suffix);
            }
        }
    }

    if jobs.is_empty() {
        return Ok(());
    }

    let mut missing: Vec<DownloadChunk> = Vec::new();
    for (name, chunk) in needed {
        let chunk_path = chunk_dir.join(&name);
        if chunk_file_valid(&chunk_path, &name) {
            continue;
        }
        if chunk_path.exists() {
            let _ = fs::remove_file(&chunk_path);
        }
        missing.push(chunk);
    }

    if !missing.is_empty() {
        let total_bytes: u64 = missing.iter().map(|chunk| chunk.size).sum();
        progress(format!(
            "正在切换区服：下载资源 {:.1} MB…",
            total_bytes as f64 / 1_048_576.0
        ));
        download_chunks(&missing, chunk_dir, total_bytes, progress)?;
    }

    let total_jobs = jobs.len();
    for (index, job) in jobs.iter().enumerate() {
        progress(format!(
            "正在切换区服：合并资源（{}/{}）…",
            index + 1,
            total_jobs
        ));
        match job {
            BuildJob::Add(plan_index) => {
                build_add_asset(&plan.adds[*plan_index], target_cache, chunk_dir)?
            }
            BuildJob::Replace(plan_index) => build_replace_asset(
                &plan.replaces[*plan_index],
                game_dir,
                target_cache,
                chunk_dir,
            )?,
        }
    }
    Ok(())
}

fn download_chunks<F>(
    chunks: &[DownloadChunk],
    chunk_dir: &Path,
    total_bytes: u64,
    progress: &F,
) -> Result<()>
where
    F: Fn(String) + Sync,
{
    let worker_count = CONCURRENT_DOWNLOADS.min(chunks.len()).max(1);
    let next_index = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let done_bytes = AtomicU64::new(0);
    let last_report_ms = AtomicU64::new(0);
    let first_error: Mutex<Option<anyhow::Error>> = Mutex::new(None);
    let total = total_bytes.max(1);

    thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| {
                let agent = new_agent(HTTP_TIMEOUT);
                loop {
                    if failed.load(Ordering::Relaxed) {
                        break;
                    }
                    let index = next_index.fetch_add(1, Ordering::Relaxed);
                    let Some(chunk) = chunks.get(index) else {
                        break;
                    };
                    let result = (|| -> Result<()> {
                        let bytes = http_get_bytes_retry(&agent, &chunk.url, 3)
                            .with_context(|| format!("下载资源区块失败: {}", chunk.name))?;
                        if chunk.size != 0 && bytes.len() as u64 != chunk.size {
                            bail!(
                                "资源区块大小不正确: {}（期望 {}，实际 {}）",
                                chunk.name,
                                chunk.size,
                                bytes.len()
                            );
                        }
                        if !chunk_name_matches_hash(&chunk.name, &bytes) {
                            bail!("资源区块校验失败: {}", chunk.name);
                        }
                        let target = chunk_dir.join(&chunk.name);
                        let tmp = chunk_dir.join(format!("{}.part", chunk.name));
                        let _ = fs::remove_file(&tmp);
                        fs::write(&tmp, &bytes)
                            .with_context(|| format!("写入区块缓存失败: {}", chunk.name))?;
                        if target.exists() {
                            let _ = fs::remove_file(&target);
                        }
                        fs::rename(&tmp, &target)
                            .with_context(|| format!("保存区块缓存失败: {}", chunk.name))?;
                        Ok(())
                    })();

                    match result {
                        Ok(()) => {
                            let done = done_bytes.fetch_add(chunk.size, Ordering::Relaxed)
                                + chunk.size;
                            let now = now_millis();
                            let previous = last_report_ms.load(Ordering::Relaxed);
                            if now.saturating_sub(previous) >= 300
                                && last_report_ms
                                    .compare_exchange(
                                        previous,
                                        now,
                                        Ordering::Relaxed,
                                        Ordering::Relaxed,
                                    )
                                    .is_ok()
                            {
                                progress(format!(
                                    "正在切换区服：下载资源 {:.1} / {:.1} MB（{}%）",
                                    done as f64 / 1_048_576.0,
                                    total_bytes as f64 / 1_048_576.0,
                                    (done.min(total) * 100 / total)
                                ));
                            }
                        }
                        Err(error) => {
                            failed.store(true, Ordering::Relaxed);
                            if let Ok(mut slot) = first_error.lock() {
                                if slot.is_none() {
                                    *slot = Some(error);
                                }
                            }
                            break;
                        }
                    }
                }
            });
        }
    });

    if let Some(error) = first_error.into_inner().unwrap_or(None) {
        return Err(error);
    }
    if failed.load(Ordering::Relaxed) {
        bail!("下载资源区块失败");
    }
    Ok(())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn part_path_for(path: &Path) -> Result<PathBuf> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| anyhow!("无效的文件路径: {}", path.display()))?;
    Ok(path.with_file_name(format!("{file_name}.part")))
}

fn read_chunk_decompressed(chunk_dir: &Path, chunk: &ChunkRef) -> Result<Vec<u8>> {
    let path = chunk_dir.join(&chunk.name);
    let compressed = fs::read(&path)
        .with_context(|| format!("缺少已下载的资源区块: {}", chunk.name))?;
    let data = match zstd::stream::decode_all(compressed.as_slice()) {
        Ok(data) => data,
        Err(error) => {
            let _ = fs::remove_file(&path);
            bail!("解压资源区块失败: {}: {error}", chunk.name);
        }
    };
    if data.len() as i64 != chunk.decompressed_size {
        let _ = fs::remove_file(&path);
        bail!("资源区块解压大小不正确: {}", chunk.name);
    }
    let actual = md5_hex_bytes(&data);
    if !actual.eq_ignore_ascii_case(&chunk.md5) {
        let _ = fs::remove_file(&path);
        bail!("资源区块内容校验失败: {}", chunk.name);
    }
    Ok(data)
}

fn write_at(file: &mut File, offset: i64, data: &[u8]) -> Result<()> {
    if offset < 0 {
        bail!("无效的资源写入偏移");
    }
    file.seek(SeekFrom::Start(offset as u64))?;
    file.write_all(data)?;
    Ok(())
}

fn copy_range(
    old: &mut File,
    old_offset: i64,
    new: &mut File,
    new_offset: i64,
    length: i64,
    old_path: &Path,
) -> Result<()> {
    if old_offset < 0 || new_offset < 0 || length < 0 {
        bail!("无效的资源区块范围");
    }
    old.seek(SeekFrom::Start(old_offset as u64))?;
    new.seek(SeekFrom::Start(new_offset as u64))?;
    let mut remaining = length as u64;
    let mut buffer = vec![0u8; 1024 * 1024];
    while remaining > 0 {
        let wanted = remaining.min(buffer.len() as u64) as usize;
        let read = old
            .read(&mut buffer[..wanted])
            .with_context(|| format!("读取旧资源失败: {}", old_path.display()))?;
        if read == 0 {
            bail!(
                "旧游戏资源文件不完整: {}（请先通过启动器修复或更新游戏）",
                old_path.display()
            );
        }
        new.write_all(&buffer[..read])?;
        remaining -= read as u64;
    }
    Ok(())
}

fn verify_asset_file(path: &Path, asset: &AssetRef) -> Result<()> {
    let size = fs::metadata(path)
        .with_context(|| format!("无法读取临时文件: {}", path.display()))?
        .len();
    if size != asset.size as u64 {
        bail!("资源文件大小不正确: {}", asset.name);
    }
    let actual = md5_file(path)?;
    if !actual.eq_ignore_ascii_case(&asset.md5) {
        bail!("资源文件校验失败: {}", asset.name);
    }
    Ok(())
}

fn build_add_asset(op: &AddOp, target_cache: &Path, chunk_dir: &Path) -> Result<()> {
    let cache_path = join_asset_path(target_cache, &op.new.name)?;
    if cache_valid(&cache_path, &op.new) {
        return Ok(());
    }
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建缓存目录失败: {}", parent.display()))?;
    }
    let part_path = part_path_for(&cache_path)?;
    let _ = fs::remove_file(&part_path);
    let result = (|| -> Result<()> {
        let mut output = File::create(&part_path)
            .with_context(|| format!("创建缓存文件失败: {}", part_path.display()))?;
        for chunk in &op.new.chunks {
            let data = read_chunk_decompressed(chunk_dir, chunk)?;
            write_at(&mut output, chunk.offset, &data)?;
        }
        output.set_len(op.new.size as u64)?;
        drop(output);
        verify_asset_file(&part_path, &op.new)?;
        if cache_path.exists() {
            let _ = fs::remove_file(&cache_path);
        }
        fs::rename(&part_path, &cache_path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part_path);
    }
    result
}

fn build_replace_asset(
    op: &ReplaceOp,
    game_dir: &Path,
    target_cache: &Path,
    chunk_dir: &Path,
) -> Result<()> {
    let cache_path = join_asset_path(target_cache, &op.new.name)?;
    if cache_valid(&cache_path, &op.new) {
        return Ok(());
    }
    let old_path = join_asset_path(game_dir, &op.old_name)?;
    if !old_path.is_file() {
        bail!("缺少旧资源文件: {}", old_path.display());
    }
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建缓存目录失败: {}", parent.display()))?;
    }
    let part_path = part_path_for(&cache_path)?;
    let _ = fs::remove_file(&part_path);
    let result = (|| -> Result<()> {
        let mut old_file = File::open(&old_path)
            .with_context(|| format!("打开旧资源文件失败: {}", old_path.display()))?;
        let mut output = File::create(&part_path)
            .with_context(|| format!("创建缓存文件失败: {}", part_path.display()))?;
        for chunk in &op.new.chunks {
            if let Some(old_chunk) = op.old_chunks.get(&chunk.md5) {
                copy_range(
                    &mut old_file,
                    old_chunk.offset,
                    &mut output,
                    chunk.offset,
                    old_chunk.decompressed_size,
                    &old_path,
                )?;
            } else {
                let data = read_chunk_decompressed(chunk_dir, chunk)?;
                write_at(&mut output, chunk.offset, &data)?;
            }
        }
        output.set_len(op.new.size as u64)?;
        drop(output);
        verify_asset_file(&part_path, &op.new)?;
        if cache_path.exists() {
            let _ = fs::remove_file(&cache_path);
        }
        fs::rename(&part_path, &cache_path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part_path);
    }
    result
}

fn move_file(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建目录失败: {}", parent.display()))?;
    }
    if dst.exists() {
        if dst.is_dir() {
            bail!("目标路径是目录，无法覆盖: {}", dst.display());
        }
        fs::remove_file(dst).with_context(|| format!("无法覆盖文件: {}", dst.display()))?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(error) if error.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE) => {
            let file_name = src
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| anyhow!("无效的文件名: {}", src.display()))?;
            let tmp = dst.with_file_name(format!(".{file_name}.citlali-part"));
            let _ = fs::remove_file(&tmp);
            fs::copy(src, &tmp).with_context(|| {
                format!("复制文件失败: {} -> {}", src.display(), dst.display())
            })?;
            let src_len = fs::metadata(src)
                .with_context(|| format!("读取源文件信息失败: {}", src.display()))?
                .len();
            let tmp_len = fs::metadata(&tmp)
                .with_context(|| format!("读取临时文件信息失败: {}", tmp.display()))?
                .len();
            if src_len != tmp_len {
                let _ = fs::remove_file(&tmp);
                bail!("复制文件不完整: {}", src.display());
            }
            if let Err(error) = fs::rename(&tmp, dst) {
                let _ = fs::remove_file(&tmp);
                return Err(error)
                    .with_context(|| format!("重命名文件失败: {}", dst.display()));
            }
            fs::remove_file(src).with_context(|| format!("删除源文件失败: {}", src.display()))?;
            Ok(())
        }
        Err(error) => Err(error)
            .with_context(|| format!("移动文件失败: {} -> {}", src.display(), dst.display())),
    }
}

fn apply_plan(
    plan: &Plan,
    game_dir: &Path,
    from_data: &Path,
    to_data: &Path,
    target_cache: &Path,
    backup_cache: &Path,
) -> Result<()> {
    let mut backups: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut placements: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut renamed = false;

    let result = (|| -> Result<()> {
        // 1. 备份旧区服中需要移除或替换的文件。
        for old_name in plan
            .backups
            .iter()
            .chain(plan.replaces.iter().map(|replace| &replace.old_name))
        {
            let old_path = join_asset_path(game_dir, old_name)?;
            if !old_path.is_file() {
                continue;
            }
            let backup_path = join_asset_path(backup_cache, old_name)?;
            move_file(&old_path, &backup_path)?;
            backups.push((old_path, backup_path));
        }

        // 2. 直接重命名数据目录，未变化的文件无需搬动。
        fs::rename(from_data, to_data).with_context(|| {
            format!(
                "无法切换游戏数据目录（请确认游戏已关闭）: {} -> {}",
                from_data.display(),
                to_data.display()
            )
        })?;
        renamed = true;

        // 3. 写入目标区服的新文件。
        for new_asset in plan
            .replaces
            .iter()
            .map(|replace| &replace.new)
            .chain(plan.adds.iter().map(|add| &add.new))
        {
            let cache_path = join_asset_path(target_cache, &new_asset.name)?;
            if !cache_path.is_file() {
                bail!("缺少已准备好的资源文件: {}", cache_path.display());
            }
            let dest_path = join_asset_path(game_dir, &new_asset.name)?;
            move_file(&cache_path, &dest_path)?;
            placements.push((cache_path, dest_path));
        }
        Ok(())
    })();

    if let Err(error) = result {
        for (cache_path, dest_path) in placements.iter().rev() {
            if dest_path.is_file() {
                let _ = move_file(dest_path, cache_path);
            }
        }
        if renamed {
            let _ = fs::rename(to_data, from_data);
        }
        for (old_path, backup_path) in backups.iter().rev() {
            if backup_path.is_file() && !old_path.exists() {
                let _ = move_file(backup_path, old_path);
            }
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_asset_keys_and_paths() {
        assert_eq!(
            asset_key("YuanShen_Data/Plugins/PCGameSDK.dll"),
            "plugins/pcgamesdk.dll"
        );
        assert_eq!(
            asset_key("GenshinImpact_Data/Managed\\x.dll"),
            "managed\\x.dll"
        );
        assert_eq!(asset_key("Audio_Chinese_pkg_version"), "audio_chinese_pkg_version");
        assert!(safe_relative("YuanShen_Data/Plugins/PCGameSDK.dll").is_ok());
        assert!(safe_relative("../escape.dll").is_err());
        assert!(safe_relative("C:/absolute.dll").is_err());
    }

    #[test]
    fn builds_diff_plan_without_missing_old_assets() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("citlali-convert-{nanos}"));
        let data_dir = root.join("YuanShen_Data");
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(root.join("YuanShen.exe"), b"old-exe").unwrap();
        fs::write(data_dir.join("same.bin"), b"same").unwrap();
        fs::write(data_dir.join("changed.bin"), b"old").unwrap();

        let chunk = |name: &str, md5: &str, offset: i64, size: i64| AssetChunk {
            chunk_name: name.to_owned(),
            chunk_decompressed_hash_md5: md5.to_owned(),
            chunk_on_file_offset: offset,
            chunk_size: size,
            chunk_size_decompressed: size,
        };
        let current_manifest = SophonManifestProto {
            assets: vec![
                AssetProperty {
                    asset_name: "YuanShen.exe".to_owned(),
                    asset_chunks: vec![chunk("a_1", "hash-a", 0, 1)],
                    asset_type: 0,
                    asset_size: 7,
                    asset_hash_md5: "md5-old-exe".to_owned(),
                },
                AssetProperty {
                    asset_name: "YuanShen_Data/same.bin".to_owned(),
                    asset_chunks: vec![chunk("s_1", "hash-same", 0, 4)],
                    asset_type: 0,
                    asset_size: 4,
                    asset_hash_md5: "md5-same".to_owned(),
                },
                AssetProperty {
                    asset_name: "YuanShen_Data/changed.bin".to_owned(),
                    asset_chunks: vec![chunk("c_1", "hash-old", 0, 3)],
                    asset_type: 0,
                    asset_size: 3,
                    asset_hash_md5: "md5-old".to_owned(),
                },
                AssetProperty {
                    asset_name: "YuanShen_Data/missing-lang.bin".to_owned(),
                    asset_chunks: vec![chunk("m_1", "hash-missing-old", 0, 1)],
                    asset_type: 0,
                    asset_size: 1,
                    asset_hash_md5: "md5-missing-old".to_owned(),
                },
            ],
        };
        let target_manifest = SophonManifestProto {
            assets: vec![
                AssetProperty {
                    asset_name: "GenshinImpact.exe".to_owned(),
                    asset_chunks: vec![chunk("n_1", "hash-new-exe", 0, 2)],
                    asset_type: 0,
                    asset_size: 2,
                    asset_hash_md5: "md5-new-exe".to_owned(),
                },
                AssetProperty {
                    asset_name: "GenshinImpact_Data/same.bin".to_owned(),
                    asset_chunks: vec![chunk("s_1", "hash-same", 0, 4)],
                    asset_type: 0,
                    asset_size: 4,
                    asset_hash_md5: "md5-same".to_owned(),
                },
                AssetProperty {
                    asset_name: "GenshinImpact_Data/changed.bin".to_owned(),
                    asset_chunks: vec![
                        chunk("c_1", "hash-old", 0, 3),
                        chunk("c_2", "hash-new", 3, 2),
                    ],
                    asset_type: 0,
                    asset_size: 5,
                    asset_hash_md5: "md5-new".to_owned(),
                },
                AssetProperty {
                    asset_name: "GenshinImpact_Data/missing-lang.bin".to_owned(),
                    asset_chunks: vec![chunk("m_1", "hash-missing", 0, 1)],
                    asset_type: 0,
                    asset_size: 1,
                    asset_hash_md5: "md5-missing".to_owned(),
                },
            ],
        };
        let entry = BuildManifest {
            field: "game".to_owned(),
            manifest_id: "target".to_owned(),
            checksum: String::new(),
            compressed_size: 0,
            manifest_url_prefix: "https://example.invalid/manifests".to_owned(),
            manifest_url_suffix: String::new(),
            chunk_url_prefix: "https://example.invalid/chunks".to_owned(),
            chunk_url_suffix: String::new(),
        };
        let mut current = HashMap::new();
        current.insert(
            "game".to_owned(),
            LoadedManifest {
                entry: BuildManifest {
                    field: "game".to_owned(),
                    manifest_id: "current".to_owned(),
                    checksum: String::new(),
                    compressed_size: 0,
                    manifest_url_prefix: String::new(),
                    manifest_url_suffix: String::new(),
                    chunk_url_prefix: String::new(),
                    chunk_url_suffix: String::new(),
                },
                proto: current_manifest,
            },
        );
        let mut target = HashMap::new();
        target.insert(
            "game".to_owned(),
            LoadedManifest {
                entry,
                proto: target_manifest,
            },
        );

        let plan = build_plan(&root, &current, &target).unwrap();
        assert_eq!(plan.backups, vec!["YuanShen.exe".to_owned()]);
        assert_eq!(plan.adds.len(), 1);
        assert_eq!(plan.adds[0].new.name, "GenshinImpact.exe");
        assert_eq!(plan.replaces.len(), 1);
        assert_eq!(plan.replaces[0].old_name, "YuanShen_Data/changed.bin");
        assert_eq!(plan.replaces[0].new.name, "GenshinImpact_Data/changed.bin");

        let _ = fs::remove_dir_all(&root);
    }
}
