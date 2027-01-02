//! 抓取米游社原神百科页面（今日素材/生日、近期活动）。
//!
//! 百科页面由前端脚本渲染，没有稳定的公开 JSON 接口，因此使用离屏的 WebView2
//! 加载页面并注入脚本读取 DOM，与芙芙启动器的做法一致。

use std::cell::RefCell;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
    PostQuitMessage, RegisterClassW, TranslateMessage, MSG, PM_REMOVE, SW_SHOWNOACTIVATE,
    ShowWindow, WM_CLOSE, WM_DESTROY, WM_QUIT, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE,
};

const MATERIALS_URL: &str =
    "https://baike.mihoyo.com/ys/obc/channel/map/193?bbs_presentation_style=no_header&visit_device=pc";
const ACTIVITIES_URL: &str = "https://baike.mihoyo.com/ys/obc/channel/position/48/53?bbs_presentation_style=no_header&visit_device=pc&no_page_view=1";

const PAGE_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BirthdayInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub img: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MaterialItem {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub materials: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MaterialGroup {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub items: Vec<MaterialItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivityItem {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub img: String,
    #[serde(default)]
    pub time: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct MaterialsResult {
    #[serde(default)]
    date: String,
    #[serde(default)]
    birthday: Option<BirthdayInfo>,
    #[serde(default)]
    groups: Vec<MaterialGroup>,
}

/// 一次抓取得到的全部百科数据；素材与活动各自记录错误，允许部分成功。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BaikeDaily {
    pub date: String,
    pub birthday: Option<BirthdayInfo>,
    pub groups: Vec<MaterialGroup>,
    pub activities: Vec<ActivityItem>,
    pub materials_error: Option<String>,
    pub activities_error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct DailyCache {
    /// 抓取当天的本地日期（YYYY-MM-DD），跨天后自动失效
    day: String,
    daily: BaikeDaily,
}

fn daily_cache_file(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("Cache").join("Baike").join("daily.json")
}

/// 读取当天缓存；日期不匹配、损坏或素材抓取失败时返回 None。
pub fn load_cached_daily(data_dir: &Path, today: &str) -> Option<BaikeDaily> {
    let text = std::fs::read_to_string(daily_cache_file(data_dir)).ok()?;
    let cache: DailyCache = serde_json::from_str(&text).ok()?;
    if cache.day != today
        || cache.daily.materials_error.is_some()
        || cache.daily.groups.is_empty()
    {
        return None;
    }
    Some(cache.daily)
}

/// 保存当天百科数据；仅缓存素材抓取成功的结果，失败时保留旧缓存。
pub fn save_cached_daily(data_dir: &Path, today: &str, daily: &BaikeDaily) -> Result<()> {
    if daily.materials_error.is_some() || daily.groups.is_empty() {
        return Ok(());
    }
    let path = daily_cache_file(data_dir);
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(parent)?;
    let cache = DailyCache {
        day: today.to_owned(),
        daily: daily.clone(),
    };
    let text = serde_json::to_string(&cache)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(tmp, path)?;
    Ok(())
}

thread_local! {
    static SCRAPER_OBJECTS: RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>> =
        const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            SCRAPER_OBJECTS.with(|slot| {
                if let Some((controller, _webview)) = slot.borrow_mut().take() {
                    let _ = controller.Close();
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn pump_messages() {
    let mut message: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            if message.message == WM_QUIT {
                break;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn execute_script(webview: &ICoreWebView2, script: &str) -> Result<String> {
    let script_w = wide(script);
    let owner = webview.clone();
    let result: std::sync::Arc<std::sync::Mutex<Option<String>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    let slot = result.clone();
    ExecuteScriptCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            owner
                .ExecuteScript(PCWSTR(script_w.as_ptr()), &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, json| {
            code?;
            let text = json;
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(text);
            }
            Ok(())
        }),
    )
    .map_err(|error| anyhow!("执行页面脚本失败: {error:?}"))?;
    result
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .ok_or_else(|| anyhow!("页面脚本没有返回结果"))
}

fn call_devtools(webview: &ICoreWebView2, method: &str, params: &str) -> Result<()> {
    let method_w = wide(method);
    let params_w = wide(params);
    let owner = webview.clone();
    CallDevToolsProtocolMethodCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            owner
                .CallDevToolsProtocolMethod(
                    PCWSTR(method_w.as_ptr()),
                    PCWSTR(params_w.as_ptr()),
                    &handler,
                )
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(|code, _result| code),
    )
    .map_err(|error| anyhow!("调用 WebView2 调试协议失败: {error:?}"))
}

fn navigate(webview: &ICoreWebView2, url: &str) -> Result<()> {
    let url_w = wide(url);
    unsafe { webview.Navigate(PCWSTR(url_w.as_ptr())) }
        .map_err(|error| anyhow!("打开页面失败: {error:?}"))
}

fn wait_for_selector(webview: &ICoreWebView2, selector: &str, timeout: Duration) -> Result<()> {
    let script = format!("document.querySelectorAll('{}').length", selector);
    let deadline = Instant::now() + timeout;
    loop {
        pump_messages();
        if let Ok(raw) = execute_script(webview, &script) {
            let count = raw.trim().trim_matches('"').parse::<u32>().unwrap_or(0);
            if count > 0 {
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            bail!("页面加载超时，未找到元素 {selector}");
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn decode_script_json(raw: &str) -> Result<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        bail!("页面没有返回数据");
    }
    // ExecuteScript 会把 JS 返回值序列化成 JSON；脚本返回的是 JSON.stringify 的字符串，
    // 因此需要先解出字符串，再解析一次。
    let inner: String = serde_json::from_str(trimmed).context("解析页面脚本返回值失败")?;
    serde_json::from_str(&inner).context("解析页面 JSON 失败")
}

fn setup_webview_inner(hwnd: HWND, user_data_dir: &Path) -> Result<ICoreWebView2> {
    let _ = std::fs::create_dir_all(user_data_dir);
    let user_data = wide(&user_data_dir.to_string_lossy());
    let environment = unsafe {
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                CreateCoreWebView2EnvironmentWithOptions(
                    None,
                    PCWSTR(user_data.as_ptr()),
                    None::<&ICoreWebView2EnvironmentOptions>,
                    &handler,
                )
                .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |code, environment| {
                code?;
                let _ = tx.send(environment);
                Ok(())
            }),
        )
        .map_err(|error| anyhow!("初始化 WebView2 失败: {error:?}"))?;
        rx.recv()
            .map_err(|_| anyhow!("WebView2 初始化被取消"))?
            .ok_or_else(|| anyhow!("WebView2 运行环境不可用，请确认已安装 WebView2 Runtime"))?
    };

    let controller = unsafe {
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                environment
                    .CreateCoreWebView2Controller(hwnd, &handler)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |code, controller| {
                code?;
                let _ = tx.send(controller);
                Ok(())
            }),
        )
        .map_err(|error| anyhow!("创建 WebView2 控制器失败: {error:?}"))?;
        rx.recv()
            .map_err(|_| anyhow!("WebView2 控制器创建被取消"))?
            .ok_or_else(|| anyhow!("无法创建 WebView2 视图"))?
    };

    unsafe {
        let _ = controller.SetBounds(RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        });
        let _ = controller.SetIsVisible(true);
    }
    let webview = unsafe { controller.CoreWebView2()? };
    unsafe {
        if let Ok(settings) = webview.Settings() {
            let _ = settings.SetAreDevToolsEnabled(false);
            let _ = settings.SetAreDefaultContextMenusEnabled(false);
            let _ = settings.SetIsStatusBarEnabled(false);
        }
    }
    SCRAPER_OBJECTS.with(|slot| *slot.borrow_mut() = Some((controller, webview.clone())));
    let _ = call_devtools(
        &webview,
        "Emulation.setDeviceMetricsOverride",
        r#"{"width":1920,"height":1080,"deviceScaleFactor":1,"mobile":false}"#,
    );
    Ok(webview)
}

fn setup_webview(user_data_dir: &Path) -> Result<(HWND, ICoreWebView2)> {
    unsafe {
        let hinstance = GetModuleHandleW(None).context("获取模块句柄失败")?;
        let class_name = w!("CitlaliToolboxBaikeScraper");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: HINSTANCE(hinstance.0),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&class);
        let title = wide("CitlaliToolbox Baike Scraper");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            -32000,
            -32000,
            1920,
            1080,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            None,
        )
        .context("创建抓取窗口失败")?;
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        match setup_webview_inner(hwnd, user_data_dir) {
            Ok(webview) => Ok((hwnd, webview)),
            Err(error) => {
                let _ = DestroyWindow(hwnd);
                Err(error)
            }
        }
    }
}

const MATERIALS_JS: &str = r##"
(function() {
    var result = { date: '', birthday: null, groups: [] };
    try {
        var dateEl = document.querySelector('.calendar__today-date');
        if(dateEl) result.date = dateEl.innerText.trim().replace(/[\r\n]/g, ' ');
        var bdayEl = document.querySelector('.calendar__today-event-birthday');
        if(bdayEl) {
            var name = bdayEl.querySelector('.calendar__today-name');
            var img = bdayEl.querySelector('img');
            result.birthday = {
                name: name ? name.textContent.replace('今天是','').replace('的生日哦~','').trim() : '',
                img: img ? img.src : ''
            };
        }
        var rows = document.querySelectorAll('.cal-pc__row');
        rows.forEach(function(row) {
            var colName = row.querySelector('.cal-pc__col');
            if(!colName || colName.classList.contains('cal-pc__slider') || colName.classList.contains('cal-pc__month')) return;
            var catName = colName.textContent.trim();
            if(catName.length < 2 && '一二三四五六日'.indexOf(catName) >= 0) return;
            var group = { category: catName, items: [] };
            var items = row.querySelectorAll('.cal-pc__item');
            items.forEach(function(item) {
                var nameEl = item.querySelector('.cal-pc__name');
                var imgEl = item.querySelector('.cal-pc__img');
                var imgUrl = imgEl ? (imgEl.getAttribute('data-src') || imgEl.src) : '';
                var popover = item.querySelector('.cal-material-popover');
                var domainName = '';
                var matImages = [];
                if(popover) {
                    var domainEl = popover.querySelector('.way__content--title');
                    if(domainEl) domainName = domainEl.textContent.trim();
                    popover.querySelectorAll('.cal-material-popover__item img').forEach(function(m) {
                        matImages.push(m.getAttribute('data-src') || m.src);
                    });
                }
                if(nameEl) {
                    group.items.push({
                        name: nameEl.textContent.trim(),
                        icon: imgUrl,
                        domain: domainName,
                        materials: matImages
                    });
                }
            });
            if(group.items.length > 0) result.groups.push(group);
        });
    } catch(e) { return JSON.stringify({error: e.message}); }
    return JSON.stringify(result);
})();
"##;

const ACTIVITIES_JS: &str = r##"
(function() {
    var list = [];
    try {
        var items = document.querySelectorAll('.hit-card-list li');
        items.forEach(function(item) {
            var title = item.querySelector('h5');
            var subtitle = item.querySelector('p');
            var imgDiv = item.querySelector('.item__left');
            var imgUrl = '';
            if(imgDiv) {
                imgUrl = imgDiv.getAttribute('data-src');
                if(!imgUrl && imgDiv.style.backgroundImage) {
                    imgUrl = imgDiv.style.backgroundImage.slice(4, -1).replace(/['"]/g, '');
                }
            }
            if(!imgUrl) {
                var imgTag = item.querySelector('img');
                if(imgTag) imgUrl = imgTag.getAttribute('data-src') || imgTag.src;
            }
            var countdown = item.querySelector('.count-down');
            if(title) {
                list.push({
                    title: title.textContent.trim(),
                    subtitle: subtitle ? subtitle.textContent.trim() : '',
                    img: imgUrl || '',
                    time: countdown ? countdown.textContent.trim() : ''
                });
            }
        });
    } catch(e) { return JSON.stringify({error: e.message}); }
    return JSON.stringify(list);
})();
"##;

fn scrape_materials(webview: &ICoreWebView2) -> Result<MaterialsResult> {
    navigate(webview, MATERIALS_URL)?;
    std::thread::sleep(Duration::from_millis(400));
    wait_for_selector(webview, ".channel__calendar", PAGE_TIMEOUT)?;
    let raw = execute_script(webview, MATERIALS_JS)?;
    let value = decode_script_json(&raw)?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        bail!("页面脚本错误: {error}");
    }
    serde_json::from_value(value).context("解析今日素材数据失败")
}

fn scrape_activities(webview: &ICoreWebView2) -> Result<Vec<ActivityItem>> {
    navigate(webview, ACTIVITIES_URL)?;
    std::thread::sleep(Duration::from_millis(400));
    wait_for_selector(webview, ".hit-card-list", PAGE_TIMEOUT)?;
    let raw = execute_script(webview, ACTIVITIES_JS)?;
    let value = decode_script_json(&raw)?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        bail!("页面脚本错误: {error}");
    }
    serde_json::from_value(value).context("解析近期活动数据失败")
}

fn run_scraper_inner(user_data_dir: &Path) -> BaikeDaily {
    let mut output = BaikeDaily::default();
    match setup_webview(user_data_dir) {
        Ok((hwnd, webview)) => {
            match scrape_materials(&webview) {
                Ok(materials) => {
                    output.date = materials.date;
                    output.birthday = materials.birthday;
                    output.groups = materials.groups;
                }
                Err(error) => output.materials_error = Some(error.to_string()),
            }
            match scrape_activities(&webview) {
                Ok(activities) => output.activities = activities,
                Err(error) => output.activities_error = Some(error.to_string()),
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            pump_messages();
        }
        Err(error) => {
            let message = error.to_string();
            output.materials_error = Some(message.clone());
            output.activities_error = Some(message);
        }
    }
    output
}

fn run_scraper(user_data_dir: &Path) -> BaikeDaily {
    unsafe {
        let _ = CoInitializeEx(
            Some(std::ptr::null_mut()),
            COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
        );
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_scraper_inner(user_data_dir)
    }));
    unsafe {
        CoUninitialize();
    }
    match result {
        Ok(value) => value,
        Err(_) => BaikeDaily {
            materials_error: Some("抓取页面时发生内部错误".to_owned()),
            activities_error: Some("抓取页面时发生内部错误".to_owned()),
            ..Default::default()
        },
    }
}

