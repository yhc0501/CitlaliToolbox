# 茜特菈莉工具箱

面向《原神》玩家的 Windows 桌面工具箱：把**启动游戏、游戏增强、祈愿记录、米游社签到**集中在一个界面里，开箱即用。

> 支持 Windows 10 / 11 x64。游戏增强与内置插件当前仅支持游戏 **7.3** 版本。

## 软件内截图

<img width="1280" height="760" alt="主页：官方启动器风格轮播背景" src="docs/screenshots/home.png" />
<img width="1280" height="760" alt="启动游戏：区服切换与启动选项" src="docs/screenshots/launch.png" />
<img width="1280" height="760" alt="插件与增强：游戏增强设置" src="docs/screenshots/enhance.png" />
<img width="1280" height="760" alt="设置：自定义主题色与页面背景" src="docs/screenshots/settings.png" />


## 主要功能

### 启动游戏

- 自动查找游戏，也可以手动选择 `YuanShen.exe` 或 `GenshinImpact.exe`。
- **区服切换**：支持国服官方、B 站、国际服官方 / Epic / Google 等方案，启动时自动写入游戏 `config.ini`；国服与国际服之间切换会自动从官方清单下载差异文件并转换游戏资源。
- **启动选项**：全屏 / 无边框 / 独占全屏、分辨率、显示器、平台类型、触摸屏等 Unity 启动参数。
- **联动启动**：
  - 同时启动 BetterGI（支持自定义路径，留空时通过 `bettergi://start` 启动）。
  - 高级启动程序与延时启动列表。
- **米游社账号登录游戏**：登录米游社账号并选择角色后，启动游戏时自动登录，无需每次手动输入账号密码。
- **游戏增强**：
  - 目标帧率、后台帧率、开队进度条、任务横幅等。
  - 合成台快捷键与圣遗物锁定快捷键（在圣遗物详情界面快速锁定 / 解锁）。
### 游戏更新与预下载

