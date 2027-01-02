//! 米游社社区签到与米游币兑换中心接口。
//!
//! 请求头、Cookie 组合与设备指纹流程对齐 FufuLauncher 的
//! `MiyousheShopClient` / `CommunityCheckinService` / `DeviceFpService` 实现。

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{Local, Utc};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::config::HostedUser;

const SHOP_API_BASE: &str = "https://bbs-api.miyoushe.com/common/homushop/v1/web/goods/";
const TAKUMI_API_BASE: &str = "https://api-takumi.mihoyo.com";
const DEVICE_FP_URL: &str = "https://public-data-api.mihoyo.com/device-fp/api/getFp";
const BBS_STATUS_URL: &str = "https://bbs-api.miyoushe.com/apihub/api/querySignInStatus?gids=2";
const BBS_SIGN_URL: &str = "https://bbs-api.miyoushe.com/apihub/app/api/signIn";
const OFFICIAL_SHOP_PAGE: &str = "https://webstatic.mihoyo.com/app/community-shop/index.html#/myb";

const WEBSTATIC_ORIGIN: &str = "https://webstatic.mihoyo.com";
const USER_ORIGIN: &str = "https://user.mihoyo.com";
const BBS_WEB_ORIGIN: &str = "https://www.miyoushe.com";
const BBS_X6_SALT: &str = "t0qEgfub6cvueAPgR5m9aQWWVciEer7v";
const APP_ID: &str = "bll8iq97cem8";

const UA_OKHTTP: &str = "okhttp/4.9.3";
const UA_BBS_WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) miHoYoBBS/2.95.1";
const UA_MOBILE: &str = "Mozilla/5.0 (Linux; Android 16; 2605EPN8EC Build/V417IR; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/110.0.5481.154 Safari/537.36 miHoYoBBS/2.112.0";

const DEVICE_MODEL: &str = "2605EPN8EC";
const DEVICE_NAME: &str = "2605EPN8EC";
const DEVICE_OS_VERSION: &str = "16";

/// 持久化的米游社设备指纹信息，用于社区签到与兑换中心请求。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MiyousheDevice {
    pub device_id: String,
    pub device_fp: String,
    pub seed_id: String,
    pub seed_time: String,
    /// 指纹最近一次注册/更新的本地日期（YYYY-MM-DD）
    pub fp_date: String,
    /// 指纹注册时上报的 x-rpc-device_id；与当前派生值不一致时会重新注册
    pub bbs_device_id: String,
}

#[derive(Debug, Clone)]
pub struct ShopGame {
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct ShopGoods {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub price: i64,
    pub stock: i64,
    pub unlimited: bool,
    pub status: String,
    pub sale_start: Option<i64>,
    pub restock: Option<i64>,
    pub restock_quantity: i64,
    pub end: Option<i64>,
    pub description: String,
    pub details: String,
    pub goods_type: i64,
    pub game: String,
    pub game_biz: String,
    pub account_limit_reached: bool,
}

impl ShopGoods {
    pub fn requires_address(&self) -> bool {
        matches!(self.goods_type, 1 | 4)
    }

    pub fn requires_role(&self) -> bool {
        self.goods_type == 2 && self.game != "bbs"
    }

    pub fn supports_exchange(&self) -> bool {
        (1..=6).contains(&self.goods_type) && (!self.requires_role() || !self.game_biz.is_empty())
    }

    pub fn is_available(&self) -> bool {
        !self.account_limit_reached
            && self.status == "online"
            && (self.unlimited || self.stock > 0)
            && self
                .end
                .map(|end| end > Utc::now().timestamp())
                .unwrap_or(true)
    }

    /// 未开售或售罄时的下一次开售/补货时间戳。
    pub fn next_opening(&self) -> Option<i64> {
        if self.account_limit_reached {
            return None;
        }
        if self.status == "not_in_sell" {
            self.sale_start.or(self.restock)
        } else if self.status == "online" && !self.unlimited && self.stock == 0 {
            self.restock
        } else {
            None
        }
    }

    pub fn stock_text(&self) -> String {
        if self.account_limit_reached {
            "已达限兑次数".to_owned()
        } else {
            match self.status.as_str() {
                "not_in_sell" => "尚未开售".to_owned(),
                "online" if self.unlimited => "不限量".to_owned(),
                "online" if self.stock > 0 => format!("剩余 {} 件", self.stock),
                "online" => "已售罄".to_owned(),
                _ => "暂不可兑换".to_owned(),
            }
        }
    }

    pub fn type_label(&self) -> &'static str {
        match self.goods_type {
            1 | 4 => "实物周边",
            2 => "游戏道具",
            3 => "米游社权益",
            5 => "虚拟卡券",
            6 => "其他权益",
            _ => "商品",
        }
    }