/// 在独立 STA 线程中抓取百科的今日素材/生日与近期活动。
pub fn fetch_daily(user_data_dir: &Path) -> BaikeDaily {
    let dir = user_data_dir.to_path_buf();
    match std::thread::Builder::new()
        .name("citlali-baike-scraper".to_owned())
        .spawn(move || run_scraper(&dir))
    {
        Ok(handle) => handle.join().unwrap_or_else(|_| BaikeDaily {
            materials_error: Some("抓取页面时发生内部错误".to_owned()),
            activities_error: Some("抓取页面时发生内部错误".to_owned()),
            ..Default::default()
        }),
        Err(error) => BaikeDaily {
            materials_error: Some(format!("启动抓取线程失败: {error}")),
            activities_error: Some(format!("启动抓取线程失败: {error}")),
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATERIALS_HTML: &str = r#"<!doctype html><html><body>
        <div class="channel__calendar">
            <div class="calendar__today-date">12月29日 星期二</div>
            <div class="calendar__today-event-birthday">
                <span class="calendar__today-name">今天是甘雨的生日哦~</span>
                <img src="https://example.com/ganyu.png">
            </div>
            <div class="cal-pc__row">
                <div class="cal-pc__col">天赋培养素材</div>
                <div class="cal-pc__item">
                    <span class="cal-pc__name">「勤劳」的指引</span>
                    <img class="cal-pc__img" data-src="https://example.com/item.png">
                    <div class="cal-material-popover">
                        <div class="way__content--title">忘却之峡</div>
                        <div class="cal-material-popover__item"><img src="https://example.com/mat.png"></div>
                    </div>
                </div>
            </div>
        </div>
    </body></html>"#;

    const ACTIVITIES_HTML: &str = r#"<!doctype html><html><body>
        <ul class="hit-card-list">
            <li>
                <div class="item__left" data-src="https://example.com/act.png"></div>
                <h5>活动一</h5>
                <p>活动副标题</p>
                <span class="count-down">剩余 3 天</span>
            </li>
        </ul>
    </body></html>"#;

    fn navigate_to_html(webview: &ICoreWebView2, html: &str) -> Result<()> {
        let html_w = wide(html);
        unsafe { webview.NavigateToString(PCWSTR(html_w.as_ptr())) }
            .map_err(|error| anyhow!("加载测试页面失败: {error:?}"))
    }

    #[test]
    fn daily_cache_is_scoped_to_same_day() {
        let dir = std::env::temp_dir().join(format!(
            "citlali-baike-cache-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let daily = BaikeDaily {
            date: "1月2日 星期六".to_owned(),
            groups: vec![MaterialGroup {
                category: "天赋培养素材".to_owned(),
                items: vec![MaterialItem {
                    name: "达妮卡".to_owned(),
                    icon: "https://example.com/a.png".to_owned(),
                    domain: "荒坠的圣迹".to_owned(),
                    materials: vec![],
                }],
            }],
            activities: vec![ActivityItem {
                title: "活动一".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        };
        save_cached_daily(&dir, "2027-01-02", &daily).unwrap();
        let loaded = load_cached_daily(&dir, "2027-01-02").unwrap();
        assert_eq!(loaded.date, "1月2日 星期六");
        assert_eq!(loaded.groups[0].items[0].name, "达妮卡");
        assert_eq!(loaded.activities[0].title, "活动一");
        assert!(load_cached_daily(&dir, "2027-01-03").is_none());

        // 抓取失败不会覆盖当天已有缓存
        let failed = BaikeDaily {
            materials_error: Some("timeout".to_owned()),
            ..Default::default()
        };
        save_cached_daily(&dir, "2027-01-02", &failed).unwrap();
        assert!(load_cached_daily(&dir, "2027-01-02").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scrapes_local_pages_with_hidden_webview() -> Result<()> {
        let dir = std::env::temp_dir().join("citlali-baike-test-webview");
        let thread_dir = dir.clone();
        let outcome = std::thread::spawn(move || -> Result<()> {
            unsafe {
                let _ = CoInitializeEx(
                    Some(std::ptr::null_mut()),
                    COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
                );
            }
            let result = (|| -> Result<()> {
                let (hwnd, webview) = setup_webview(&thread_dir)?;

                navigate_to_html(&webview, MATERIALS_HTML)?;
                wait_for_selector(&webview, ".channel__calendar", Duration::from_secs(10))?;
                let raw = execute_script(&webview, MATERIALS_JS)?;
                let value = decode_script_json(&raw)?;
                let materials: MaterialsResult = serde_json::from_value(value)?;
                assert_eq!(materials.date, "12月29日 星期二");
                assert_eq!(
                    materials.birthday.as_ref().map(|b| b.name.as_str()),
                    Some("甘雨")
                );
                assert_eq!(materials.groups.len(), 1);
                assert_eq!(materials.groups[0].category, "天赋培养素材");
                assert_eq!(materials.groups[0].items[0].name, "「勤劳」的指引");
                assert_eq!(materials.groups[0].items[0].domain, "忘却之峡");
                assert_eq!(materials.groups[0].items[0].materials.len(), 1);

                navigate_to_html(&webview, ACTIVITIES_HTML)?;
                wait_for_selector(&webview, ".hit-card-list", Duration::from_secs(10))?;
                let raw = execute_script(&webview, ACTIVITIES_JS)?;
                let value = decode_script_json(&raw)?;
                let activities: Vec<ActivityItem> = serde_json::from_value(value)?;
                assert_eq!(activities.len(), 1);
                assert_eq!(activities[0].title, "活动一");
                assert_eq!(activities[0].subtitle, "活动副标题");
                assert_eq!(activities[0].time, "剩余 3 天");
                assert_eq!(activities[0].img, "https://example.com/act.png");

                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                pump_messages();
                Ok(())
            })();
            unsafe {
                CoUninitialize();
            }
            result
        })
        .join()
        .map_err(|_| anyhow!("测试线程异常退出"))?;
        let _ = std::fs::remove_dir_all(&dir);
        outcome
    }
}
