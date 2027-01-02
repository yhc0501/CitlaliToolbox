//! 米游社账号登录、角色获取、游戏登录凭据与祈愿查询链接生成。

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use chrono::Utc;
use md5::{Digest, Md5};
use serde_json::Value;
use uuid::Uuid;

use crate::config::{GameRole, HostedUser};
use crate::gacha::query::GachaQuery;

const APP_VERSION: &str = "2.119.0";
const UA_CN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) miHoYoBBS/2.119.0";
const UA_MOBILE: &str = "Mozilla/5.0 (Linux; Android 15) Mobile miHoYoBBS/2.119.0";
const UA_PASSPORT: &str = "Mozilla/5.0 (Linux; Android 12) Mobile miHoYoBBS/2.119.0";
const UA_HOYO: &str = "HYPContainer/1.1.4.133";

const SALT_K2: &str = "24cf11fb14a84f0683e7cadf7c788ba2";
const SALT_LK2: &str = "8fb73233f73e200aa1f818b5705d4442";
const SALT_PASSPORT: &str = "JwYDpKvLj6MrMqqYU6jTKF17KNO2PXoS";

const APP_ID_CN: &str = "bll8iq97cem8";
const PASSPORT_SDK_VERSION: &str = "2.44.0";

const ENDPOINT_CREATE_QR: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-passport/app/createQRLogin";
const ENDPOINT_QUERY_QR: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-passport/app/queryQRLoginStatus";
const ENDPOINT_EXCHANGE_TOKEN: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-session/app/exchange";
const ENDPOINT_USER_FULL_INFO: &str =
    "https://bbs-api.miyoushe.com/user/api/getUserFullInfo";
const ENDPOINT_GAME_ROLES_BY_STOKEN: &str =
    "https://api-takumi.miyoushe.com/binding/api/getUserGameRolesByStoken";
const ENDPOINT_GEN_AUTH_KEY: &str = "https://api-takumi.mihoyo.com/binding/api/genAuthKey";
const ENDPOINT_AUTH_TICKET_CN: &str =
    "https://passport-api.mihoyo.com/account/ma-cn-verifier/app/createAuthTicketByGameBiz";
const ENDPOINT_AUTH_TICKET_OS: &str =
    "https://sg-public-api.hoyoverse.com/account/ma-verifier/api/createAuthTicketBySToken";

const ENDPOINT_LUNA_INFO: &str = "https://api-takumi.mihoyo.com/event/luna/info";
const ENDPOINT_LUNA_HOME: &str = "https://api-takumi.mihoyo.com/event/luna/home";
const ENDPOINT_LUNA_SIGN: &str = "https://api-takumi.mihoyo.com/event/luna/sign";
const LUNA_ACTIVITY_ID_CN: &str = "e202311201442471";

#[derive(Debug, Clone, Default)]
pub struct SignInfo {
    pub is_sign: bool,
    pub total_sign_day: i32,
    pub today: String,
    pub sign_cnt_missed: i32,
}

#[derive(Debug, Clone, Default)]
pub struct SignRewardItem {
    pub name: String,
    pub count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInOutcome {
    Signed,
    AlreadySigned,
}

pub struct QrLogin {
    pub url: String,
    pub ticket: String,
}

pub enum QrQueryResult {
    Waiting,
    Scanned,
    Expired,
    Confirmed {
        mid: String,
        aid: String,
        stoken: String,
        account_name: String,
    },
}

fn device_id_36() -> &'static str {
    static DEVICE: OnceLock<String> = OnceLock::new();
    DEVICE.get_or_init(|| Uuid::new_v4().to_string())
}

fn device_id_53() -> &'static str {
    static DEVICE: OnceLock<String> = OnceLock::new();
    DEVICE.get_or_init(|| random_alnum(53))
}

fn lifecycle_id() -> &'static str {
    static LIFECYCLE: OnceLock<String> = OnceLock::new();
    LIFECYCLE.get_or_init(|| Uuid::new_v4().to_string())
}

fn random_alnum(len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut result = String::with_capacity(len);
    while result.len() < len {
        let bytes = Uuid::new_v4().into_bytes();
        for byte in bytes {
            if result.len() >= len {
                break;
            }
            result.push(CHARS[(byte as usize) % CHARS.len()] as char);
        }
    }
    result
}

fn random_number() -> String {
    let bytes = Uuid::new_v4().into_bytes();
    let value = 100_000 + (u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 100_000);
    value.to_string()
}