    pub fn game_label(&self) -> String {
        match self.game.as_str() {
            "hk4e" => "原神".to_owned(),
            "hkrpg" => "崩坏：星穹铁道".to_owned(),
            "nap" => "绝区零".to_owned(),
            "bh3" => "崩坏3".to_owned(),
            "nxx" => "未定事件簿".to_owned(),
            "bh2" => "崩坏学园2".to_owned(),
            "bbs" => "米游社".to_owned(),
            "" => "综合".to_owned(),
            other => other.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ShopPage {
    pub goods: Vec<ShopGoods>,
    pub games: Vec<ShopGame>,
    pub total: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ShopTarget {
    pub label: String,
    pub uid: String,
    pub region: String,
    pub game_biz: String,
    pub address_id: i64,
}

impl ShopTarget {
    /// 判断两个兑换目标是否指向同一角色或收货地址。
    pub fn same_as(&self, other: &ShopTarget) -> bool {
        self.uid == other.uid
            && self.region == other.region
            && self.game_biz == other.game_biz
            && self.address_id == other.address_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopPlanStatus {
    #[default]
    Pending,
    Submitting,
    Succeeded,
    Failed,
    Verification,
    Unknown,
    Missed,
    Reviewed,
}

impl ShopPlanStatus {
    pub fn label(self) -> &'static str {
        match self {
            ShopPlanStatus::Pending => "待执行",
            ShopPlanStatus::Submitting => "正在提交",
            ShopPlanStatus::Succeeded => "兑换成功",
            ShopPlanStatus::Failed => "兑换失败",
            ShopPlanStatus::Verification => "需人工验证",
            ShopPlanStatus::Unknown => "结果待确认",
            ShopPlanStatus::Missed => "已错过",
            ShopPlanStatus::Reviewed => "已核对",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ShopPlan {
    pub id: String,
    pub goods_id: String,
    pub goods_name: String,
    /// 计划提交时间（Unix 秒），统一按北京时间展示
    pub opens_at: i64,
    pub account_mid: String,
    pub account_name: String,
    pub goods_type: i64,
    pub game: String,
    pub game_biz: String,
    pub target: Option<ShopTarget>,
    pub status: ShopPlanStatus,
    pub result: String,
}

/// 校验商品当前的开售/补货信息是否仍与计划时间匹配。
pub fn sale_matches_plan(goods: &ShopGoods, opens_at: i64) -> bool {
    if !matches!(goods.status.as_str(), "not_in_sell" | "online") {
        return false;
    }
    if goods.next_opening() == Some(opens_at) {
        return true;
    }
    goods.is_available() && (goods.restock == Some(opens_at) || goods.sale_start == Some(opens_at))
}

#[derive(Debug, Clone)]
pub enum ShopExchangeOutcome {
    Succeeded { order_sn: String },
    Verification { message: String },
    Failed { message: String },
    Unknown { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommunitySignOutcome {
    Signed,
    AlreadySigned,
}

struct HttpResponse {
    status: u16,
    headers: HashMap<String, String>,
    body: String,
}

impl MiyousheDevice {
    pub fn bbs_device_id(&self) -> String {
        bbs_device_id_from_hex(&self.device_id)
    }
}

/// 生成 `x-rpc-device_id`：与 FufuLauncher 的 `MiHoYoDeviceIdentity.BbsDeviceId` 一致，
/// 对设备 ID 字符串的 UTF-8 字节做 MD5，设置版本/变体位后按标准 UUID 格式输出。
fn bbs_device_id_from_hex(device_id: &str) -> String {
    if !is_valid_device_id(device_id) {
        return String::new();
    }
    let mut digest: [u8; 16] = Md5::digest(device_id.as_bytes()).into();
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
        digest[8], digest[9], digest[10], digest[11], digest[12], digest[13], digest[14],
        digest[15]
    )
}

fn is_valid_device_id(value: &str) -> bool {
    value.len() == 16 && value.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.chars().all(|ch| ch.is_ascii_digit())
}

fn md5_hex(text: &str) -> String {
    Md5::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn encode_component(value: &str) -> String {
    let mut result = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(*byte as char);
            }
            other => result.push_str(&format!("%{other:02X}")),
        }
    }
    result
}

fn pseudo_value(bytes: &[u8], lo: i64, hi: i64) -> i64 {
    if hi <= lo {
        return lo;
    }
    let value = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]);
    lo + (value % (hi - lo) as u64) as i64
}

fn pick_value(bytes: &[u8; 16], offset: usize, lo: i64, hi: i64) -> i64 {
    let mut buffer = [0u8; 8];
    for (index, slot) in buffer.iter_mut().enumerate() {
        *slot = bytes[(offset + index) % bytes.len()];
    }
    pseudo_value(&buffer, lo, hi)
}

fn format_inv(value: f64, digits: usize) -> String {
    format!("{value:.digits$}")
}

fn build_ext_fields() -> String {
    let bytes = Uuid::new_v4().into_bytes();
    let now_ms = Utc::now().timestamp_millis();
    let battery = pick_value(&bytes, 0, 40, 96);
    let heap_free = pick_value(&bytes, 2, 392, 492);
    let data_free = pick_value(&bytes, 4, 2164, 2589);
    let install_time = now_ms - 300_000;
    let accelerometer = format!(
        "{}x{}x{}",
        format_inv(f64::from(bytes[8]) / 255.0 * 0.8 - 0.4, 7),
        format_inv(9.8 + f64::from(bytes[9]) / 255.0 * 0.1 - 0.05, 7),
        format_inv(f64::from(bytes[10]) / 255.0 * 0.4, 7)
    );
    let gyroscope = format!(
        "{}x{}x{}",
        format_inv((pick_value(&bytes, 11, -6, 7) as f64) * 0.0000610, 7),
        format_inv((pick_value(&bytes, 3, -6, 7) as f64) * 0.0000610, 7),
        format_inv((pick_value(&bytes, 5, -6, 7) as f64) * 0.0000610, 7)
    );
    let magnetometer = format!(
        "{}x{}x{}",
        format_inv((pick_value(&bytes, 6, -600, 601) as f64) * 0.0625, 4),
        format_inv((pick_value(&bytes, 1, -600, 601) as f64) * 0.0625, 4),
        format_inv((pick_value(&bytes, 7, -600, 601) as f64) * 0.0625, 4)
    );
    let mut fields = serde_json::Map::new();
    let mut insert = |key: &str, value: Value| {
        fields.insert(key.to_owned(), value);
    };
    insert("proxyStatus", json!(1));
    insert("isRoot", json!(0));
    insert("romCapacity", json!("512"));
    insert("deviceName", json!(DEVICE_NAME));
    insert("productName", json!(DEVICE_MODEL));
    insert("romRemain", json!(heap_free.to_string()));
    insert("hostname", json!("6b29a8384f29"));
    insert("screenSize", json!("1080x1920"));
    insert("isTablet", json!(0));
    insert("aaid", json!("error_1008005"));
    insert("model", json!(DEVICE_MODEL));
    insert("brand", json!("Xiaomi"));
    insert("hardware", json!("Xiaomi"));
    insert("deviceType", json!(DEVICE_MODEL));
    insert("devId", json!("REL"));
    insert("sdCapacity", json!(2950));
    insert("buildTime", json!("1788507594000"));
    insert("buildUser", json!("abc"));
    insert("simState", json!(5));
    insert("ramRemain", json!(data_free.to_string()));
    insert("appUpdateTimeDiff", json!(install_time));
    insert(
        "deviceInfo",
        json!("Xiaomi/2605EPN8EC/2605EPN8EC:16/V417IR/1747:user/release-keys"),
    );
    insert("vaid", json!("error_1008005"));
    insert("buildType", json!("user"));
    insert("sdkVersion", json!("36"));
    insert("ui_mode", json!("UI_MODE_TYPE_NORMAL"));
    insert("isMockLocation", json!(0));
    insert("cpuType", json!("arm64-v8a"));
    insert("isAirMode", json!(0));
    insert("ringMode", json!(2));
    insert("chargeStatus", json!(1));
    insert("manufacturer", json!("Xiaomi"));
    insert("emulatorStatus", json!(0));
    insert("appMemory", json!("512"));
    insert("osVersion", json!(DEVICE_OS_VERSION));
    insert("vendor", json!("unknown"));
    insert("accelerometer", json!(accelerometer));
    insert("sdRemain", json!(data_free - 170));
    insert("buildTags", json!("release-keys"));
    insert("packageName", json!("com.mihoyo.hyperion"));
    insert("networkType", json!("WiFi"));
    insert("oaid", json!("error_1008005"));
    insert("debugStatus", json!(0));
    insert("ramCapacity", json!("2950"));
    insert("magnetometer", json!(magnetometer));
    insert("display", json!("V417IR release-keys"));
    insert("appInstallTimeDiff", json!(install_time));
    insert("packageVersion", json!("2.42.0"));
    insert("gyroscope", json!(gyroscope));
    insert("batteryStatus", json!(battery));
    insert("hasKeyboard", json!(1));
    insert("board", json!(DEVICE_MODEL));
    drop(insert);
    Value::Object(fields).to_string()
}

fn http_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
) -> Result<HttpResponse> {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .http_status_as_error(false)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let agent = config.new_agent();

    let response = if method == "POST" {
        let mut request = agent.post(url);
        for (key, value) in headers {
            request = request.header(key.as_str(), value.as_str());
        }
        match body {
            Some(text) => request
                .header("Content-Type", "application/json; charset=utf-8")
                .send(text.as_bytes()),
            None => request.send_empty(),
        }
    } else {
        let mut request = agent.get(url);
        for (key, value) in headers {
            request = request.header(key.as_str(), value.as_str());
        }
        request.call()
    };
    let mut response = response.map_err(|error| anyhow!("网络请求失败: {error}"))?;
    let status = response.status().as_u16();
    let mut response_headers = HashMap::new();
    for (name, value) in response.headers().iter() {
        if let Ok(text) = value.to_str() {
            response_headers.insert(name.as_str().to_ascii_lowercase(), text.to_owned());
        }
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| anyhow!("读取响应失败: {error}"))?;
    Ok(HttpResponse {
        status,
        headers: response_headers,
        body: text,
    })
}

fn header_pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// 确保设备已注册当日有效的 `device_fp`。返回是否更新了设备信息。
pub fn ensure_device_fingerprint(device: &mut MiyousheDevice) -> Result<bool> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    if is_valid_device_id(&device.device_id)
        && !device.device_fp.is_empty()
        && device.fp_date == today
        && device.bbs_device_id == device.bbs_device_id()
    {
        return Ok(false);
    }

    if !is_valid_device_id(&device.device_id) {
        let random = Uuid::new_v4().simple().to_string();
        device.device_id = random[..16].to_owned();
    }
    if Uuid::parse_str(&device.seed_id).is_err() {
        device.seed_id = Uuid::new_v4().to_string();
    }
    if device
        .seed_time
        .parse::<u64>()
        .map(|v| v == 0)
        .unwrap_or(true)
    {
        device.seed_time = Utc::now().timestamp_millis().to_string();
    }
    let bbs_device_id = device.bbs_device_id();
    let placeholder = if device.device_fp.is_empty() {
        let bytes = Uuid::new_v4().into_bytes();
        let mut fp = String::new();
        fp.push(char::from_digit((pick_value(&bytes, 0, 1, 10)) as u32, 10).unwrap_or('1'));
        for index in 0..9 {
            fp.push(
                char::from_digit((pick_value(&bytes, index % 16, 0, 10)) as u32, 10).unwrap_or('0'),
            );
        }
        fp
    } else {
        device.device_fp.clone()
    };

    let body = json!({
        "device_id": device.device_id,
        "seed_id": device.seed_id,
        "seed_time": device.seed_time,
        "platform": "2",
        "device_fp": placeholder,
        "app_name": "bbs_cn",
        "ext_fields": build_ext_fields(),
        "bbs_device_id": bbs_device_id.clone(),
    })
    .to_string();
    let headers = header_pairs(&[("User-Agent", UA_OKHTTP), ("Accept", "application/json")]);
    let response = http_request("POST", DEVICE_FP_URL, &headers, Some(&body))
        .context("注册米游社设备指纹失败")?;
    let value: Value = serde_json::from_str(&response.body)
        .with_context(|| format!("设备指纹接口返回异常（HTTP {}）", response.status))?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        let message = json_text(value.get("message"));
        bail!("注册米游社设备指纹失败: {message} (retcode={retcode})");
    }
    let fp = json_text(value.pointer("/data/device_fp"));
    if fp.is_empty() {
        bail!("注册米游社设备指纹失败：接口未返回 device_fp");
    }
    device.device_fp = fp;
    device.fp_date = today;
    device.bbs_device_id = bbs_device_id;
    Ok(true)
}

fn json_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    }
}