- 启动工具箱时在后台向官方接口检查当前区服的正式版本与预下载版本；主页右上角下载图标、「启动游戏」页的「检查游戏更新」按钮也可手动检查。
- 有正式版更新或预下载时，主页左侧会显示「游戏更新」卡片：
  - **更新游戏**：按官方清单对比本地版本，只下载有变化的区块并合并到游戏目录，完成后回写 `config.ini` 的 `game_version`。执行前需关闭游戏。
  - **预下载**：只把需要的区块写入 `{游戏目录}\chunk\` 缓存，不影响当前游戏；缓存齐全后可在卡片上一键「合并预下载」提前安装。提前合并可能导致暂时无法进入游戏，合并同样需要关闭游戏。

### 插件系统

内置插件的界面与配置由插件清单声明，工具箱只做通用渲染与下发：

- 内置兜底清单位于 `assets/plugins/*.json`（`island`、`autopickup`、`displaycd`），声明插件的名称、作者、分组和配置项（`bool` / `number` / `text` / `enum` / `hotkey`，支持 `min` / `max` / `step` / `visible_when`）。
- 实际生效的清单在启动时从 `{数据目录}/plugins/<id>/plugin.json` 读取并覆盖内置兜底；这些清单随插件发布包提供（`plugin.json` / `plugins.json`），由插件更新器一并下载。插件新增设置项只需发布新的插件版本，无需发工具箱版本。
- 启用状态与配置值按 `plugins.<id>.enabled / values` 保存在本地配置中，旧版 `launch` 中的插件字段会在首次启动时自动迁移。
- 游戏增强类插件（`island` / `autopickup`）的配置写入 `island-config.json`，共享内存只保留控制块与配置修订号，插件按修订号热加载；第三方 INI 插件（`displaycd`）由清单里的段映射生成 `config.ini`。
- 「插件与增强」页面会检查 [CitlaliIsland Releases](https://github.com/yhc0501/CitlaliIsland/releases) 并展示插件版本更新，可一键下载最新 DLL 与插件清单到数据目录，重启工具箱后使用新清单渲染设置项，下次启动游戏时优先使用新 DLL（版本与当前游戏不兼容时仍回退内置版本）。

### 祈愿记录

- **米游社账号**：程序内扫码登录或手动粘贴 Cookie，支持多账号和角色切换。
- **米游社签到**：
  - 查看今日签到状态、本月累计、漏签天数与今日奖励，支持手动立即签到。
  - 默认在打开程序时为已登录账号的全部国服角色自动签到，同一天不会重复请求；可在设置中关闭。
- **记录刷新**：
  - 从游戏内祈愿历史缓存刷新。
  - 手动粘贴祈愿历史页面链接刷新。
  - 使用米游社账号直接刷新（国服）。
- **导入 / 导出**：支持 UIGF 导入与导出，并可读取现有的 `Userdata.db` 数据库。
- **统计**：总览按卡池卡片展示评级、垫抽、五星 / 四星平均与出金记录（内置四星 / 五星角色与武器头像），可在卡片右上角切换为横向柱状图（支持同时展示四星、超非 / 歪标记）；另有历史卡池、物品统计与全部记录页签。

### 米游社

- **账号管理**：米游社账号登录、切换账号、选择角色与退出账号统一集中在「米游社 → 账号管理」。启动游戏、祈愿记录、实时便笺以及米游社其它页签只展示当前账号摘要，点击「管理账号与角色」或其他账号管理入口时，会在当前页面弹出与「账号管理」页内容一致的弹窗，不再跳转到其它页面。
- **社区签到**：查询并完成米游社原神板块每日社区签到，获取米游币；需要包含 SToken 的米游社扫码登录账号，触发安全验证时请在米游社 App 内完成验证。旧版本扫码登录的账号使用的是游戏渠道凭据，无法用于社区签到，更新后请在「米游社 → 账号管理」重新扫码登录一次。
- **自动社区签到**：默认在打开程序或登录账号后，为全部已扫码登录且包含 SToken 的国服账号自动完成社区签到，同一天不会重复请求；可在「设置 → 米游社签到」中关闭。
- **兑换中心**：浏览米游币商城商品，支持分区筛选、分页、商品详情与限兑状态展示；登录国服米游社账号后可选择绑定角色或收货地址并立即兑换，提交前会显示二次确认。
- **到点自动兑换计划**：可为未开售、已售罄或等待下一批次的商品添加自动兑换计划。程序会在开售前 25 秒自动预检商品与兑换目标，并在计划时间（北京时间）自动提交；需要保持程序运行。计划持久化保存，启动时会恢复未执行的计划；若提交过程中程序退出，计划会标为「结果待确认」，需先核对官方兑换记录后再处理。
- 首次使用社区签到或兑换中心时会自动注册并缓存米游社设备指纹（`miyoushe_device`），无需手动配置。

### 设置

- 深色 / 浅色主题切换。
- 自定义主题色：由所选颜色生成由深到浅的全局配色，同步应用到按钮、选中态、卡片、侧边栏、边框与背景等界面元素。
- 自定义页面背景：为主页之外的页面选择背景图，并调节遮罩强度；主页轮播背景不受影响。
- 数据目录查看与修改。
- 管理员权限状态与“以管理员权限重启”。
- 米游社自动签到开关。
- 自动检测 GitHub 上的最新版本，发现新版本时可一键自动下载安装并实时显示下载进度。

## 安装

1. 从发布页面下载安装程序 `CitlaliToolbox-<版本>-Setup.exe`，运行并按向导完成安装。
2. 程序启动时需要管理员权限，用于启动游戏与注入增强功能：
   - 正常启动会自动弹出权限请求；如果取消，可在「设置 → 运行权限」中点击「以管理员权限重启」。
3. 安装时可以选择创建桌面快捷方式和开始菜单快捷方式。

> 也可以从源码自行构建，见[构建说明](#构建说明)。

## 使用提示

### 第一次使用

1. 首次启动会尝试从游戏日志自动定位游戏路径；如果失败，在「启动游戏」点击「选择游戏」，选择 `YuanShen.exe` 或 `GenshinImpact.exe`。
2. 需要增强功能时，在「启动游戏 → 游戏增强」打开「启用游戏增强」；只使用插件时也可以单独打开插件开关，无需开启游戏增强总开关。
3. 在「祈愿记录 → 米游社账号」使用米游社 App 扫码登录（或粘贴包含 `stoken`、`stuid`、`mid` 的 Cookie）。登录后选择角色，即可：
   - 刷新祈愿记录；
   - 查看 / 手动签到；
   - 在启动游戏时使用该账号自动登录。
4. 如果祈愿记录刷新提示链接失效，请回到游戏内打开一次「祈愿历史记录」页面后重新刷新。

### 切换国服 / 国际服

在「启动游戏 → 区服切换」选择目标区服后点击启动即可。若当前游戏是国服而目标为国际服（或反过来），程序会自动：

1. 获取两服的官方资源清单并对比差异；
2. 下载差异资源（首次约 500～600 MB，请保持网络畅通）；
3. 备份旧文件并转换游戏目录（`YuanShen.exe / YuanShen_Data` 与 `GenshinImpact.exe / GenshinImpact_Data` 之间切换）。

转换过程中请不要关闭程序或启动游戏。切换回原区服时会复用本地备份，无需重复下载。请确保游戏目录所在磁盘和系统盘有足够剩余空间。

### 注意事项

- **游戏版本**：游戏增强、自动拾取与技能 CD 插件仅适配游戏 7.3；游戏更新后可能失效，关闭对应开关即可。
- **第三方插件**：显示全队技能 CD 来自芙芙启动器插件生态，由第三方作者提供，使用风险请自行评估；自动拾取已内置实现。
- **国际服限制**：当前米游社登录、签到与账号刷新主要支持国服；国际服角色暂不支持米游社签到。
- **数据安全**：米游社登录凭据保存在本机配置文件中，不会上传到除米哈游官方接口以外的服务器。

## 数据位置

| 内容 | 位置 |
| --- | --- |
| 程序配置 | `%LOCALAPPDATA%\CitlaliToolbox\rust-config.json` |
| 默认数据目录 | 若 `文档\CitlaliToolbox` 存在则使用它，否则 `%LOCALAPPDATA%\CitlaliToolbox`（可在设置中修改） |
| 祈愿数据库 | `{数据目录}\Userdata.db` |
| 注入组件与插件 | `{数据目录}\Repository\Snap.ContentDelivery\` |
| 游戏增强配置（JSON） | `{数据目录}\Repository\Snap.ContentDelivery\island-config.json` |
| 已更新的插件 DLL | `{数据目录}\plugins\island\` |
| 插件自带清单（覆盖内置兜底） | `{数据目录}\plugins\<插件ID>\plugin.json` |
| 游戏配置备份 | `{数据目录}\ServerCache\config_cn.ini` / `config_oversea.ini` |
| 游戏更新缓存与预下载状态 | `{游戏目录}\chunk\` / `{数据目录}\GameUpdate\preview.json` |
| 区服切换缓存 | `{数据目录}\ServerCache\Oversea\` / `Chinese\` / `Chunks\` |
| 技能 CD 插件日志 | `{数据目录}\Repository\Snap.ContentDelivery\DisplayCD\DisplayCD.log` |

## 常见问题

**为什么启动时会弹出管理员权限？**
启动游戏和注入增强功能需要管理员权限。程序会自动申请提权；如果取消了，可以在设置页手动点击「以管理员权限重启」。

**为什么增强功能 / 插件没有生效？**
请确认：
1. 已以管理员权限运行；
2. 游戏版本与内置支持的版本（当前为 7.3）一致；
3. 已在「游戏增强」中打开对应开关；
4. 技能 CD 插件可查看 `DisplayCD.log` 中的初始化信息。

**米游社签到提示需要风险验证怎么办？**
这是米游社的风控策略，请按提示在米游社 App / 米游社内完成手动签到。

**祈愿记录刷新失败？**
通常是因为游戏内记录链接过期，重新打开一次游戏内「祈愿历史记录」页面即可；也可以使用米游社账号刷新或 UIGF 文件导入。

**已有的 `Userdata.db` 数据能继续用吗？**
将已有的 `Userdata.db` 放在当前数据目录即可继续使用祈愿记录，程序会直接读取。

## 构建说明

### 环境要求

- Windows 10 / 11 x64
- Rust stable（MSVC 工具链）
- Visual Studio Build Tools（C++ 桌面开发组件）
- Windows 10 / 11 SDK（Release 构建需要 `fxc.exe`）
- 可选：Inno Setup 6（生成安装程序）

### 构建步骤

在已配置好 MSVC 环境的终端（例如 “x64 Native Tools Command Prompt for VS”）中执行：

```bash
# Debug 构建并写入应用清单
bash tools/build.sh debug

# Release 构建（需要设置 GPUI_FXC_PATH 指向 Windows SDK 的 fxc.exe）
bash tools/build.sh release
# 等价于：
# cargo build --release
# powershell -ExecutionPolicy Bypass -File tools/patch-manifest.ps1 -Exe target/release/CitlaliToolbox.exe
```

打包安装程序（需要 Inno Setup 6）：

```bash
powershell -ExecutionPolicy Bypass -File tools/build-installer.ps1
# 产物：dist\CitlaliToolbox-<版本>-Setup.exe
```

> 版本号统一只在 `Cargo.toml` 的 `package.version` 中修改：
> 应用清单版本由 `tools/patch-manifest.ps1` 自动注入，安装包版本由 `tools/build-installer.ps1` 读取并传入；`Cargo.lock` 会在 `cargo build` 时自动更新。
>
> 程序使用自定义应用清单（DPI、兼容性与 `asInvoker`），启动时会自动请求管理员权限。
> GPUI 会向可执行文件写入自己的清单，因此构建后需要通过 `tools/build.sh` 或 `tools/patch-manifest.ps1` 覆盖为项目清单。

### 项目结构

```text
assets/                  运行时资源（辅助程序、插件、元数据、图标、应用清单）
src/
  main.rs                应用入口与窗口初始化
  ui/                    GPUI 界面：壳层 + 启动 / 祈愿 / 账号 / 签到 / 设置模块
  config.rs              本地配置模型与读写
  paths.rs               数据目录与运行时资源投递
  assets.rs              内置资源
  hoyolab.rs             米游社登录、角色、签到、祈愿凭据
  win/
    game.rs              游戏定位、启动编排、注入与进程监控
    game_update.rs       游戏版本检查、预下载与差量更新
    helper.rs            启动辅助程序通信协议
    island.rs            游戏增强共享内存布局
    system.rs            Win32 封装
  gacha/                 祈愿数据库、API、统计、UIGF 导入导出
helper/CitlaliHelper/    提权启动与 DLL 注入辅助程序（独立 Rust crate）
tools/                   构建与清单修补脚本
installer.iss            Inno Setup 安装脚本
```

`assets/content_delivery/` 中存放程序运行必需的辅助程序与插件，构建时会内嵌到可执行文件中；其中 `CitlaliHelper.exe` 由 `helper/CitlaliHelper` 构建，`tools/build.sh` 会自动同步最新产物。

## 测试

```bash
cargo test
```

包含元数据解密、UIGF 导入导出往返、祈愿统计保底计算、配置生成等测试。

## 致谢与第三方声明

- **显示全队技能 CD 插件**：作者风间千雪 / FufuLauncher Dev Team，AGPL-3.0，源码见 [Skill-CD-Display-Plugin-for-FufuLauncher](https://github.com/ChiyukiKazama/Skill-CD-Display-Plugin-for-FufuLauncher)。
- 界面基于 [GPUI](https://gpui.rs/) 与 gpui-kit / gpui-component。

## License

本项目代码采用 MIT License，详见 [LICENSE](LICENSE)。第三方组件与插件遵循其各自许可证。