fn md5_hex(text: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(text.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn ds_gen1(salt: &str, include_chars: bool) -> String {
    let t = Utc::now().timestamp();
    let r = if include_chars {
        random_alnum(6)
    } else {
        random_number()
    };
    let content = format!("salt={salt}&t={t}&r={r}");
    let check = md5_hex(&content);
    format!("{t},{r},{check}")
}

fn ds_gen2(salt: &str, include_chars: bool, body: &str, query: &str) -> String {
    let t = Utc::now().timestamp();
    let r = if include_chars {
        random_alnum(6)
    } else {
        random_number()
    };
    let content = format!("salt={salt}&t={t}&r={r}&b={body}&q={query}");
    let check = md5_hex(&content);
    format!("{t},{r},{check}")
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

fn stoken_cookie(user: &HostedUser) -> String {
    format!(
        "mid={};stoken={};stuid={}",
        user.mid, user.stoken, user.aid
    )
}

fn ltoken_cookie(user: &HostedUser) -> String {
    format!(
        "ltmid_v2={};ltoken_v2={};ltuid_v2={}",
        user.mid, user.ltoken, user.aid
    )
}

fn cookie_token_cookie(user: &HostedUser) -> String {
    format!(
        "account_id_v2={};account_mid_v2={};cookie_token_v2={}",
        user.aid, user.mid, user.cookie_token
    )
}

fn request_json(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Result<Value> {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(25)))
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
            request = request.header(*key, *value);
        }
        match body {
            Some(text) => request
                .header("Content-Type", "application/json")
                .send(text.as_bytes()),
            None => request.send_empty(),
        }
    } else {
        let mut request = agent.get(url);
        for (key, value) in headers {
            request = request.header(*key, *value);
        }
        request.call()
    };
    let mut response = response.map_err(|error| anyhow!("网络请求失败: {error}"))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| anyhow!("读取响应失败: {error}"))?;
    serde_json::from_str(&text).map_err(|error| anyhow!("解析响应失败: {error}"))
}

fn check_retcode(value: &Value) -> Result<&Value> {
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("未知错误");
        bail!("米游社返回错误: {message} (retcode={retcode})");
    }
    Ok(value.get("data").unwrap_or(&Value::Null))
}

fn auth_ticket_error(value: &Value) -> anyhow::Error {
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误");
    if matches!(retcode, -100 | 10001) {
        anyhow!("米游社登录状态已失效（{message}，retcode={retcode}），请重新使用「米游社扫码登录」登录账号")
    } else {
        anyhow!("米游社返回错误: {message} (retcode={retcode})")
    }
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
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

/// 扫码登录必须使用米游社 App 渠道（app_id = bll8iq97cem8）：
/// 游戏 SDK / HYP 渠道签发的 SToken 无法用于米游社社区签到。
fn qr_login_headers() -> [(&'static str, &'static str); 9] {
    [
        ("User-Agent", UA_MOBILE),
        ("Accept", "application/json"),
        ("x-rpc-app_id", APP_ID_CN),
        ("x-rpc-client_type", "2"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-game_biz", "bbs_cn"),
        ("x-rpc-sdk_version", PASSPORT_SDK_VERSION),
        ("x-rpc-account_version", PASSPORT_SDK_VERSION),
        ("x-rpc-device_id", device_id_36()),
    ]
}

pub fn create_qr_login() -> Result<QrLogin> {
    let headers = qr_login_headers();
    let value = request_json("POST", ENDPOINT_CREATE_QR, &headers, Some("{}"))?;
    let data = check_retcode(&value)?;
    let url = json_text(data.get("url"));
    let ticket = json_text(data.get("ticket"));
    if url.is_empty() || ticket.is_empty() {
        bail!("获取登录二维码失败，请稍后重试");
    }
    Ok(QrLogin { url, ticket })
}

pub fn query_qr_login(ticket: &str) -> Result<QrQueryResult> {
    let headers = qr_login_headers();
    let body = serde_json::json!({ "ticket": ticket }).to_string();
    let value = request_json("POST", ENDPOINT_QUERY_QR, &headers, Some(&body))?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode == -3501 {
        return Ok(QrQueryResult::Expired);
    }
    let data = check_retcode(&value)?;

    let status = json_text(data.get("status"));
    match status.as_str() {
        "Confirmed" => {
            let Some(tokens) = data.get("tokens").and_then(Value::as_array) else {
                bail!("登录确认结果不完整，请重试");
            };
            let stoken = tokens
                .iter()
                .find(|token| json_i64(token.get("token_type")) == 1)
                .map(|token| json_text(token.get("token")))
                .unwrap_or_default();
            if stoken.is_empty() {
                bail!("登录确认结果不完整，请重试");
            }
            let user_info = data.get("user_info").unwrap_or(&Value::Null);
            let aid = json_text(user_info.get("aid"));
            let mid = json_text(user_info.get("mid"));
            if aid.is_empty() || mid.is_empty() {
                bail!("登录确认结果不完整，请重试");
            }
            Ok(QrQueryResult::Confirmed {
                mid,
                aid,
                stoken,
                account_name: json_text(user_info.get("account_name")),
            })
        }
        "Scanned" => Ok(QrQueryResult::Scanned),
        "Expired" => Ok(QrQueryResult::Expired),
        _ => Ok(QrQueryResult::Waiting),
    }
}

/// 用 SToken 换取目标类型的凭据：2 = LToken，4 = CookieToken。
fn exchange_token(user: &HostedUser, destination: u32) -> Result<String> {
    let stoken_json = serde_json::to_string(&user.stoken)?;
    let mid_json = serde_json::to_string(&user.mid)?;
    let raw = format!(
        "{{\"dst_token_type\":{destination},\"src_token\":{{\"token_type\":1,\"token\":{stoken_json}}},\"mid\":{mid_json}}}"
    );
    let body = raw
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('=', "\\u003d")
        .replace('\'', "\\u0027");
    let ds = ds_gen2(SALT_PASSPORT, true, &body, "");
    let headers = [
        ("User-Agent", UA_PASSPORT),
        ("Accept", "application/json"),
        ("x-rpc-app_id", APP_ID_CN),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "2"),
        ("x-rpc-device_id", device_id_36()),
        ("x-rpc-game_biz", "bbs_cn"),
        ("x-rpc-sdk_version", PASSPORT_SDK_VERSION),
        ("x-rpc-account_version", PASSPORT_SDK_VERSION),
        ("x-rpc-sys_version", "12"),
        ("x-rpc-lifecycle_id", lifecycle_id()),
        ("DS", &ds),
    ];
    let value = request_json("POST", ENDPOINT_EXCHANGE_TOKEN, &headers, Some(&body))
        .context("获取登录凭据失败")?;
    let data = check_retcode(&value).context("获取登录凭据失败")?;
    let token = json_text(data.get("token").and_then(|token| token.get("token")));
    if token.is_empty() {
        bail!("获取登录凭据失败，请重新扫码登录");
    }
    Ok(token)
}

fn fetch_nickname(user: &HostedUser) -> Result<String> {
    let url = format!("{ENDPOINT_USER_FULL_INFO}?uid={}", user.aid);
    let ds = ds_gen1(SALT_K2, true);
    let cookie = stoken_cookie(user);
    let headers = [
        ("User-Agent", UA_MOBILE),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "2"),
        ("x-rpc-device_id", device_id_36()),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://bbs.mihoyo.com/"),
        ("DS", &ds),
    ];
    let value = request_json("GET", &url, &headers, None)?;
    let data = check_retcode(&value)?;
    let nickname = json_text(
        data.get("user_info")
            .and_then(|info| info.get("nickname")),
    );
    if nickname.is_empty() {
        bail!("未获取到昵称");
    }
    Ok(nickname)
}