fn json_i64(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|v| v as i64))
            .unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn json_bool(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) != 0,
        Some(Value::String(text)) => text == "true" || text == "1",
        _ => false,
    }
}

fn read_time(item: &Value, key: &str) -> Option<i64> {
    let seconds = json_i64(item.get(key));
    if seconds > 0 && seconds <= 253_402_300_799 {
        Some(seconds)
    } else {
        None
    }
}

fn check_data<'a>(value: &'a Value, fallback: &str) -> Result<&'a Value> {
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        let message = json_text(value.get("message"));
        let text = match retcode {
            -100 | -2007 | 10001 => "米游社登录状态已失效，请重新扫码登录米游社账号".to_owned(),
            1028 | 1034 => "需要完成米游社安全验证，请稍后在米游社 App 中完成验证后重试".to_owned(),
            _ if message.is_empty() => format!("{fallback} (retcode={retcode})"),
            _ => format!("{message} (retcode={retcode})"),
        };
        bail!(text);
    }
    Ok(value.get("data").unwrap_or(&Value::Null))
}

fn bbs_login_cookie(user: &HostedUser) -> String {
    let mut parts = Vec::new();
    if !user.ltoken.is_empty() && !user.aid.is_empty() && !user.mid.is_empty() {
        parts.push(format!("ltoken_v2={}", user.ltoken));
        parts.push(format!("ltuid_v2={}", user.aid));
        parts.push(format!("ltmid_v2={}", user.mid));
    } else if !user.ltoken.is_empty() && !user.aid.is_empty() {
        parts.push(format!("ltoken={}", user.ltoken));
        parts.push(format!("ltuid={}", user.aid));
    }
    parts.join("; ")
}

