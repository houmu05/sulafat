# Sulafat / 天琴 0.4.2-beta1 — 多平台原生测试版验证记录

- 发行标签：`v0.4.2-beta1`
- 应用版本：`0.4.2-beta1`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2027-01-01（Asia/Shanghai），GitHub Release “Sulafat 0.4.2-beta1 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta1>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.2-alpha.3 起，更改 ID）

### 新增功能

- `[FEAT-049]` Android SAF 根目录自动创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/` 分类目录；日志导出写入 `Logs/`，在线下载写入 `Sulafat Download/`，下载附带歌词与本地曲目在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（已有同名歌词跳过）；已有 SAF 音乐不移动，媒体库仍递归扫描所选根目录。
- `[FEAT-050]` 桌面端本地文件夹下载在保存音频后，把网关 `lyrics` 返回的非空 LRC 原子写入音频同目录同名的 `.lrc` 侧车文件（重名音频 `歌名 (2).flac` 对应 `歌名 (2).lrc`），写入失败只在下载提示追加警告；Android SAF 下载仍按 FEAT-049 导出到 `Lyrics/`。
- `[FEAT-051]` 大图封面改用原图：首页推荐拼图、专辑卡片、专辑详情与正在播放大封面使用 `effective_cover`/`cover_full`（原图缺失回退现有缩略图），小展示位（迷你条、紧凑顶栏、设置、艺术家、模糊背景）保留缩略图；在线曲目封面下载后生成 768px 缩略图供小图使用。
- `[FEAT-052]` 正在播放页艺术家行改为可点击链接并进入艺术家页；艺术家页聚合本地曲库与所有已启用的 search-capable Lua 网关在线作品（`search` 按名匹配 → `artistSongs`/`artistAlbums` 分页 → 在线专辑经 `albumSongs` 加载详情），在线歌曲复用 `play_online_track`，无本地作品的在线艺术家也可进入。
- `[FEAT-053]` 新增按 Lua 源分组展示的远程歌单同步：从已启用且声明 `playlists` 能力的网关分页拉取并缓存歌单/收藏夹，远程歌单详情经 `playlistSongs` 按需刷新曲目（5 分钟内复用缓存）并复用在线播放链路，失败或限流时保留上次缓存并显示错误；新增通用扩展能力 `favorites-as-playlists`，声明该能力的网关只通过 `playlists`/`playlistSongs` 提供收藏夹、不参与「我喜欢」同步或本地喜欢写回并清理旧在线喜欢缓存；`sulafat.bilibili` v0.1.1 声明该能力，默认收藏夹进入远程歌单分组并保留「默认收藏夹」原名。
- `[FEAT-054]` Android 紧凑端统一视觉与正在播放改版：全站共用画布与 `16`/`14` 圆角、1px 描边，迷你条与五等分标签栏合并为贴底播放台（无悬浮卡片/阴影，选中态为强调色胶囊）；手机页头收敛为“标题 + 一行摘要”，搜索分类改为强调色胶囊，专辑/艺术家改 2 列，单页结果隐藏翻页条，音乐库紧凑列表去掉表头；正在播放紧凑页回到统一画布，280dp 大封面下新增 4 行歌词预览（当前行 + 后 3 行），右上角 `…` 收纳封面/歌词、翻译、罗马音、歌曲信息，其中「翻译」「罗马音」仅在对应歌词轨道存在时出现；无歌词时只显示大封面与曲目信息；在线歌词解析新增 `romanization`/`romanLyric`/`romaji`/`rlyric` 轨道，新增持久化 `lyrics_hide_translation`/`lyrics_show_romanization` 与命令 `set_lyrics_translation`/`set_lyrics_romanization`；Android 构建期运行时补丁跳过 Bern 自动顶栏并追加 `surface.canvas` 等 palette 角色。

### 修复问题

- `[FIX-069]` Android 歌曲列表行长标题时红心大小不一致或被压缩 → 长按上下文菜单从播放按钮移到行外层 `Stack`，播放按钮恢复 `weight(1f)`，红心列与更多操作列保持固定宽度；`IconButton.fav` 补 `padding: 10`，24dp 红心在 44dp 列内正常渲染而不再被 Bern 默认 16dp 横向内边距挤小。
- `[FIX-070]` Android 已安装 `0.4.2-alpha.3`（或此前本地 `403` 签名构建）无法覆盖安装 `0.4.2-beta1`（提示降级） → Bern 0.7.1 的 `version_code()` 只取主/次/修订三段数字，忽略预发布后缀，导致官方 `0.4.2-alpha.3` 与 `0.4.2-beta1` APK 的 `versionCode` 均为 `402`；新增 `scripts/patch-android-version.py` 在 Gradle 读取 `build.gradle.kts` 前按 SemVer 预发布序重写 `versionCode`（`alpha=100+N`、`beta=200+N`、`rc=300+N`、其他预发布 `=500+N`、稳定 `=900`，基础值 `major*10_000_000 + minor*100_000 + patch*1_000`；`0.4.2-alpha.3=402103`、`0.4.2-beta1=402201`、`0.4.2-rc.1=402301`、`0.4.2=402900`、`0.4.3-alpha.1=403101`），由 `scripts/linux-cargo-wrapper.sh` 在 `bern package` 的 Android glue 编译时应用；Android CI 在 `bern package` 后 `--check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。