fn valid_region(region: &str) -> bool {
    matches!(
        region,
        "cn_gf01" | "cn_qd01" | "os_usa" | "os_euro" | "os_asia" | "os_cht"
    )
}

fn fetch_roles_cn(user: &HostedUser) -> Result<Vec<GameRole>> {
    let ds = ds_gen1(SALT_K2, true);
    let cookie = stoken_cookie(user);
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "2"),
        ("x-rpc-device_id", device_id_36()),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://app.mihoyo.com"),
        ("DS", &ds),
    ];
    let value = request_json("GET", ENDPOINT_GAME_ROLES_BY_STOKEN, &headers, None)?;
    let data = check_retcode(&value)?;
    let mut roles = Vec::new();
    if let Some(list) = data.get("list").and_then(Value::as_array) {
        for item in list {
            let game_biz = json_text(item.get("game_biz"));
            if !game_biz.eq_ignore_ascii_case("hk4e_cn") {
                continue;
            }
            let region = json_text(item.get("region"));
            if !valid_region(&region) {
                continue;
            }
            let game_uid = json_text(item.get("game_uid"));
            if game_uid.is_empty() {
                continue;
            }
            roles.push(GameRole {
                game_uid,
                region,
                nickname: json_text(item.get("nickname")),
                level: json_i64(item.get("level")) as i32,
                region_name: json_text(item.get("region_name")),
                is_chosen: item
                    .get("is_chosen")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                game_biz,
            });
        }
    }
    Ok(roles)
}

/// 完成米游社扫码/凭据登录：换取 LToken、获取昵称与角色列表。
pub fn complete_login(
    mid: String,
    aid: String,
    stoken: String,
    fallback_nickname: String,
) -> Result<HostedUser> {
    let mut user = HostedUser {
        mid,
        aid,
        stoken,
        nickname: fallback_nickname,
        ..Default::default()
    };
    user.ltoken = exchange_token(&user, 2)?;
    user.cookie_token = exchange_token(&user, 4).unwrap_or_default();
    if let Ok(nickname) = fetch_nickname(&user) {
        user.nickname = nickname;
    }
    if user.nickname.is_empty() {
        user.nickname = format!("米游社用户 {}", user.mid);
    }
    user.roles = fetch_roles_cn(&user)?;
    user.is_oversea = user.roles.iter().any(|role| role.is_oversea());
    Ok(user)
}