fn build_shop_cookies(user: &HostedUser) -> String {
    let mut parts = Vec::new();
    if !user.cookie_token.is_empty() && !user.mid.is_empty() && !user.aid.is_empty() {
        parts.push(format!("cookie_token_v2={}", user.cookie_token));
        parts.push(format!("account_id_v2={}", user.aid));
        parts.push(format!("account_mid_v2={}", user.mid));
    } else if !user.cookie_token.is_empty() && !user.aid.is_empty() {
        parts.push(format!("cookie_token={}", user.cookie_token));
        parts.push(format!("account_id={}", user.aid));
    }
    if !user.ltoken.is_empty() && !user.mid.is_empty() && !user.aid.is_empty() {
        parts.push(format!("ltoken_v2={}", user.ltoken));
        parts.push(format!("ltuid_v2={}", user.aid));
        parts.push(format!("ltmid_v2={}", user.mid));
    } else if !user.ltoken.is_empty() && !user.aid.is_empty() {
        parts.push(format!("ltoken={}", user.ltoken));
        parts.push(format!("ltuid={}", user.aid));
    }
    parts.join("; ")
}

/// 查询米游社原神板块今日是否已社区签到。
pub fn community_sign_status(user: &HostedUser) -> Result<bool> {
    if user.is_oversea {
        bail!("暂不支持国际服社区签到");
    }
    let cookie = bbs_login_cookie(user);
    if cookie.is_empty() {
        bail!("当前账号缺少社区登录凭据，请重新扫码登录米游社账号");
    }
    let headers = header_pairs(&[
        ("Referer", "https://www.miyoushe.com/ys/home/26"),
        ("Origin", BBS_WEB_ORIGIN),
        ("User-Agent", UA_BBS_WINDOWS),
        ("x-rpc-client_type", "4"),
        ("Accept", "application/json"),
        ("Cookie", cookie.as_str()),
    ]);
    let response =
        http_request("GET", BBS_STATUS_URL, &headers, None).context("查询社区签到状态失败")?;
    let value: Value = serde_json::from_str(&response.body).with_context(|| {
        format!(
            "查询社区签到状态失败：响应格式异常（HTTP {}）",
            response.status
        )
    })?;
    let data = check_data(&value, "查询社区签到状态失败")?;
    Ok(data
        .get("is_signed")
        .map(|v| json_bool(Some(v)))
        .unwrap_or(false))
}

fn ds_x6(query: &str, body: &str) -> String {
    let t = Utc::now().timestamp().to_string();
    let bytes = Uuid::new_v4().into_bytes();
    let r = pick_value(&bytes, 0, 100_001, 200_000).to_string();
    let check = md5_hex(&format!(
        "salt={BBS_X6_SALT}&t={t}&r={r}&b={body}&q={query}"
    ));
    format!("{t},{r},{check}")
}

/// 米游社社区签到 Cookie：同时携带 stoken 与 ltoken/cookie_token，
/// 并把 v2 凭据镜像到旧版字段名（社区接口仍按旧字段名认证）。
fn community_sign_cookie(user: &HostedUser) -> String {
    let mut parts = Vec::new();
    if user.aid.is_empty() || user.stoken.is_empty() || user.mid.is_empty() {
        return String::new();
    }
    parts.push(format!("stuid={}", user.aid));
    parts.push(format!("stoken={}", user.stoken));
    parts.push(format!("mid={}", user.mid));
    if !user.ltoken.is_empty() {
        parts.push(format!("ltoken_v2={}", user.ltoken));
        parts.push(format!("ltuid_v2={}", user.aid));
        parts.push(format!("ltmid_v2={}", user.mid));
        parts.push(format!("ltoken={}", user.ltoken));
        parts.push(format!("ltuid={}", user.aid));
    }
    if !user.cookie_token.is_empty() {
        parts.push(format!("cookie_token_v2={}", user.cookie_token));
        parts.push(format!("account_id_v2={}", user.aid));
        parts.push(format!("account_mid_v2={}", user.mid));
        parts.push(format!("cookie_token={}", user.cookie_token));
        parts.push(format!("account_id={}", user.aid));
    }
    parts.join("; ")
}

