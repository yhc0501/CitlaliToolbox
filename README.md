# 茜特拉莉工具箱

面向《原神》玩家的 Windows 桌面工具箱：把**启动游戏、游戏增强、祈愿记录、米游社签到**集中在一个界面里，开箱即用。

> 支持 Windows 10 / 11 x64。游戏增强与内置插件当前仅支持游戏 **7.3** 版本。

<img width="1182" height="781" alt="image" src="https://github.com/user-attachments/assets/1d600441-44df-48cb-b873-671ae17e0461" />
<img width="1182" height="781" alt="image" src="https://github.com/user-attachments/assets/08486552-53d2-4e3a-98ab-7ae812903bef" />
<img width="1182" height="781" alt="image" src="https://github.com/user-attachments/assets/386b0988-4018-4389-8cb5-00dc78895ea8" />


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
  - 
### 祈愿记录

- **米游社账号**：程序内扫码登录或手动粘贴 Cookie，支持多账号和角色切换。
- **米游社签到**：
  - 查看今日签到状态、本月累计、漏签天数与今日奖励，支持手动立即签到。
  - 默认在打开程序时为已登录账号的全部国服角色自动签到，同一天不会重复请求；可在设置中关闭。
- **记录刷新**：
  - 从游戏内祈愿历史缓存刷新。
  - 手动粘贴祈愿历史页面链接刷新。
  - 使用米游社账号直接刷新（国服）。
- **导入 / 导出**：支持 UIGF 导入与导出，兼容旧版胡桃工具箱的 `Userdata.db`。
- **统计**：总览、历史卡池、物品统计、保底 / UP / 平均抽数等。

### 设置

- 深色 / 浅色主题切换。
- 数据目录查看与修改。
- 管理员权限状态与“以管理员权限重启”。
- 米游社自动签到开关。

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
- **第三方插件**：自动拾取与显示全队技能 CD 来自芙芙启动器插件生态，由第三方作者提供，使用风险请自行评估。
- **国际服限制**：当前米游社登录、签到与账号刷新主要支持国服；国际服角色暂不支持米游社签到。
- **数据安全**：米游社登录凭据保存在本机配置文件中，不会上传到除米哈游官方接口以外的服务器。

## 数据位置

| 内容 | 位置 |
| --- | --- |
| 程序配置 | `%LOCALAPPDATA%\CitlaliToolbox\rust-config.json` |
| 默认数据目录 | 若 `文档\CitlaliToolbox` 存在则使用它，否则 `%LOCALAPPDATA%\CitlaliToolbox`（可在设置中修改） |
| 祈愿数据库 | `{数据目录}\Userdata.db` |
| 注入组件与插件 | `{数据目录}\Repository\Snap.ContentDelivery\` |
| 游戏配置备份 | `{数据目录}\ServerCache\config_cn.ini` / `config_oversea.ini` |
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

**旧版胡桃工具箱的数据能继续用吗？**
将旧版的 `Userdata.db` 放在当前数据目录即可继续使用祈愿记录，程序会直接读取。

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
ISCC.exe installer.iss
# 产物：dist\CitlaliToolbox-<版本>-Setup.exe
```

> 程序使用自定义应用清单（DPI、兼容性与 `asInvoker`），启动时会自动请求管理员权限。
> GPUI 会向可执行文件写入自己的清单，因此构建后需要通过 `tools/build.sh` 或 `tools/patch-manifest.ps1` 覆盖为项目清单。

### 项目结构

```text
assets/                  运行时资源（第三方注入组件、插件、元数据、图标、应用清单）
src/
  main.rs                应用入口与窗口初始化
  ui.rs                  GPUI 界面（启动游戏 / 祈愿记录 / 设置）
  config.rs              本地配置模型与读写
  paths.rs               数据目录与运行时资源投递
  assets.rs              内置资源
  hoyolab.rs             米游社登录、角色、签到、祈愿凭据
  win/
    game.rs              游戏定位、启动编排、注入与进程监控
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

- 注入组件与游戏增强基础方案来自 [Snap.Hutao.Remastered](https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered)（MIT），祈愿元数据来自 Snap.Metadata。
- **自动拾取插件**：作者“花生”，来自芙芙启动器插件商店，仓库仅收录原样二进制。
- **显示全队技能 CD 插件**：作者风间千雪 / FufuLauncher Dev Team，AGPL-3.0，源码见 [Skill-CD-Display-Plugin-for-FufuLauncher](https://github.com/ChiyukiKazama/Skill-CD-Display-Plugin-for-FufuLauncher)。
- 界面基于 [GPUI](https://gpui.rs/) 与 gpui-kit / gpui-component。

## License

本项目代码采用 MIT License，详见 [LICENSE](LICENSE)。第三方组件与插件遵循其各自许可证。