## 2. 自动化与本地验证

- 本版发布准备（2027-01-01）重跑：`cargo fmt --all --check` 通过；`cargo clippy --locked --offline --workspace -- -D warnings` 通过；离线 `cargo test --locked --offline --workspace` → **186 passed / 4 ignored**（audio 5、backend 115、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）；`cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0，仅上游 duplicate 告警）。
- 功能轮次已记录：双端 `bern check`（52 components / 3 windows）、Android 目标 `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`）通过；Windows release 构建、隔离实例及真实插件/夹具验证见各 FEAT/FIX 记录。
- 原生与真机验证记录：FEAT-051 与 FIX-069 用 release 签名本地 APK 在真机 `c51fcfa1` 实拍确认大图封面使用原图、歌曲行红心尺寸对齐与长按菜单；FEAT-052 在 Windows release 隔离实例加载真实 `sulafat.netease` 插件验证艺术家页本地/在线聚合；FEAT-053 用通用 Lua 夹具源验证远程歌单同步、分组与详情分页；FEAT-054 以 412dp 紧凑断点隔离实例实拍并 `ui inspect` 核对弹出层条件项；相关预览图均已获用户确认。
- 本次发布准备仅重跑上述 fmt/clippy/test/deny，**未重跑** `bern check`、Windows release 构建、本地打包与原生/真机测试；产物由 GitHub Actions 在 tag 推送后构建。
- FIX-070 追加验证：版本映射断言（`alpha.3=402103 < beta1=402201 < rc.1=402301 < stable=402900 < 0.4.3-alpha.1=403101`）、脚本幂等与 `--check` 负例、cargo wrapper 夹具集成、`bash -n` 与 Python 语法检查通过；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo deny --offline check` 通过。CI run #53077044947 全流程成功；下载的重建 APK 实测 `versionCode='402201'`、`versionName='0.4.2-beta1'`，`apksigner` 证书 SHA-256 与 release 证书一致，发布 APK SHA-256 `2434e1649e09390aa7f8eab209a921fe25232c4890ab2f2e825827c74d77f802`；**未在 Android 真机实测覆盖安装（设备未连接 adb）**。

## 3. CI 与发行产物

- 初版 tag `v0.4.2-beta1` 的 CI run #53070643462 已成功并发布全部产物；随后发现 Android 预发布版本共用 `versionCode=402`，FIX-070 修复并移动 tag 到修复提交重新触发「Multi-platform beta packages」工作流，最终 CI run #53077044947 全流程成功（prepare、Windows、Linux x86_64/arm64、Android、release），现有发布资产已由重建产物覆盖（Android `versionCode=402201`，APK SHA-256 `2434e1649e09390aa7f8eab209a921fe25232c4890ab2f2e825827c74d77f802`）。
- 预期资产：Windows x64 `Sulafat-0.4.2-beta1-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- `FEAT-054`：Android 紧凑端视觉、构建期顶栏补丁与 palette 角色只做 Windows 紧凑断点原生预览与编译验证，**未在 Android 真机/模拟器验证**；罗马音显示仅单测与解析验证，**未用真实在线插件验证**；未在 Linux 实测。
- `FEAT-052` / `FEAT-053`：艺术家页在线聚合与远程歌单同步**未用真实 `sulafat.netease`/`sulafat.bilibili` 已登录账号验证真实歌单同步、在线播放成功与登录态字幕**，未在 Android/Linux 实机验证；FEAT-053 的插件侧改动（`sulafat.bilibili` v0.1.1 的 `favorites-as-playlists`）已同步提交到插件仓库 `sulafat-plugins`（`39e68f0`），应用侧需使用该版本插件才能获得默认收藏夹归入远程歌单分组的完整行为。
- `FEAT-049` / `FEAT-050`：SAF 分类目录与 `.lrc` 侧车写入仅单测、编译与 `cargo check` 验证，**未构建 APK、未在 Android 真机验证目录创建/日志/歌词导出，未在真实联网下载中复测桌面 `.lrc` 落盘**。
- `FEAT-051`：原图封面在真机实测，但 Windows/Linux 大图只做单测与 `bern check`，未在 Linux 实测；`FIX-069` 真机验证基于本地签名构建，CI 产物待构建后确认。
- `FIX-070`：重建 APK 实测 `versionCode=402201`、release 签名指纹一致（CI run #53077044947），**未在 Android 真机实测覆盖安装（设备未连接 adb）**；初版已下载的 beta1 APK（`versionCode=402`）无法覆盖此前本地 `403` 构建，正式 `alpha.3` 与之同为 402（仅 `versionName` 不同），需重新下载重建后的 APK。
- 本次发布准备未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 beta 测试版。