/// 执行米游社原神板块社区签到。需要账号拥有 SToken。
pub fn community_sign_in(
    user: &HostedUser,
    device: &MiyousheDevice,
) -> Result<CommunitySignOutcome> {
    if user.is_oversea {
        bail!("暂不支持国际服社区签到");
    }
    let cookie = community_sign_cookie(user);
    if cookie.is_empty() {
        bail!("社区签到需要米游社扫码登录（账号需包含 SToken）");
    }
    if device.device_fp.is_empty() || device.bbs_device_id().is_empty() {
        bail!("米游社设备指纹尚未准备完成，请稍后重试");
    }
    let body = r#"{"gids":"2"}"#;
    let ds = ds_x6("", body);
    let bbs_device_id = device.bbs_device_id();
    let headers = header_pairs(&[
        ("Referer", "https://app.mihoyo.com/"),
        ("User-Agent", UA_OKHTTP),
        ("Accept", "application/json"),
        ("Cookie", cookie.as_str()),
        ("DS", ds.as_str()),
        ("x-rpc-client_type", "2"),
        ("x-rpc-app_version", "2.99.1"),
        ("x-rpc-channel", "miyousheluodi"),
        ("x-rpc-device_id", bbs_device_id.as_str()),
        ("x-rpc-device_fp", device.device_fp.as_str()),
        ("x-rpc-device_name", DEVICE_NAME),
        ("x-rpc-device_model", DEVICE_MODEL),
        ("x-rpc-sys_version", DEVICE_OS_VERSION),
        ("x-rpc-h265_supported", "1"),
        ("x-rpc-verify_key", APP_ID),
        ("x-rpc-csm_source", "discussion"),
    ]);
    let response =
        http_request("POST", BBS_SIGN_URL, &headers, Some(body)).context("社区签到请求失败")?;
    if response.headers.contains_key("x-rpc-aigis") {
        bail!("社区签到需要完成米游社安全验证，请打开米游社 App 完成验证后再试");
    }
    let value: Value = serde_json::from_str(&response.body)
        .with_context(|| format!("社区签到失败：响应格式异常（HTTP {}）", response.status))?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = json_text(value.get("message"));
    match retcode {
        0 => Ok(CommunitySignOutcome::Signed),
        1008 => Ok(CommunitySignOutcome::AlreadySigned),
        1028 | 1034 => {
            bail!("社区签到需要完成米游社安全验证，请打开米游社 App 完成验证后再试")
        }
        -100 | 10001 => bail!(
            "当前账号的米游社登录凭据无法用于社区签到（旧版扫码登录的账号需重新扫码），请在「米游社 → 账号管理」重新扫码登录"
        ),
        _ if message.is_empty() => bail!("社区签到失败 (retcode={retcode})"),
        _ => bail!("社区签到失败：{message} (retcode={retcode})"),
    }
}

fn public_shop_headers() -> Vec<(String, String)> {
    header_pairs(&[
        ("Referer", "https://webstatic.mihoyo.com/"),
        ("Origin", WEBSTATIC_ORIGIN),
        ("User-Agent", UA_OKHTTP),
        ("Accept", "application/json"),
    ])
}

fn account_headers(
    url: &str,
    user: &HostedUser,
    device: &MiyousheDevice,
) -> Result<Vec<(String, String)>> {
    if user.is_oversea {
        bail!("兑换中心仅支持国服米游社账号");
    }
    let cookie = build_shop_cookies(user);
    if cookie.is_empty() || user.aid.is_empty() {
        bail!("请先登录米游社账号，并重新扫码登录以获取完整凭据");
    }
    let bbs_device_id = device.bbs_device_id();
    if device.device_fp.is_empty() || bbs_device_id.is_empty() {
        bail!("米游社设备指纹尚未准备完成，请稍后重试");
    }
    let shop_host = url.contains("bbs-api.miyoushe.com");
    let (referer, origin, client_type) = if shop_host {
        ("https://webstatic.mihoyo.com/", WEBSTATIC_ORIGIN, "1")
    } else {
        ("https://user.mihoyo.com/", USER_ORIGIN, "5")
    };
    let encoded_fp = encode_component(&device.device_fp);
    let encoded_name = encode_component(DEVICE_NAME);
    Ok(header_pairs(&[
        ("Referer", referer),
        ("Origin", origin),
        ("Cookie", cookie.as_str()),
        ("User-Agent", UA_MOBILE),
        ("Accept", "application/json"),
        ("x-rpc-client_type", client_type),
        ("x-rpc-app_version", "2.112.0"),
        ("x-rpc-channel", "appstore"),
        ("x-rpc-verify_key", APP_ID),
        ("x-rpc-device_id", bbs_device_id.as_str()),
        ("x-rpc-device_fp", encoded_fp.as_str()),
        ("x-rpc-device_model", DEVICE_MODEL),
        ("x-rpc-device_name", encoded_name.as_str()),
        ("x-rpc-sys_version", DEVICE_OS_VERSION),
    ]))
}

fn shop_request(
    url: &str,
    user: Option<&HostedUser>,
    device: Option<&MiyousheDevice>,
) -> Result<Vec<(String, String)>> {
    match (user, device) {
        (Some(user), Some(device)) => account_headers(url, user, device),
        _ => Ok(public_shop_headers()),
    }
}

fn parse_goods(item: &Value, authenticated: bool) -> Option<ShopGoods> {
    let id = json_text(item.get("goods_id"));
    let name = json_text(item.get("goods_name"));
    if id.is_empty() || name.is_empty() {
        return None;
    }
    let icon = {
        let icon = json_text(item.get("icon"));
        if !icon.is_empty() {
            icon
        } else {
            item.get("cover")
                .and_then(Value::as_array)
                .and_then(|list| list.first())
                .map(|cover| json_text(cover.get("url")))
                .unwrap_or_default()
        }
    };
    let cycle_type = json_text(item.get("account_cycle_type"));
    let cycle_limit = json_i64(item.get("account_cycle_limit"));
    let exchange_num = json_i64(item.get("account_exchange_num"));
    Some(ShopGoods {
        id,
        name,
        icon,
        price: json_i64(item.get("price")),
        stock: json_i64(item.get("total")),
        unlimited: json_bool(item.get("unlimit")),
        status: json_text(item.get("status")),
        sale_start: read_time(item, "sale_start_time").or_else(|| read_time(item, "start")),
        restock: read_time(item, "next_time"),
        restock_quantity: json_i64(item.get("next_num")),
        end: read_time(item, "end"),
        description: json_text(item.get("goods_desc")),
        details: json_text(item.get("goods_detail")),
        goods_type: json_i64(item.get("type")),
        game: json_text(item.get("game")),
        game_biz: json_text(item.get("game_biz")),
        account_limit_reached: authenticated
            && cycle_type != "not_limit"
            && cycle_limit > 0
            && exchange_num >= cycle_limit,
    })
}