/// 手动粘贴 Cookie 登录（需要包含 stoken、stuid、mid）。
pub fn login_from_cookie(input: &str) -> Result<HostedUser> {
    let mut map: HashMap<String, String> = HashMap::new();
    for part in input.split([';', '\r', '\n']) {
        if let Some((key, value)) = part.split_once('=') {
            let key = key.trim().to_ascii_lowercase();
            if !key.is_empty() {
                map.entry(key).or_insert_with(|| value.trim().to_owned());
            }
        }
    }
    let get = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|key| map.get(*key))
            .cloned()
            .unwrap_or_default()
    };
    let stoken = get(&["stoken", "s_token"]);
    let aid = get(&[
        "stuid",
        "ltuid_v2",
        "account_id_v2",
        "ltuid",
        "account_id",
    ]);
    let mid = get(&["mid", "ltmid_v2", "account_mid_v2"]);
    if stoken.is_empty() || aid.is_empty() || mid.is_empty() {
        bail!("Cookie 不完整，请粘贴包含 stoken、stuid、mid 的米游社 Cookie");
    }
    complete_login(mid, aid, stoken, String::new())
}

/// 通过米游社账号生成祈愿历史查询参数（仅国服）。
pub fn gacha_query_for_role(user: &HostedUser, role: &GameRole) -> Result<GachaQuery> {
    if role.is_oversea() {
        bail!("国际服账号暂不支持通过米游社账号刷新，请使用游戏内刷新或手动链接。");
    }
    let game_uid: i64 = role
        .game_uid
        .parse()
        .with_context(|| format!("无效的游戏 UID: {}", role.game_uid))?;
    let body = serde_json::json!({
        "auth_appid": "webview_gacha",
        "game_biz": "hk4e_cn",
        "game_uid": game_uid,
        "region": role.region,
    })
    .to_string();
    let ds = ds_gen1(SALT_LK2, true);
    let cookie = stoken_cookie(user);
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://app.mihoyo.com"),
        ("DS", &ds),
    ];
    let value = request_json("POST", ENDPOINT_GEN_AUTH_KEY, &headers, Some(&body))
        .context("获取祈愿记录访问凭据失败")?;
    let data = check_retcode(&value).context("获取祈愿记录访问凭据失败")?;
    let authkey = json_text(data.get("authkey"));
    if authkey.is_empty() {
        bail!("获取祈愿记录访问凭据失败，请确认米游社账号登录仍然有效");
    }
    let authkey_ver = json_i64(data.get("authkey_ver"));
    let sign_type = json_i64(data.get("sign_type"));
    let params = vec![
        ("lang".to_owned(), "zh-cn".to_owned()),
        ("auth_appid".to_owned(), "webview_gacha".to_owned()),
        ("authkey".to_owned(), encode_component(&authkey)),
        ("authkey_ver".to_owned(), authkey_ver.to_string()),
        ("sign_type".to_owned(), sign_type.to_string()),
    ];
    Ok(GachaQuery {
        params,
        is_oversea: false,
    })
}

