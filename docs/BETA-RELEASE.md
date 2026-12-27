# Sulafat / 天琴 0.4.1-alpha — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha`
- 应用版本：`0.4.1-alpha`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-27（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha>
- 上一份验收记录：[BETA-RELEASE-0.3.4-rc1.md](BETA-RELEASE-0.3.4-rc1.md)

## 1. 本轮变更（更改 ID）

### 新增功能

- `[FEAT-006]` **正在播放页歌曲信息弹层**：`Snapshot.current_source/current_quality/current_online`；`now_actions` 增加 `info.circle` 按钮打开 `now_song_info_modal`，默认关闭保留大封面。
- `[FEAT-007]` **播放页下载当前在线歌曲**：协议 `download_current()`、`Snapshot.download_note/download_busy`；仅 `lua_enabled && current_online && !download_busy` 可点，后台按所选音质下载到曲库 `Sulafat Downloads/`，重名去重并完成后重扫曲库。
- `[FEAT-008]` **播放页在线音质切换**：`now_quality_picker` 菜单胶囊选择器；`set_online_quality` 变化时重载当前在线曲并恢复进度/暂停状态。
- `[FEAT-009]` **本地与在线红心同步**：`Persist.online_favorites`/`local_online_links`、后台 `FavoriteSet`/`FavoritesSync`；在线红心调用插件 `setFavorite` 维护镜像，本地红心按链接或歌名+歌手+时长匹配同步，登录/加载插件后拉取 `favorites` 合并。
- `[FEAT-010]` **“我喜欢”合并页与来源详情**：本地/在线合并展示并去重；来源列只显示单个汇总标签（`本地`/`在线`/`双源`），点击或右键打开来源详情弹层查看具体来源。
- `[FEAT-011]` **逐词歌词与双语翻译**：解析插件 YRC `wordByWord`/`translation` 与本地增强 LRC `<mm:ss.xx>`，`LyricLine` 新增 `translation/lit/lit_path/lit_clock/lit_since`，通过 Bern `Text` 原生逐字高亮；当前行 34px、其他行 28px、译文 17px。
- `[FEAT-013]` **Lua 插件二维码登录**：设置→账户新增二维码登录主卡片与 Cookie 备用卡片；平台只调用通用插件接口 `qrKey/qrUrl/qrCheck`，按 `describe.providers[].auth` 声明显示登录方式；内置 QR Version 5-L 编码与 PNG 输出，后台轮询 801/802/803/800/8821 状态，登录成功自动刷新会话并同步在线喜欢。

### 修复问题

- `[FIX-011]` **正在播放页底部重复控制栏与歌词位置**：`NowPlaying` 隐藏 `player_bar`；compact 播放时隐藏底部 `tab_bar` 并增加返回按钮；expanded/medium 左右双栏、右侧歌词上移至顶部对齐；compact 封面 200px；`now_controls` 增加音量 Popover。
- `[FIX-012]` **音乐库布局、表格与列表/底栏交互**：顶部三行结构（标题操作 / 分类 Tabs / 状态统计与排序方式下拉）；表格单行省略与列间距统一；行单击/双击播放、右键上下文菜单、当前行强调色竖线与低透明度底色、收藏按钮悬停反馈；底部播放器左侧整块可点击进入正在播放页（悬停仅低透明度底色），中栏精简为上一首/播放/下一首/进度，右侧保留音量与播放队列入口。
- **平台接口化**：移除 NetEase 专用网关优先选择，改为 `gateway_supports_auth()`/`account_gateway_index()` 通用能力选择；平台只保留通用接口，具体平台实现由 Lua 插件完成。

## 2. 自动化与构建（本地验证）

- `cargo fmt --all --check` 通过。
- `cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **99 passed / 2 ignored**（backend 39、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 2、audio 3）。
- `cargo check --locked --offline -p lilt-ui` 通过。
- `bern check --target windows` 与 `--target android` 均 **35 components / 1 window**。
- `bern build --target windows --release` 通过，产物 `lilt/target/bern/windows/Lilt/lilt.exe` 与 CLI `lilt/target/bern/windows/bin/lilt.exe`。
- 预览图（HTML 静态渲染，非原生截图）：`vibe_images/sulafat-now-playing-preview-v3_1798339969852_8c39c14e.png`、`sulafat-lyrics-wordfill-preview_1798340302246_054dfb24.png`、`sulafat-favorites-layout-preview.png`、`sulafat-favorites-interactions-preview.png`、`sulafat-favorites-source-preview.png`、`sulafat-player-bar-preview-v3.png`、`sulafat-qr-login-preview.png`。

## 3. CI 与发行产物

- 已推送 tag `v0.4.1-alpha`（提交 `1b2763e`）触发「Multi-platform beta packages」工作流，CI run **52058161515**（结果待 CI 完成后补充）。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- **未做原生界面实拍/点击验证**：本机已有安装版实例占用单实例互斥锁；本轮 UI 改动通过了 `cargo check -p lilt-ui`、双端 `bern check` 与 Windows release 构建，预览为静态渲染图。
- **未真实联网验证**：真实账号登录后的本地/在线喜欢双向同步与 `setFavorite`/`favorites`、VIP/SVIP 音质切换、插件真实 YRC 歌词逐帧效果、二维码登录真实手机扫码与 `qrKey/qrUrl/qrCheck` 联网流程均未实测。
- **二维码识别**：QR 编码器为内置 Version 5-L 实现，仅由单测检查 PNG 尺寸/矩阵结构，尚未用真实手机扫码验证可读性。
- **Android / Linux**：仅通过 `bern check` 与 CI 构建，未做真机/桌面运行回归。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