fn parse_games(data: &Value) -> Vec<ShopGame> {
    data.get("games")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|game| {
                    let key = json_text(game.get("key"));
                    let name = json_text(game.get("name"));
                    if key.is_empty() || name.is_empty() {
                        None
                    } else {
                        Some(ShopGame { key, name })
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_shop_page(text: &str, fallback: &str, authenticated: bool) -> Result<ShopPage> {
    let value: Value =
        serde_json::from_str(text).with_context(|| format!("{fallback}：响应格式异常"))?;
    let data = check_data(&value, fallback)?;
    let goods = data
        .get("list")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| parse_goods(item, authenticated))
                .collect()
        })
        .unwrap_or_default();
    Ok(ShopPage {
        goods,
        games: parse_games(data),
        total: json_i64(data.get("total")),
    })
}

/// 获取兑换中心商品列表。`game` 为 `None` 或 `"all"` 时查询全部商品。
pub fn shop_list(
    game: Option<&str>,
    page: usize,
    user: Option<&HostedUser>,
    device: Option<&MiyousheDevice>,
) -> Result<ShopPage> {
    let page = page.max(1);
    let mut url = format!("{SHOP_API_BASE}list?page={page}&page_size=20&app_id=1&point_sn=myb");
    if let Some(game) = game {
        let game = game.trim();
        if !game.is_empty() && game != "all" {
            url.push_str("&game=");
            url.push_str(&encode_component(game));
        }
    }
    let headers = shop_request(&url, user, device)?;
    let response = http_request("GET", &url, &headers, None).context("获取兑换中心商品失败")?;
    parse_shop_page(&response.body, "获取兑换中心商品失败", user.is_some())
}

/// 获取商品详情（包含 `game` / `game_biz` 等仅详情接口返回的字段）。
pub fn shop_detail(
    goods_id: &str,
    user: Option<&HostedUser>,
    device: Option<&MiyousheDevice>,
) -> Result<ShopGoods> {
    let url = format!(
        "{SHOP_API_BASE}detail?goods_id={}&app_id=1&point_sn=myb",
        encode_component(goods_id)
    );
    let headers = shop_request(&url, user, device)?;
    let response = http_request("GET", &url, &headers, None).context("获取商品详情失败")?;
    let value: Value = serde_json::from_str(&response.body)
        .with_context(|| format!("获取商品详情失败：响应格式异常（HTTP {}）", response.status))?;
    let data = check_data(&value, "获取商品详情失败")?;
    parse_goods(data, user.is_some()).ok_or_else(|| anyhow!("商品详情数据不完整"))
}