/// 创建 `login_auth_ticket`，用于启动游戏时免手动登录。
pub fn create_auth_ticket(user: &HostedUser, role: &GameRole) -> Result<String> {
    if !user.has_stoken() {
        bail!("当前米游社账号缺少 SToken，无法创建游戏登录凭据。请到「米游社账号」使用「米游社扫码登录」重新登录（网页登录与不含 stoken 的 Cookie 登录不提供该凭据）");
    }
    if role.is_oversea() {
        let body = serde_json::json!({
            "biz_name": "hk4e_global",
            "mid": user.mid,
            "stoken": user.stoken,
        })
        .to_string();
        let headers = [
            ("User-Agent", UA_HOYO),
            ("Accept", "application/json"),
            ("x-rpc-app_id", "ddxf6vlr1reo"),
            ("x-rpc-client_type", "3"),
            ("x-rpc-game_biz", "hyp_global"),
            ("x-rpc-device_id", device_id_53()),
        ];
        let value = request_json("POST", ENDPOINT_AUTH_TICKET_OS, &headers, Some(&body))
            .context("获取游戏登录凭据失败")?;
        let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
        if retcode != 0 {
            return Err(auth_ticket_error(&value)).context("获取游戏登录凭据失败");
        }
        let data = value.get("data").unwrap_or(&Value::Null);
        let ticket = json_text(data.get("ticket"));
        if ticket.is_empty() {
            bail!("获取游戏登录凭据失败，请重新登录米游社账号");
        }
        return Ok(ticket);
    }

    let uid: i64 = user
        .aid
        .parse()
        .with_context(|| format!("无效的账号 ID: {}", user.aid))?;
    let body = serde_json::json!({
        "game_biz": "hk4e_cn",
        "mid": user.mid,
        "stoken": user.stoken,
        "uid": uid,
    })
    .to_string();
    let cookie = ltoken_cookie(user);
    let headers = [
        ("User-Agent", UA_HOYO),
        ("Accept", "application/json"),
        ("x-rpc-app_id", "ddxf5dufpuyo"),
        ("x-rpc-client_type", "3"),
        ("x-rpc-game_biz", "hyp_cn"),
        ("x-rpc-sdk_version", "2.55.2"),
        ("x-rpc-device_id", device_id_53()),
        ("x-rpc-device_model", "x86_64"),
        ("x-rpc-device_os", "Windows 11 Version 2009"),
        ("x-rpc-language", "zh-cn"),
        ("Cookie", cookie.as_str()),
    ];
    let value = request_json("POST", ENDPOINT_AUTH_TICKET_CN, &headers, Some(&body))
        .context("获取游戏登录凭据失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        return Err(auth_ticket_error(&value)).context("获取游戏登录凭据失败");
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    let ticket = json_text(data.get("ticket"));
    if ticket.is_empty() {
        bail!("获取游戏登录凭据失败，请重新登录米游社账号");
    }
    Ok(ticket)
}

/// 若账号尚未保存 CookieToken，则通过 SToken 重新换取。
pub fn ensure_cookie_token(user: &HostedUser) -> Result<String> {
    if !user.cookie_token.is_empty() {
        return Ok(user.cookie_token.clone());
    }
    exchange_token(user, 4).context("获取签到凭据失败")
}

fn sign_in_retcode_error(retcode: i64, message: &str) -> anyhow::Error {
    let text = match retcode {
        -100 | 10001 => "登录状态已失效，请重新登录米游社账号".to_owned(),
        _ if message.is_empty() => format!("米游社返回错误 (retcode={retcode})"),
        _ => format!("{message} (retcode={retcode})"),
    };
    anyhow!(text)
}

/// 查询指定角色的米游社签到状态。
pub fn sign_in_info(user: &HostedUser, role: &GameRole) -> Result<SignInfo> {
    if role.is_oversea() {
        bail!("暂不支持国际服米游社签到");
    }
    let url = format!(
        "{ENDPOINT_LUNA_INFO}?lang=zh-cn&act_id={LUNA_ACTIVITY_ID_CN}&uid={}&region={}",
        role.game_uid, role.region
    );
    let ds = ds_gen1(SALT_LK2, true);
    let cookie = cookie_token_cookie(user);
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("x-rpc-signgame", "hk4e"),
        ("Cookie", cookie.as_str()),
        ("DS", &ds),
    ];
    let value = request_json("GET", &url, &headers, None).context("查询签到状态失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误");
    if retcode != 0 {
        return Err(sign_in_retcode_error(retcode, message));
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    Ok(SignInfo {
        is_sign: data
            .get("is_sign")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        total_sign_day: json_i64(data.get("total_sign_day")) as i32,
        today: json_text(data.get("today")),
        sign_cnt_missed: json_i64(data.get("sign_cnt_missed")) as i32,
    })
}

/// 获取本月签到奖励列表（用于显示今日奖励）。
pub fn sign_in_rewards(user: &HostedUser) -> Result<Vec<SignRewardItem>> {
    let url = format!("{ENDPOINT_LUNA_HOME}?lang=zh-cn&act_id={LUNA_ACTIVITY_ID_CN}");
    let cookie = cookie_token_cookie(user);
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("x-rpc-signgame", "hk4e"),
        ("Cookie", cookie.as_str()),
    ];
    let value = request_json("GET", &url, &headers, None).context("获取签到奖励失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误");
    if retcode != 0 {
        return Err(sign_in_retcode_error(retcode, message));
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    let mut rewards = Vec::new();
    if let Some(awards) = data.get("awards").and_then(Value::as_array) {
        for award in awards {
            let name = json_text(award.get("name"));
            if name.is_empty() {
                continue;
            }
            rewards.push(SignRewardItem {
                name,
                count: json_i64(award.get("cnt")) as i32,
            });
        }
    }
    Ok(rewards)
}

/// 执行米游社签到。
pub fn sign_in(user: &HostedUser, role: &GameRole) -> Result<SignInOutcome> {
    if role.is_oversea() {
        bail!("暂不支持国际服米游社签到");
    }
    let body = serde_json::json!({
        "act_id": LUNA_ACTIVITY_ID_CN,
        "region": role.region,
        "uid": role.game_uid,
    })
    .to_string();
    let ds = ds_gen1(SALT_LK2, true);
    let cookie = cookie_token_cookie(user);
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("x-rpc-signgame", "hk4e"),
        ("Cookie", cookie.as_str()),
        ("DS", &ds),
    ];
    let value = request_json("POST", ENDPOINT_LUNA_SIGN, &headers, Some(&body))
        .context("米游社签到请求失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode == -5003 {
        return Ok(SignInOutcome::AlreadySigned);
    }
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误");
    if retcode != 0 {
        return Err(sign_in_retcode_error(retcode, message));
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    let risk_code = json_i64(data.get("risk_code"));
    let is_risk = data
        .get("is_risk")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || risk_code != 0
        || !json_text(data.get("gt")).is_empty();
    if is_risk {
        bail!("米游社要求进行风险验证，请在米游社 App 内手动签到");
    }
    Ok(SignInOutcome::Signed)
}

#[derive(Debug, Clone, Default)]
pub struct DailyNoteExpedition {
    pub finished: bool,
    pub remained_time: i64,
}

#[derive(Debug, Clone, Default)]
pub struct DailyNoteRecoveryTime {
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub reached: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DailyNoteTransformer {
    pub obtained: bool,
    pub recovery: Option<DailyNoteRecoveryTime>,
}

#[derive(Debug, Clone, Default)]
pub struct DailyNoteArchonQuest {
    pub status: String,
    pub chapter_num: String,
    pub chapter_title: String,
}

#[derive(Debug, Clone, Default)]
pub struct DailyNote {
    pub current_resin: i64,
    pub max_resin: i64,
    pub resin_recovery_time: i64,
    pub finished_task_num: i64,
    pub total_task_num: i64,
    pub is_extra_task_reward_received: bool,
    pub current_expedition_num: i64,
    pub max_expedition_num: i64,
    pub expeditions: Vec<DailyNoteExpedition>,
    pub current_home_coin: i64,
    pub max_home_coin: i64,
    pub home_coin_recovery_time: i64,
    pub remain_resin_discount_num: i64,
    pub resin_discount_num_limit: i64,
    pub transformer: Option<DailyNoteTransformer>,
    pub archon_quest_progress_present: bool,
    pub archon_quest_finished: bool,
    pub archon_quest: Option<DailyNoteArchonQuest>,
    pub attendance_visible: bool,
    pub stored_attendance: f64,
    pub stored_attendance_refresh_countdown: i64,
    pub fetched_at: chrono::DateTime<Utc>,
}

fn json_bool(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) != 0,
        Some(Value::String(text)) => text.eq_ignore_ascii_case("true") || text == "1",
        _ => false,
    }
}

