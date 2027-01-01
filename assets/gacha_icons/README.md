# 祈愿物品头像

本目录包含 `assets/metadata/genshin_metadata.json` 中全部四星 / 五星角色与武器（共 346 个，含埃洛伊 `UI_AvatarIcon_Aloy`）的头像，供祈愿总览的卡片网格与柱状图使用。

- 来源：Enka.Network 公开资源 `https://enka.network/ui/<icon>.png`（`<icon>` 即元数据中的 `icon` 字段，例如 `UI_AvatarIcon_Ayaka`）。
- 处理：统一缩放为 96×96 透明 PNG，保留原始比例与 alpha 通道。
- 映射：`src/ui/gacha/icon_data.rs` 由本目录文件生成，通过 `include_bytes!` 打包进程序；缺失图标会自动回退为名称字标瓦片。
- 新增元数据物品时：下载对应 PNG 到本目录并重新生成 `icon_data.rs` 的 `match` 分支即可。
