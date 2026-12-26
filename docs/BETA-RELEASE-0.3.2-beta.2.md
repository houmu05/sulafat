# Sulafat / 天琴 0.3.2-beta.2 — 多平台原生测试版验证记录

- 发行标签：`v0.3.2-beta.2`
- 应用版本：`0.3.2`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-25（Asia/Shanghai），GitHub Release “Sulafat 0.3.2-beta.2 (multi-platform beta)”（prerelease）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.3.2-beta.2>
- 上一份 0.3.2-beta.1 记录：[BETA-RELEASE-0.3.2-beta.1.md](BETA-RELEASE-0.3.2-beta.1.md)

## 1. 相对 0.3.2-beta.1 的新增

- **响应式布局与窄屏修复**：桌面窗口 `min_width` 1360 → 900、`min_height` 640；`[layouts]` 为 `compact_below = 900`、`medium_below = 1360`，900–1359 宽度使用 80 px 图标导航栏的 `medium_shell` 并可用 `queue_sheet`，expanded ≥1360 沿用侧栏。曲目表头/行按 `window.expanded` 切换固定列与两行窄屏内容，去掉 300 宽硬编码；迷你播放条去掉“上一首”并改为弹性标题；设置总览 `Grid(min_width: 280)`，账户、Cookie 输入、共享存储权限、插件目录/总开关、关于更新行在 compact 堆叠；授权弹窗收窄到 420 且联网开关行改纵向。
- **正在播放与底栏**：expanded 正在播放改为左侧 280 宽可滚动信息列 + 右侧弹性歌词列（打开队列后仍可容纳），新增 medium 单列布局；底栏左右各 200 宽、中间控制列弹性，进度条随窗口变长。
- **曲目交互**：曲目行增加正在播放图标与 accent 高亮、收藏按钮、`ellipsis` 菜单（加入播放队列、加入歌单…，歌单选择通过弹窗完成）；后端新增 `add_to_queue`、`add_track_to_playlist`、`reorder_queue`、`reorder_playlist`；歌单删除改为 `Alert` 二次确认；搜索框、音乐文件夹输入与 Lua 控制台去掉 `submit: clear`，回车后保留输入。
- **拖拽排序**：队列抽屉、队列底板与歌单曲目改用 `Reorderable(move_buttons: false)`，移除行内上移/下移按钮。
- **歌词跟随与点击跳转**：后端返回全量歌词并写 `LyricLine.progress` / `Snapshot.current_lyric_id` / `lyric_scroll_tick`；正在播放页歌词随当前行 `ScrollView(scroll_to:)` 滚动，点击歌词行调用 `seek(progress)`。
- **图标与文案**：顺序播放图标改 `line.3.horizontal` 与队列图标区分；歌单列表图标块补上图标、移除首页底部空“原生测试版”卡片；中文眉题改为中文，界面与后端状态文案移除“Lua 网关”“LILT_DATA_DIR”“128 kbps”等开发者用语。
- **延续上一版**：Lua 插件管理/网络授权/Lua 控制台、在线音质选择、关于页检查更新、插件独立仓库与 GPL-3.0-or-later 均保留。

## 2. 自动化与构建

- 本地：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **72 passed / 2 ignored**（backend 13、lua 50、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`bern build --target windows --release` 通过（EXIT=0，产物 `lilt/target/bern/windows/Lilt/lilt.exe`）。
- CI「Multi-platform beta packages」run **51792379697**（tag `v0.3.2-beta.2`）**success**：prepare、windows-x64、linux x86_64/arm64、android、release 全部成功；含 Rust 单测、`bern check`、三平台打包、Windows staged CLI `--help` 冒烟、Android `libc++_shared.so` DT_NEEDED 闭包检查与 APK release 签名指纹校验。

## 3. 发行产物（19 个资产）

| 文件 | 大小（字节） |
| --- | --- |
| Sulafat-0.3.2-beta.2-windows-x64.zip | 6,274,632 |
| Sulafat-0.3.2-beta.2-windows-x64-setup.exe | 4,799,488 |
| Sulafat-0.3.2-beta.2-android-arm64.apk | 10,538,505 |
| Sulafat-0.3.2-beta.2-linux-x86_64.tar.gz / .deb / .flatpak | 6,084,567 / 4,925,934 / 4,370,504 |
| Sulafat-0.3.2-beta.2-linux-arm64.tar.gz / .deb / .flatpak | 5,709,105 / 4,638,932 / 3,877,664 |

每个文件另附 `.sha256`，另有汇总 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- **Windows/Android 原生界面未在本轮点击或实拍验收**：响应式布局、窄屏设置行、曲目行高亮/菜单、歌单选择弹窗、删除确认、歌词跟随/点击跳转、Reorderable 拖拽与 420 授权弹窗只通过 `bern check`、单测和 Windows release 构建；需在应用内实际点击确认。
- **隔离 GUI 冒烟本轮未启动成功**：本地尝试以隔离数据目录启动构建产物时 CLI 未读到引擎状态，因此新增后端命令仅由单元测试/编译与生成的 CLI 帮助验证，未做进程内端到端冒烟。
- **Android 竖屏 compact/medium 布局**仍只通过编译校验，未在真机实拍；release 签名指纹与 `libc++_shared.so` 闭包由 CI 校验。
- **在线网络仅 Windows**：Lua `host.http` 仍只有 Windows WinHTTP 实现；Linux/Android 可扫描播放本地音乐，但在线网易云不可用。
- **网易云插件独立仓库**：`sulafat.netease` 位于 <https://github.com/houmu05/sulafat-plugins>；未验证真实 VIP/SVIP 音质提升与完整联网操作。
- Windows `setup.exe` 未做代码签名，SmartScreen 可能提示；本版为预发布测试版。
