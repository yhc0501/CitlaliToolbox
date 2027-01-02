; 茜特拉莉工具箱 · Rust + GPUI 版 Inno Setup 脚本
; 使用方法（先执行 cargo build --release）:
;   powershell -ExecutionPolicy Bypass -File tools/build-installer.ps1

#define MyAppName "茜特拉莉工具箱"
#define MyAppShortName "CitlaliToolbox"
; 版本号统一从 Cargo.toml 读取，不要在此手动修改
#ifndef MyAppVersion
  #error "MyAppVersion is not defined. Use tools/build-installer.ps1 or pass /DMyAppVersion=<Cargo.toml version>"
#endif
#define MyAppPublisher "Citlali Toolbox"
#define MyAppExeName "CitlaliToolbox.exe"
#define MyAppIconName "CitlaliToolbox.ico"

[Setup]
AppId={{9F2C5B71-6C1E-4C33-9D0A-7E2B4C8A1F55}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppShortName}
DefaultGroupName={#MyAppName}
; 更新时自动沿用上次安装目录并跳过目录选择页；首次安装才显示目录选择页
UsePreviousAppDir=yes
DisableDirPage=auto
; 不弹出「文件夹已存在」确认框，直接覆盖安装
DirExistsWarning=no
UsePreviousGroup=no
AllowNoIcons=yes
OutputDir=dist
OutputBaseFilename=CitlaliToolbox-{#MyAppVersion}-Setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=assets\icons\CitlaliToolbox.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce
Name: "startmenuicon"; Description: "{cm:CreateStartMenuIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[CustomMessages]
CreateStartMenuIcon=Create a Start Menu shortcut(&S)
chinesesimplified.CreateStartMenuIcon=创建开始菜单快捷方式(&S)

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\icons\{#MyAppIconName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppIconName}"; Tasks: startmenuicon
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppIconName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent runascurrentuser