fn json_f64(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => text.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn parse_daily_note(data: &Value) -> DailyNote {
    let mut note = DailyNote {
        current_resin: json_i64(data.get("current_resin")),
        max_resin: json_i64(data.get("max_resin")),
        resin_recovery_time: json_i64(data.get("resin_recovery_time")),
        finished_task_num: json_i64(data.get("finished_task_num")),
        total_task_num: json_i64(data.get("total_task_num")),
        is_extra_task_reward_received: json_bool(data.get("is_extra_task_reward_received")),
        current_expedition_num: json_i64(data.get("current_expedition_num")),
        max_expedition_num: json_i64(data.get("max_expedition_num")),
        current_home_coin: json_i64(data.get("current_home_coin")),
        max_home_coin: json_i64(data.get("max_home_coin")),
        home_coin_recovery_time: json_i64(data.get("home_coin_recovery_time")),
        remain_resin_discount_num: json_i64(data.get("remain_resin_discount_num")),
        resin_discount_num_limit: json_i64(data.get("resin_discount_num_limit")),
        fetched_at: Utc::now(),
        ..Default::default()
    };

    if let Some(expeditions) = data.get("expeditions").and_then(Value::as_array) {
        for expedition in expeditions {
            let status = json_text(expedition.get("status"));
            note.expeditions.push(DailyNoteExpedition {
                finished: status.eq_ignore_ascii_case("Finished"),
                remained_time: json_i64(expedition.get("remained_time")),
            });
        }
    }

    if let Some(daily_task) = data.get("daily_task").filter(|value| value.is_object()) {
        if note.total_task_num == 0 {
            note.total_task_num = json_i64(daily_task.get("total_num"));
        }
        if note.finished_task_num == 0 {
            note.finished_task_num = json_i64(daily_task.get("finished_num"));
        }
        if !note.is_extra_task_reward_received {
            note.is_extra_task_reward_received =
                json_bool(daily_task.get("is_extra_task_reward_received"));
        }
        note.attendance_visible = json_bool(daily_task.get("attendance_visible"));
        note.stored_attendance = json_f64(daily_task.get("stored_attendance"));
        note.stored_attendance_refresh_countdown =
            json_i64(daily_task.get("stored_attendance_refresh_countdown"));
    }

    if let Some(transformer) = data.get("transformer").filter(|value| value.is_object()) {
        let mut parsed = DailyNoteTransformer {
            obtained: json_bool(transformer.get("obtained")),
            recovery: None,
        };
        if let Some(recovery) = transformer
            .get("recovery_time")
            .filter(|value| value.is_object())
        {
            parsed.recovery = Some(DailyNoteRecoveryTime {
                day: json_i64(recovery.get("Day").or_else(|| recovery.get("day"))),
                hour: json_i64(recovery.get("Hour").or_else(|| recovery.get("hour"))),
                minute: json_i64(recovery.get("Minute").or_else(|| recovery.get("minute"))),
                second: json_i64(recovery.get("Second").or_else(|| recovery.get("second"))),
                reached: json_bool(recovery.get("reached")),
            });
        }
        note.transformer = Some(parsed);
    }

    if let Some(progress) = data
        .get("archon_quest_progress")
        .filter(|value| value.is_object())
    {
        note.archon_quest_progress_present = true;
        let list = progress.get("list").and_then(Value::as_array);
        note.archon_quest_finished = list.map(|items| items.is_empty()).unwrap_or(false);
        if let Some(quest) = list.and_then(|items| items.first()) {
            note.archon_quest = Some(DailyNoteArchonQuest {
                status: json_text(quest.get("status")),
                chapter_num: json_text(quest.get("chapter_num")),
                chapter_title: json_text(quest.get("chapter_title")),
            });
        }
    }

    note
}

/// 获取原神实时便笺（树脂、每日委托、探索派遣、洞天宝钱等）。
pub fn fetch_daily_note(user: &HostedUser, role: &GameRole) -> Result<DailyNote> {
    if role.is_oversea() {
        bail!("暂不支持国际服实时便笺");
    }
    let query = format!("role_id={}&server={}", role.game_uid, role.region);
    let url = format!(
        "https://api-takumi-record.mihoyo.com/game_record/app/genshin/api/dailyNote?{query}"
    );
    let ds = ds_gen2("xV8v4Qu54lUKrEYFZkJhB8cuOh9Asafs", false, "", &query);
    let cookie = format!("{};{}", cookie_token_cookie(user), ltoken_cookie(user));
    let headers = [
        ("User-Agent", UA_CN),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("x-rpc-tool_verison", "v5.0.1-ys"),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://webstatic.mihoyo.com"),
        ("DS", &ds),
    ];
    let value = request_json("GET", &url, &headers, None).context("获取实时便笺失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("未知错误");
    if retcode != 0 {
        if retcode == -100 || retcode == 10001 {
            bail!("登录状态已失效，请重新登录米游社账号");
        }
        if retcode == 1034 || retcode == -352 {
            bail!("米游社要求进行验证，请前往「米游社-旅行工具-原神战绩-实时便笺」查看");
        }
        bail!("米游社返回错误: {message} (retcode={retcode})");
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    if data.is_null() {
        bail!("未获取到实时便笺数据（{message}）");
    }
    Ok(parse_daily_note(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cookie_components() {
        let mut map = HashMap::new();
        for part in "stuid=1000;stoken=abc%3D;mid=2000;ltoken_v2=lt".split(';') {
            let (key, value) = part.split_once('=').unwrap();
            map.insert(key.to_ascii_lowercase(), value.to_owned());
        }
        assert_eq!(map.get("stoken").map(String::as_str), Some("abc%3D"));
        assert_eq!(map.get("stuid").map(String::as_str), Some("1000"));
        assert_eq!(map.get("mid").map(String::as_str), Some("2000"));
    }

    #[test]
    fn ds_gen2_matches_known_format() {
        let body = "{\"dst_token_type\":2}";
        let ds = ds_gen2(SALT_PASSPORT, true, body, "");
        let parts: Vec<&str> = ds.split(',').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 32);
    }
}

/// 网页登录得到的 Cookie 键值对登录：兼容 `cookie_token` / `ltoken` / `stoken`。
///
/// 网页登录只提供 `cookie_token`、`ltoken`、`account_id` 等字段，没有 `stoken`。
/// 这里直接用这些 Cookie 获取昵称与角色列表，并把 `cookie_token` / `ltoken` 保存到
/// `HostedUser` 中，后续的签到、便笺与祈愿查询都基于这些凭据。
pub fn login_from_web_cookies(cookies: &HashMap<String, String>) -> Result<HostedUser> {
    let get = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|key| {
                cookies
                    .get(*key)
                    .map(|value| value.trim().to_owned())
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default()
    };

    let aid = get(&["account_id", "account_id_v2", "ltuid", "ltuid_v2", "stuid"]);
    let mid = get(&["account_mid_v2", "ltmid_v2", "mid", "account_id", "ltuid"]);
    let cookie_token = get(&["cookie_token", "cookie_token_v2"]);
    let ltoken = get(&["ltoken", "ltoken_v2"]);
    let stoken = get(&["stoken", "stoken_v2"]);

    if aid.is_empty() {
        bail!("网页登录未返回账号信息，请重试");
    }
    if cookie_token.is_empty() && ltoken.is_empty() && stoken.is_empty() {
        bail!("网页登录未返回登录凭据，请重试");
    }

    // 优先用 cookie_token 组请求角色列表（网页登录的常规路径）。
    let cookie = {
        let mut parts = Vec::new();
        if !cookie_token.is_empty() {
            let v2 = cookies.contains_key("cookie_token_v2");
            parts.push(format!(
                "{}={}",
                if v2 { "cookie_token_v2" } else { "cookie_token" },
                cookie_token
            ));
            parts.push(format!(
                "{}={}",
                if v2 { "account_id_v2" } else { "account_id" },
                aid
            ));
            if v2 && !mid.is_empty() {
                parts.push(format!("account_mid_v2={mid}"));
            }
            if !ltoken.is_empty() {
                let l2 = cookies.contains_key("ltoken_v2");
                parts.push(format!(
                    "{}={}",
                    if l2 { "ltoken_v2" } else { "ltoken" },
                    ltoken
                ));
                parts.push(format!(
                    "{}={}",
                    if l2 { "ltuid_v2" } else { "ltuid" },
                    aid
                ));
                if l2 && !mid.is_empty() {
                    parts.push(format!("ltmid_v2={mid}"));
                }
            }
        } else if !ltoken.is_empty() {
            let l2 = cookies.contains_key("ltoken_v2");
            parts.push(format!(
                "{}={}",
                if l2 { "ltoken_v2" } else { "ltoken" },
                ltoken
            ));
            parts.push(format!(
                "{}={}",
                if l2 { "ltuid_v2" } else { "ltuid" },
                aid
            ));
            if l2 && !mid.is_empty() {
                parts.push(format!("ltmid_v2={mid}"));
            }
        } else {
            parts.push(format!("stoken={stoken}; mid={mid}; stuid={aid}"));
        }
        parts.join("; ")
    };

    // getUserGameRolesByCookie 使用 x4 盐值，与 stoken 接口的 k2 不同。
    let ds = ds_gen2("xV8v4Qu54lUKrEYFZkJhB8cuoh9NXmz9", false, "", "game_biz=hk4e_cn");
    let headers = [
        (
            "User-Agent",
            "Mozilla/5.0 (Linux; Android 12; Unspecified Device) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/103.0.5060.129 Mobile Safari/537.36 miHoYoBBS/2.93.1",
        ),
        ("Accept", "application/json"),
        ("x-rpc-app_version", "2.93.1"),
        ("x-rpc-client_type", "5"),
        ("x-rpc-device_id", device_id_36()),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://act.mihoyo.com/"),
        ("Origin", "https://act.mihoyo.com"),
        ("DS", &ds),
    ];
    let url = "https://api-takumi.mihoyo.com/binding/api/getUserGameRolesByCookie?game_biz=hk4e_cn";
    let value = request_json("GET", url, &headers, None).context("获取角色列表失败")?;
    let retcode = value.get("retcode").and_then(Value::as_i64).unwrap_or(-1);
    if retcode != 0 {
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("未知错误");
        bail!("登录状态无效: {message} (retcode={retcode})");
    }
    let data = value.get("data").unwrap_or(&Value::Null);
    let mut roles = Vec::new();
    if let Some(list) = data.get("list").and_then(Value::as_array) {
        for item in list {
            let game_uid = json_text(item.get("game_uid"));
            let region = json_text(item.get("region"));
            if game_uid.is_empty() || !valid_region(&region) {
                continue;
            }
            roles.push(GameRole {
                game_uid,
                region,
                nickname: json_text(item.get("nickname")),
                level: json_i64(item.get("level")) as i32,
                region_name: json_text(item.get("region_name")),
                is_chosen: item
                    .get("is_chosen")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                game_biz: json_text(item.get("game_biz")),
            });
        }
    }

    let mut user = HostedUser {
        mid,
        aid,
        stoken,
        ltoken,
        cookie_token,
        nickname: String::new(),
        is_oversea: roles.iter().any(|role| role.is_oversea()),
        roles,
    };
    if let Ok(nickname) = fetch_nickname_from_cookies(cookies, &user) {
        user.nickname = nickname;
    }
    if user.nickname.is_empty() {
        user.nickname = format!("米游社用户 {}", user.mid);
    }
    Ok(user)
}

fn fetch_nickname_from_cookies(
    cookies: &HashMap<String, String>,
    user: &HostedUser,
) -> Result<String> {
    let url = format!("{ENDPOINT_USER_FULL_INFO}?uid={}", user.aid);
    let ds = ds_gen1(SALT_K2, true);
    let cookie = if !user.cookie_token.is_empty() {
        cookie_token_cookie(user)
    } else if !user.ltoken.is_empty() {
        ltoken_cookie(user)
    } else if !cookies.is_empty() {
        cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ")
    } else {
        stoken_cookie(user)
    };
    let headers = [
        ("User-Agent", UA_MOBILE),
        ("Accept", "application/json"),
        ("x-rpc-app_version", APP_VERSION),
        ("x-rpc-client_type", "2"),
        ("x-rpc-device_id", device_id_36()),
        ("Cookie", cookie.as_str()),
        ("Referer", "https://bbs.mihoyo.com/"),
        ("DS", &ds),
    ];
    let value = request_json("GET", &url, &headers, None)?;
    let data = check_retcode(&value)?;
    let nickname = json_text(data.get("user_info").and_then(|info| info.get("nickname")));
    if nickname.is_empty() {
        bail!("未获取到昵称");
    }
    Ok(nickname)
}