fn parse_address_targets(data: &Value, user: &HostedUser, game: &str) -> Vec<ShopTarget> {
    let community_uid = if game == "bbs" {
        user.aid.clone()
    } else {
        String::new()
    };
    let community_biz = if game == "bbs" { "bbs" } else { "" };
    data.get("list")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let id = json_i64(item.get("id"));
                    if id <= 0 {
                        return None;
                    }
                    let name = json_text(item.get("connect_name"));
                    let phone = json_text(item.get("connect_mobile"));
                    let city = json_text(item.get("city_name"));
                    let masked_name = name
                        .chars()
                        .next()
                        .map(|ch| format!("{ch}**"))
                        .unwrap_or_default();
                    let masked_phone = if phone.chars().count() >= 4 {
                        let tail: String = phone
                            .chars()
                            .rev()
                            .take(4)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        format!("****{tail}")
                    } else {
                        String::new()
                    };
                    let label = format!("{city} {masked_name} {masked_phone}")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    Some(ShopTarget {
                        label: if label.is_empty() {
                            format!("收货地址 #{id}")
                        } else {
                            label
                        },
                        uid: community_uid.clone(),
                        region: String::new(),
                        game_biz: community_biz.to_owned(),
                        address_id: id,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_role_targets(data: &Value, goods: &ShopGoods) -> Vec<ShopTarget> {
    data.get("list")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let biz = json_text(item.get("game_biz"));
                    let uid = json_text(item.get("game_uid"));
                    let region = json_text(item.get("region"));
                    if biz != goods.game_biz || !is_digits(&uid) || region.is_empty() {
                        return None;
                    }
                    let nickname = json_text(item.get("nickname"));
                    let region_name = json_text(item.get("region_name"));
                    let label = if region_name.is_empty() {
                        format!("{nickname} · UID {uid}")
                    } else {
                        format!("{nickname} · {region_name} · UID {uid}")
                    };
                    Some(ShopTarget {
                        label,
                        uid,
                        region,
                        game_biz: goods.game_biz.clone(),
                        address_id: 0,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 获取当前账号可用于兑换该商品的目标（绑定角色或收货地址）。
pub fn shop_targets(
    goods: &ShopGoods,
    user: &HostedUser,
    device: &MiyousheDevice,
) -> Result<Vec<ShopTarget>> {
    if !goods.supports_exchange() {
        bail!("此商品需在米游社官方商城兑换");
    }
    if goods.account_limit_reached {
        bail!("该账号已达到商品限兑次数");
    }
    self::account_headers(SHOP_API_BASE, user, device)?;
    if !goods.requires_address() && !goods.requires_role() {
        let community = goods.game == "bbs";
        return Ok(vec![ShopTarget {
            label: format!("UID {}", user.aid),
            uid: if community {
                user.aid.clone()
            } else {
                String::new()
            },
            region: String::new(),
            game_biz: if community {
                "bbs".to_owned()
            } else {
                String::new()
            },
            address_id: 0,
        }]);
    }

    let url = if goods.requires_address() {
        format!("{TAKUMI_API_BASE}/account/address/list?point_sn=myb")
    } else {
        format!(
            "{TAKUMI_API_BASE}/binding/api/getUserGameRolesByCookie?game_biz={}",
            encode_component(&goods.game_biz)
        )
    };
    let headers = account_headers(&url, user, device)?;
    let response = http_request("GET", &url, &headers, None).context("获取兑换目标失败")?;
    let value: Value = serde_json::from_str(&response.body)
        .with_context(|| format!("获取兑换目标失败：响应格式异常（HTTP {}）", response.status))?;
    let data = check_data(&value, "获取兑换目标失败")?;
    if goods.requires_address() {
        Ok(parse_address_targets(data, user, &goods.game))
    } else {
        Ok(parse_role_targets(data, goods))
    }
}

fn format_rejection(value: &Value) -> String {
    let retcode = json_i64(value.get("retcode"));
    let message = json_text(value.get("message"));
    match retcode {
        1028 | 1034 => {
            "需要人工安全验证，请前往米游社官方商城或 App 完成验证并核对兑换记录".to_owned()
        }
        -100 | -2007 | 10001 => "登录状态已失效，请重新扫码登录米游社账号".to_owned(),
        _ if message.is_empty() => format!("兑换失败 (retcode={retcode})"),
        _ => format!("{message} (retcode={retcode})"),
    }
}

/// 提交米游币商品兑换（每次 1 件）。
pub fn shop_exchange(
    goods: &ShopGoods,
    target: &ShopTarget,
    user: &HostedUser,
    device: &MiyousheDevice,
) -> Result<ShopExchangeOutcome> {
    if !goods.supports_exchange() {
        bail!("此商品需在米游社官方商城兑换");
    }
    if goods.account_limit_reached {
        bail!("该账号已达到商品限兑次数");
    }
    let url = format!("{SHOP_API_BASE}exchange");
    let headers = account_headers(&url, user, device)?;
    let mut body = serde_json::Map::new();
    body.insert("app_id".to_owned(), json!(1));
    body.insert("point_sn".to_owned(), json!("myb"));
    body.insert("goods_id".to_owned(), json!(goods.id));
    body.insert("exchange_num".to_owned(), json!(1));
    body.insert("address_id".to_owned(), json!(target.address_id));
    if !target.uid.is_empty() {
        body.insert("uid".to_owned(), json!(target.uid));
    }
    if !target.region.is_empty() {
        body.insert("region".to_owned(), json!(target.region));
    }
    if !target.game_biz.is_empty() {
        body.insert("game_biz".to_owned(), json!(target.game_biz));
    }
    let body_text = Value::Object(body).to_string();
    let response = http_request("POST", &url, &headers, Some(&body_text))
        .context("提交兑换请求失败，兑换结果可能未知，请先核对官方兑换记录")?;
    if response.status == 429 {
        return Ok(ShopExchangeOutcome::Failed {
            message: "商城请求过于频繁，请稍后再试".to_owned(),
        });
    }
    if response.headers.contains_key("x-rpc-aigis") {
        return Ok(ShopExchangeOutcome::Verification {
            message: "需要人工安全验证，请前往米游社官方商城或 App 完成验证并核对兑换记录"
                .to_owned(),
        });
    }
    if !(200..300).contains(&response.status) {
        return Ok(ShopExchangeOutcome::Unknown {
            message: format!(
                "兑换请求返回 HTTP {}，结果未知，请先到官方兑换记录中确认后再重试",
                response.status
            ),
        });
    }
    let Ok(value) = serde_json::from_str::<Value>(&response.body) else {
        return Ok(ShopExchangeOutcome::Unknown {
            message: "兑换返回内容无法解析，结果未知，请先到官方兑换记录中确认".to_owned(),
        });
    };
    let Some(retcode) = value.get("retcode").and_then(Value::as_i64) else {
        return Ok(ShopExchangeOutcome::Unknown {
            message: "兑换返回缺少状态码，结果未知，请先到官方兑换记录中确认".to_owned(),
        });
    };
    match retcode {
        0 => Ok(ShopExchangeOutcome::Succeeded {
            order_sn: json_text(value.pointer("/data/order_sn")),
        }),
        1028 | 1034 => Ok(ShopExchangeOutcome::Verification {
            message: format_rejection(&value),
        }),
        _ => Ok(ShopExchangeOutcome::Failed {
            message: format_rejection(&value),
        }),
    }
}

/// 兑换中心官方页面地址（商品详情或兑换记录）。
pub fn official_shop_url(goods_id: Option<&str>) -> String {
    match goods_id {
        Some(id) if !id.is_empty() => {
            format!("{OFFICIAL_SHOP_PAGE}/goodsDetail/{}", encode_component(id))
        }
        _ => format!("{OFFICIAL_SHOP_PAGE}/redeem"),
    }
}

/// 将商品详情里的简单 HTML 转成适合直接展示的纯文本。
pub fn strip_html(input: &str) -> String {
    let mut without_tags = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut tag = String::new();
    for ch in input.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let raw = tag.trim();
                let closing = raw.starts_with('/');
                let name = raw
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if name == "br" || (closing && matches!(name.as_str(), "p" | "div" | "li" | "tr")) {
                    without_tags.push('\n');
                }
                tag.clear();
            } else {
                tag.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag.clear();
        } else {
            without_tags.push(ch);
        }
    }
    let decoded = decode_html_entities(&without_tags);
    let mut lines = Vec::new();
    for line in decoded.lines() {
        let line = line.trim();
        if !line.is_empty() {
            lines.push(line.to_owned());
        }
    }
    lines.join("\n")
}

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        let mut entity = String::new();
        let mut closed = false;
        while let Some(next) = chars.peek().copied() {
            if next == ';' {
                chars.next();
                closed = true;
                break;
            }
            if next == '<' || next == '&' || next.is_whitespace() || entity.len() > 10 {
                break;
            }
            entity.push(next);
            chars.next();
        }
        if !closed {
            out.push('&');
            out.push_str(&entity);
            continue;
        }
        match entity.as_str() {
            "nbsp" => out.push(' '),
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" | "#39" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                if let Ok(code) = u32::from_str_radix(&entity[2..], 16) {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
            }
            _ if entity.starts_with('#') => {
                if let Ok(code) = entity[1..].parse::<u32>() {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
            }
            _ => {
                out.push('&');
                out.push_str(&entity);
                out.push(';');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbs_device_id_matches_dotnet_guid_format() {
        assert_eq!(
            bbs_device_id_from_hex("0011223344556677"),
            "1f0c1bf9-3ffd-3dbd-9fbc-35c3535b7f94"
        );
        assert_eq!(
            bbs_device_id_from_hex("debcde16283c4d7b"),
            "d04ebcf8-b1c1-3e37-b799-a59e7ba0dc9e"
        );
        assert_eq!(bbs_device_id_from_hex("bad"), "");
    }

    #[test]
    fn parses_public_shop_list() {
        let json = r#"{
            "retcode": 0,
            "message": "OK",
            "data": {
                "total": 2,
                "games": [{"name":"全部商品","key":"all"},{"name":"原神","key":"hk4e"}],
                "list": [
                    {"goods_id":"1","goods_name":"原石*60","type":2,"price":1800,"total":3,"unlimit":false,"status":"online","icon":"https://example/a.png","start":"100","end":"4102444800","next_time":"150","next_num":10},
                    {"goods_id":"2","goods_name":"徽章","type":1,"price":3500,"total":0,"unlimit":false,"status":"not_in_sell","sale_start_time":"300"}
                ]
            }
        }"#;
        let page = parse_shop_page(json, "测试失败", true).unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.games.len(), 2);
        assert_eq!(page.goods[0].name, "原石*60");
        assert!(page.goods[0].is_available());
        assert_eq!(page.goods[0].next_opening(), None);
        assert_eq!(page.goods[1].next_opening(), Some(300));
        assert!(!page.goods[1].account_limit_reached);
    }

    #[test]
    fn strips_shop_html_detail() {
        let text = strip_html(
            "<p><strong>兑换限制</strong>：冒险等阶达到20级</p><p>每位用户限兑一次&nbsp;哦</p>",
        );
        assert_eq!(text, "兑换限制：冒险等阶达到20级\n每位用户限兑一次 哦");
    }

    #[test]
    fn parses_role_and_address_targets() {
        let user = HostedUser {
            aid: "100".to_owned(),
            mid: "mid".to_owned(),
            ..Default::default()
        };
        let goods = ShopGoods {
            goods_type: 2,
            game: "hk4e".to_owned(),
            game_biz: "hk4e_cn".to_owned(),
            ..Default::default()
        };
        let roles = json!({"list":[
            {"game_biz":"hk4e_cn","game_uid":"101045226","region":"cn_gf01","region_name":"天空岛","nickname":"旅行者"},
            {"game_biz":"hk4e_cn","game_uid":"bad","region":"cn_gf01","region_name":"天空岛","nickname":"无效"}
        ]});
        let targets = parse_role_targets(&roles, &goods);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].uid, "101045226");
        assert_eq!(targets[0].label, "旅行者 · 天空岛 · UID 101045226");

        let addresses = json!({"list":[
            {"id":3,"city_name":"上海","connect_name":"张三","connect_mobile":"13800138000"}
        ]});
        let targets = parse_address_targets(&addresses, &user, "hk4e");
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].label, "上海 张** ****8000");
        assert_eq!(targets[0].address_id, 3);
    }

    #[test]
    fn sale_plan_matching_tracks_opening_time() {
        let mut goods = ShopGoods {
            status: "not_in_sell".to_owned(),
            sale_start: Some(1_800_000_000),
            ..Default::default()
        };
        assert!(sale_matches_plan(&goods, 1_800_000_000));
        assert!(!sale_matches_plan(&goods, 1_800_000_060));

        goods.status = "online".to_owned();
        goods.stock = 0;
        goods.restock = Some(1_800_000_300);
        assert_eq!(goods.next_opening(), Some(1_800_000_300));
        assert!(sale_matches_plan(&goods, 1_800_000_300));
        assert!(!sale_matches_plan(&goods, 1_800_000_301));

        goods.stock = 5;
        goods.restock = Some(1_800_000_300);
        assert!(goods.is_available());
        assert!(sale_matches_plan(&goods, 1_800_000_300));
        assert!(!sale_matches_plan(&goods, 1_800_000_301));
    }

    #[test]
    fn shop_plan_roundtrips_through_json() {
        let plan = ShopPlan {
            id: "plan-1".to_owned(),
            goods_id: "goods-1".to_owned(),
            goods_name: "原石*60".to_owned(),
            opens_at: 1_800_000_000,
            account_mid: "mid".to_owned(),
            account_name: "旅行者".to_owned(),
            goods_type: 2,
            game: "hk4e".to_owned(),
            game_biz: "hk4e_cn".to_owned(),
            target: Some(ShopTarget {
                label: "旅行者 · 天空岛 · UID 100000001".to_owned(),
                uid: "100000001".to_owned(),
                region: "cn_gf01".to_owned(),
                game_biz: "hk4e_cn".to_owned(),
                address_id: 0,
            }),
            status: ShopPlanStatus::Pending,
            result: String::new(),
        };
        let text = serde_json::to_string(&plan).unwrap();
        let restored: ShopPlan = serde_json::from_str(&text).unwrap();
        assert_eq!(restored.status, ShopPlanStatus::Pending);
        assert_eq!(restored.opens_at, 1_800_000_000);
        assert!(restored
            .target
            .as_ref()
            .map(|target| target.same_as(plan.target.as_ref().unwrap()))
            .unwrap_or(false));
        assert!(text.contains("\"status\":\"pending\""));
    }
}
