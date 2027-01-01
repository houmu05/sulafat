# AGENTS.md — Sulafat / 天琴 AI 协作者指南

> 本文件面向 AI 协作者，保存**当前工程实现、能力与边界、构建调试命令、测试口径与文档索引**。
> [`README.md`](README.md) 只保留给人类看的项目介绍与特点，不往里面写工程实现、测试边界或版本验证摘要。
> 任务清单写在 [`TODO.md`](TODO.md)；当前版本验收记录写在 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；早期逐轮记录、旧工作树说明与历史实测基线已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，**不用默认读取**。

## 0. 每轮更新记录与更改 ID 约定

- **每轮更新都必须在本文件顶部写一个 `## YYYY-MM-DD ...` 记录块，并在 `TODO.md` 同步。**
- 记录块必须分别列出**修复的问题**与**新增的功能**，每项带稳定更改 ID，格式固定：
  - 修复：`[FIX-NNN] 问题 → 修复内容（影响范围；验证口径）`
  - 新增功能：`[FEAT-NNN] 功能 → 实现内容（影响范围；验证口径）`
- `FIX-NNN` 与 `FEAT-NNN` 各自从 `001` 起全局递增、**不复用、不重排**；同一条更改只使用一个编号；验证口径必须如实区分“原生实测 / 仅单测与编译 / 未验证”，不得把未验证写成已完成。
- 历史轮次记录只追加、不改旧编号含义；为避免上下文膨胀，`2026-12-27` 及更早的逐轮记录已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，本文件只保留最近一轮记录与当前事实。
- **UI/UX 变更标准流程**：任何 UI/UX 修改都必须**先生成渲染图/预览图给用户确认效果**，效果确定后再合并（提交/合入）；未确认前不得合并或视为定稿，只能保留在工作树草稿中并标注“待确认”。
- **提交前代码质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，任何更改提交前必须运行并全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录下使用 `.tools` 工具链，依赖 `lilt/deny.toml`）；任一项失败不得提交。**上游告警例外**：仅由上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate` 等）可作为例外如实记录、不阻塞提交；本仓库自身代码的 warning/错误不可例外。
- **发行标签描述约定**：tag 描述只列本版本的「功能更新」「Bug 修复」两个板块；内容以自上一个发行 tag 以来的 commit 为准；没有内容的板块写“无”，不要把之前版本的描述带入新版本。

## 2027-01-01 修复 Android 预发布版本共用 versionCode 导致无法升级

**新增功能**
- 无。

**修复**
- [FIX-070] 已安装 `0.4.2-alpha.3` 无法覆盖安装 `0.4.2-beta1`（Android 提示降级） → Bern 0.7.1 的 `version_code()` 只取主/次/修订三段数字，忽略预发布后缀，导致官方 `0.4.2-alpha.3` 与 `0.4.2-beta1` APK 的 `versionCode` 均为 `402`（此前真机使用的本地 `alpha.3` 签名构建为 `403`），Android 安装器按版本码判定降级；新增 `scripts/patch-android-version.py` 在 Gradle 读取 `build.gradle.kts` 前按 SemVer 预发布序重写 `versionCode`（`major*10_000_000 + minor*100_000 + patch*1_000 + rank`，`alpha=100+N`、`beta=200+N`、`rc=300+N`、其他预发布 `=500+N`、稳定 `=900`，`N≤99`；`0.4.2-alpha.3=402103`、`0.4.2-beta1=402201`、`0.4.2-rc.1=402301`、`0.4.2=402900`、`0.4.3-alpha.1=403101`，因此 beta1 高于官方 alpha.3 的 402 与此前本地 403，并保持后续稳定版可升级）；`scripts/linux-cargo-wrapper.sh` 在编译生成的 Android glue 时同时应用 runtime 与版本补丁（`bern check` 阶段尚未生成 build.gradle，实际生效点为 `bern package` 的 Gradle 构建前）；CI 在 `bern package` 后 `--check` 断言，并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`（影响范围：`scripts/patch-android-version.py`、`scripts/linux-cargo-wrapper.sh`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`、`docs/BETA-RELEASE.md`；验证口径：版本映射断言、脚本幂等与 `--check` 负例、wrapper 夹具集成、`bash -n`、Python 语法检查、`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；**重建验证（CI run #53077044947 全流程成功）：`aapt2 dump badging` 实测重建 APK `versionCode='402201'`、`versionName='0.4.2-beta1'`，`apksigner` 证书 SHA-256 与 release 证书 `7abfdce0...` 一致，发布 APK SHA-256 `2434e1649e09390aa7f8eab209a921fe25232c4890ab2f2e825827c74d77f802`；未在 Android 真机实测覆盖安装（设备当前未连接 adb），需用户安装确认**）。

## 2027-01-01 发布 v0.4.2-beta1

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-beta1`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两个板块，内容按自 `v0.4.2-alpha.3` 起的 commit 生成，汇总 `FEAT-049`/`FEAT-050`/`FEAT-051`/`FEAT-052`/`FEAT-053`/`FEAT-054` 与 `FIX-069`；同步提交并推送插件仓库 `sulafat-plugins` 的 `sulafat.bilibili` v0.1.1 `favorites-as-playlists` 改动）。

**修复**
- 无（验证口径：发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo deny --offline check` 均通过；未重跑本地打包、`bern check` 与原生/真机测试，CI 产物与发布状态待 tag 推送后构建）。

## 2026-12-31 Android 紧凑端统一视觉与正在播放改版（用户已确认并提交，2026-12-31）

**新增功能**
- [FEAT-054] Android 浏览页与正在播放页视觉割裂、播放页控件悬在上方、空歌词提示占位 → 完成紧凑端统一与正在播放改版：全站共用画布与 `16`/`14` 圆角与 1px 描边，迷你条与五等分标签栏合并为贴底播放台（无悬浮卡片/阴影，选中态统一为强调色胶囊且不改变布局）；手机页头收敛为“标题 + 一行摘要”（首页/搜索/音乐库/歌单/设置）；搜索分类改为强调色胶囊按钮，专辑/艺术家改 2 列（艺术家紧凑为竖排头像卡），单页结果隐藏翻页条，音乐库紧凑列表去掉表头；正在播放紧凑页回到统一画布（仅桌面保留整屏模糊封面氛围），移除音量键与重复曲目行；大封面（280dp）下新增 4 行歌词预览（当前行 + 后 3 行；`Snapshot.lyric_preview` 由 `sync_lyrics_inner` 按当前行截取，`has_lyrics_translation`/`has_lyrics_romanization` 标记轨道可用性），曲目信息与工具行下移到进度条上方，进度与播放控件贴底；右上角 `…` 改为 `PopoverButton`（session `now_more_open`）收纳 封面/歌词、翻译、罗马音、歌曲信息，其中「翻译」「罗马音」仅在当前歌词存在对应轨道时出现（文案不再用“翻译显示”），选择后通过 `Watch` 自动收起；无歌词时只显示大封面与曲目信息，不再显示三段空歌词提示；歌词解析新增 `romanization`/`romanLyric`/`romaji`/`rlyric` 轨道（按时间戳 ≤1s 对齐，`LyricLine.romanization`），新增持久化 `lyrics_hide_translation`（默认 false=显示翻译）/`lyrics_show_romanization`（默认 false）与命令 `set_lyrics_translation`/`set_lyrics_romanization`，翻译/罗马音开关作用于桌面/紧凑/大字阶歌词与预览行；Android 主窗口通过构建期运行时补丁跳过 Bern 自动顶栏，并在 Android 目标给运行时 palette 追加 `surface.canvas` 等角色，使状态栏/Scaffold 与画布同色（桌面窗口参数与标题栏不变）（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`scripts/patch-android-runtime.py`、`AGENTS.md`、`TODO.md`、`docs/UI-UX-PLAN.md` 与 `vibe_images/sulafat-android-*` 预览；验证口径：`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（backend 115、lua 57；新增 `lyric_preview_keeps_current_and_next_line_with_source_flags` 并扩展罗马音解析断言）、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、`bern check --target windows`/`--target android`（52 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 临时以 412dp 窗口/紧凑断点构建隔离实例（8 张真实专辑 + 1 首带封面与 LRC 的 Shinedown 测试曲），原生截图核对首页四组推荐、搜索（竖排艺术家卡）、音乐库、歌单、设置、正在播放四行歌词预览、翻译开关、无歌词仅大封面、深色外观；`ui inspect` 核对 `…` 弹出层只在有翻译时列出「翻译」、无罗马音时不出现「罗马音」；原生预览 `vibe_images/sulafat-android-native-{light,dark}-preview.png` 与设计预览 `sulafat-android-unified-*` 用户已确认（2026-12-31）并提交；**未在 Android 真机/模拟器验证（含构建期顶栏补丁与 palette 角色在真实 Compose 构建/设备上的实际显示），未用真实在线插件验证罗马音轨展示（仅单测与解析），未在 Linux 实测**）。

**修复**
- 无。

## 2026-12-31 按 Lua 源同步远程歌单（用户已确认并提交）

**新增功能**
- [FEAT-053] 歌单只支持本地对象、无法浏览 Lua 在线账号歌单 → 新增通用远程歌单同步：仅从已启用且清单声明 `playlists` 能力的 Lua 网关发现来源，名称取插件 provider describe（不硬编码任何音乐平台/URL），逐源以 `playlists`（每页 100、最多 20 页、分页间 300ms）拉取歌单列表并持久化，失败或限流时保留该源上次缓存并显示错误；歌单页在「我的歌单」下按 Lua 源分组展示远程歌单，进入详情后经 `playlistSongs`（每页 100、最多 50 页）按需刷新曲目并缓存，5 分钟内再次打开复用缓存，远程曲目可分页浏览并复用在线播放/缓存链路；作者名只采用对象里的可读名称，跳过部分网关返回的纯数字账号 ID；新增通用扩展能力 `favorites-as-playlists`：声明该能力的网关只通过 `playlists`/`playlistSongs` 提供收藏夹，不参与「我喜欢」或本地点击喜欢写回，旧在线喜欢缓存会被清理，未声明的来源保持原行为；`sulafat.bilibili` v0.1.1 声明该能力，因此默认收藏夹只进入远程歌单分组并保留「默认收藏夹」原名，不再并入「我喜欢」（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`../sulafat-plugins/plugins/sulafat.bilibili/{manifest.json,entry.lua,README.md}`、`../sulafat-plugins/AGENTS.md`；验证口径：新增 `remote_playlist_workers_page_generic_gateway_payloads`、`remote_playlists_group_by_lua_source_and_keep_cache_on_failure`、`remote_playlist_detail_pages_cached_tracks_without_network`、`remote_playlist_owner_names_skip_raw_numeric_account_ids`、`favorites_as_playlists_gateways_stay_out_of_my_likes_sync` 后端单测并扩展 Lua runtime 参数转发断言，离线 `cargo test --locked --offline --workspace` **185 passed / 4 ignored**（backend 114、lua 57）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）、`bern check --target windows`/`--target android`（51 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 构建成功，隔离实例用两个仅用于预览的通用 Lua 夹具源验证同步、分组、原生按钮 `ui activate` 打开远程歌单与详情分页；预览 `vibe_images/sulafat-remote-playlists-preview.png`、`vibe_images/sulafat-remote-playlist-detail-preview.png` 用户已确认（2026-12-31），随本次提交纳入；**未用真实 `sulafat.netease`/`sulafat.bilibili` 登录账号验证真实歌单同步与曲目播放，未 Android/Linux 实机验证**）。

**修复**
- 无。

## 2026-12-31 播放页艺术家可点击并聚合本地与 Lua 在线作品

**新增功能**
- [FEAT-052] 播放页艺术家不可点击、艺术家页只能显示本地曲库 → 正在播放页艺术家行改为可点击链接（大/中/紧凑信息区与紧凑底栏，`Button.artistlink` 使用 `fill.subtle`/`fill.strong` 半透明底色）；点击进入既有艺术家页，同时展示本地歌曲/专辑与所有已启用 search-capable Lua 网关作品：先用 `search`（`types: ["artists"]`）按名字匹配（归一化、按合作分隔符与括号别名拆词），再分页调用 `artistSongs`/`artistAlbums`（每页 100、每类最多 10 页，截断在状态行提示），按“网关 + 远端 id”去重并异步回填（代际号防过期）；在线专辑卡片可打开专辑详情并经 `albumSongs` 拉取曲目，在线歌曲行复用 `play_online_track`，从艺术家列表与在线专辑列表均可解析播放；艺术家页改为横向滚动专辑条在前、本地/在线歌曲在后，无本地作品的在线艺术家也可进入（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `artist_name_matching_and_queries_are_conservative`、`artist_online_worker_aggregates_pages_and_album_tracks`、`artist_page_shows_local_and_online_catalog_together`、`online_only_artist_and_album_pages_open_without_local_tracks` 单测，离线 `cargo test --locked --offline --workspace` **180 passed / 4 ignored**（backend 109）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、`bern check --target windows`/`--target android`（49 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 构建 + 隔离实例加载真实 `sulafat.netease` 插件，激活播放页 `now_info.now_open_artist` 后艺术家页显示本地 2 首/2 张 + 在线 589 首/49 张专辑，点击在线专辑《太阳之子》显示 13 首曲目，在线歌曲播放调用到达网关但匿名账号返回“当前歌曲或音质不可用”；预览 `vibe_images/sulafat-artist-link-now-playing-preview.png`、`vibe_images/sulafat-artist-page-local-online-preview.png`、`vibe_images/sulafat-online-album-detail-preview.png` 用户已确认（2026-12-31）并随 `a291db8` 提交推送；**未在已登录账号下验证在线播放成功，未在 `sulafat.bilibili`/Android/Linux 实机验证**）。

**修复**
- 无。

## 2026-12-31 大图封面使用原图、小展示位保留缩略图

**新增功能**
- [FEAT-051] 首页推荐拼图/专辑卡片/专辑详情/正在播放大封面在 560dpi 手机上发糊（原图 1200–4000px，但 UI 只拿 384/768px 缩略图；Now Playing 540dp 仅 768px） → `AlbumCard`/`RecommendedAlbumRow`/专辑详情改用 `effective_cover` 原图（原图缺失时回退现有缩略图），`Snapshot` 新增 `cover_full`/`has_cover_full` 供 260/300/400/540dp 正在播放大封面使用；小展示位（迷你条 38/46dp、紧凑顶栏 42dp、设置 72dp、艺术家 52dp、模糊背景）继续使用 384/768px 缩略图；在线曲目封面下载后生成 768px 缩略图供小图使用（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `large_cover_slots_prefer_the_original_file` 单测；离线 `cargo test --locked --offline --workspace` **176 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（49 components / 3 windows）通过；`bern eject` 生成 Kotlin 确认 `NowCover*` 使用 `hasCoverFull`/`coverFull`；release 签名本地 APK（versionCode 403）真机 `c51fcfa1` 实拍确认首页推荐拼图、本地专辑卡片、专辑详情、正在播放 260dp 封面均显示原图，首页拼图边缘梯度较修复前提升（tile1 +36%、tile2 +9%、tile3 +10%）；真机正在播放时 `ps` RSS **237,576 KB**、PSS **208,549 KB**，与专辑详情页 RSS 222,728 KB 接近）。

**修复**
- 无。

## 2026-12-31 修复歌曲行红心大小错位

**新增功能**
- 无。

**修复**
- [FIX-069] Android 歌曲列表行红心大小不一致/部分行缺失（长标题、长副标题行更明显） → 歌曲行长按上下文菜单从播放 Button 移到行外层 Stack，使播放按钮恢复在 Row 中的 `weight(1f)`，长文本由标题/副标题截断而不再压缩 44dp 红心列与 40dp 更多操作列；`IconButton.fav` 样式补 `padding: 10`，24dp 红心图标加左右各 10dp 正好落在 44dp 列内，不再被 Bern 默认 16dp 横向内边距挤到约 12dp（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`bern eject --target android` 生成 Kotlin 确认播放按钮为 `Modifier.weight(1f)`、上下文菜单为 `BernPointerEvents` 包在行外层、`iconButtonFav` 为 `padding = 10.0`；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`cargo test --locked --offline --workspace` **175 passed / 4 ignored**、`bern check --target windows`/`--target android`（49 components / 3 windows）通过；用项目 release keystore 签名构建 versionCode 403 的本地同包名 APK，在真机 `c51fcfa1` 就地升级并实拍确认长短标题行、实心/空心红心尺寸对齐，长按菜单正常、点心切换后可恢复原状态）。

## 2026-12-30 桌面在线下载附带同名歌词文件

**新增功能**
- [FEAT-050] 桌面端通过 Lua 网关（如 `sulafat.netease`）下载在线歌曲时只把歌词写入音频标签，下载目录不留独立歌词文件 → 本地文件夹下载在保存音频后，若网关 `lyrics` 返回非空歌词，就把同一 LRC 文本原子写入与音频同目录同名的 `.lrc` 侧车文件（重名音频 `歌名 (2).flac` 对应 `歌名 (2).lrc`，与本地曲库扫描同名 `.lrc` 的规则一致），写入失败不阻断音频保存、只在下载提示追加“写入歌词文件失败/保存歌词文件失败”；Android SAF 下载仍走 `FEAT-049` 的 `Lyrics/<歌手 - 歌名>.lrc` 导出（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `download_lyric_sidecar_matches_audio_stem_and_numbered_names` 单测，离线 `cargo test --locked --offline --workspace` **175 passed / 4 ignored**（backend 104）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）通过；**未在真实联网下载中复测桌面 `.lrc` 落盘与同名曲库扫描，未在 Android/Linux 实测**）。

**修复**
- 无。

## 2026-12-30 Android SAF 根目录分类目录（Logs/Sulafat Download/Local Music/Lyrics）

**新增功能**
- [FEAT-049] Android 导出日志/下载歌曲/歌词直接落在所选 SAF 根目录、与曲库混放 → 所选 SAF 根目录自动创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/` 四个分类目录（初始化、设置下载文件夹、重新扫描 SAF 时后台确保，复用 Android runtime 目录复用补丁并加导出锁避免并发重复建目录）；日志导出写入 `Logs/`，在线下载写入 `Sulafat Download/`（原 `Sulafat Downloads/` 更名），下载附带歌词与本地曲目在线歌词补全同时写入 `Lyrics/<歌手 - 歌名>.lrc`（已有同名歌词跳过）；不自动移动已有 SAF 音乐，媒体库仍递归扫描所选 SAF 根目录（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `saf_layout_and_lyric_sidecar_helpers_match_expected_names` 单测，离线 `cargo test --locked --offline --workspace` **174 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、Android `cargo check` 通过；**未构建 APK、未在 Android 真机验证 SAF 目录创建与日志/歌词导出**）。

**修复**
- 无。

## 2026-12-30 发布 v0.4.2-alpha.3

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-alpha.3`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.2-alpha.1` 起的 commit 生成，汇总 `FIX-063`、`FEAT-048`、`FIX-068`；已撤回的 `v0.4.2-alpha.2` 不在发行序列内）。

**修复**
- 无（验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-30 在线下载写入网关元数据/封面并修复 Android 导出目录

**新增功能**
- [FEAT-048] 在线下载的歌曲只有裸音频流，没有标题/歌手/专辑/年份/歌词标签与封面 → 下载完成前在临时文件上调用 Lua 网关 `song`/`album`/`lyrics` 取标题、歌手、专辑/专辑艺术家、年份、歌词与封面 URL，封面经受限 `download_media`（≤4 MiB）下载后用 `lofty` 写入：FLAC/OGG 写 Vorbis Comments + PICTURE，MP3/WAV/AAC 写 ID3v2.3（`use_id3v23(true)`），M4A 写 MP4 ilst；元数据/封面/歌词获取失败或标签写入失败不阻断音频保存，只在下载提示附加简短警告（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `download_tags_use_gateway_song_album_and_prefer_synced_lyrics`、`download_tag_writer_embeds_metadata_and_cover_into_flac`（无扩展名临时文件）单测，并用本机 `Downloads/STARSET - p a r a d 0 x 1 c.flac` 副本临时探针回读验证标签与封面写入；离线 `cargo test --locked --offline --workspace` **173 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；**未在真实联网下载中复测、未验证 MP3/M4A 实文件、未在 Android 真机确认标签/封面显示**）。

**修复**
- [FIX-068] Android SAF 下载把文件直接导出到所选目录根，不会创建 `Sulafat Downloads` 目录 → SAF 下载改为先在暂存目录构建 `Sulafat Downloads/<歌手 - 歌名>.<ext>`（写入标签后），再对目录调用 `bern::platform::export_path` 导出，并用 `bern::files::list` 定位实际导出文件 URI（重名由 Bern 编号）；构建期由 `scripts/linux-cargo-wrapper.sh` 在 Android glue cargo 调用时运行 `scripts/patch-android-runtime.py` 修补 Bern 生成的 `BernRuntime.kt` 的 `exportPath`（复用同名目录而非生成 `Sulafat Downloads (2)`），CI Android 步骤显式把 cargo shim 置于 `PATH` 最前并断言补丁标记存在（影响范围：`lilt/lilt-backend/src/lib.rs`、`scripts/linux-cargo-wrapper.sh`、`scripts/patch-android-runtime.py`、`.github/workflows/multiplatform-beta.yml`；验证口径：新增 `saf_exported_file_matches_numbered_duplicate_names` 单测；本地对生成的 `BernRuntime.kt` 副本与 wrapper 集成各运行补丁脚本两次幂等、`bash -n`、Python 语法检查、Android `cargo check` 通过；**未构建 APK、未在 Android 真机验证目录复用与 SAF 导出**）。

## 2026-12-30 修复 Linux GTK 崩溃补丁未注入 CI 构建

**新增功能**
- 无。

**修复**
- [FIX-063] FIX-054 的 vendored `bern-gtk` 补丁从未进入 Linux/Flatpak 构建，Flatpak `0.4.2-alpha.1` 运行仍报 `Finalizing BernLazyGrid ..., but it still has children left` 及后续 `GLib-GObject-CRITICAL` 链 → Bern 的 `modules::configure` 用 `toml::to_string_pretty` 重写所有生成的 `Cargo.toml`，`app/Cargo.toml` 实际是 `[dependencies.bern-gtk]` 分表格式，而 `scripts/linux-cargo-wrapper.sh` 用 `grep '^bern-gtk'` 判断导致 `[patch.crates-io]` 从未追加（GitHub Actions `v0.4.2-alpha.1` Linux 任务日志证实 `Downloaded`/`Compiling bern-gtk v0.7.1` 来自 crates.io 而非 vendor）；wrapper 改为同时匹配 `[dependencies.bern-gtk]` 与 `bern-gtk =` 行并兼容 `--manifest-path=`，Linux 构建步骤显式把 cargo shim 置于 `PATH` 最前并断言 `target/bern/linux/app/Cargo.toml` 含 `[dependencies.bern-gtk]`、`lilt/vendor/bern-gtk` 与 `[patch.crates-io]`（影响范围：`scripts/linux-cargo-wrapper.sh`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`；验证口径：`bash -n`、工作流 YAML 解析、本地两种清单模拟注入与幂等、CI 日志核对通过；WSL Debian 实测按 CI 流程（cargo shim + `bern package --target linux`）构建成功，日志显示 `Compiling bern-gtk v0.7.1 (/home/seele/sulafat/lilt/vendor/bern-gtk)`，生成清单含 `version = "=0.7.1"` 与 `[patch.crates-io] bern-gtk = { path = ".../lilt/vendor/bern-gtk" }`，vendored `bern-gtk` 回归测试 `on_a_display`（含 `cleanup_drained_rows_are_unparented_when_parent_destroys_before_idle`）在 WSLg 显示下 `1 passed`；WSLg 运行应用（仅测试副本临时给 Linux 目标加 `channels = ["ipc"]` 以便 CLI 驱动）完成 3 轮页面/标签/设置切换与正常关窗，stderr `Finalizing BernLazyGrid`/`CRITICAL` 均为 0；去掉 `dispose()` 两处清理的对照构建同一流程立即复现 3 次 `Finalizing BernLazyGrid ... still has children left` 并段错误（与本轮用户日志一致）；**已发布 Flatpak 仍含未修补 bern-gtk，未在 WSL 实际构建 Flatpak bundle（需下次 CI 构建/发版确认）**）。

## 2026-12-29 Windows 回滚为仅 setup.exe 安装包

**新增功能**
- 无。

**修复**
- [FIX-062] 撤销 `FEAT-037` 的 MSI 安装包切换，Windows 恢复仅提供单窗口 Direct2D `setup.exe` + 便携 ZIP → `lilt/Bern.toml` 恢复 `installer = "exe"`；Windows 工作流恢复检测并上传 `Sulafat-<version>-windows-x64-setup.exe`（保留 ZIP），移除 MSI 打包、上传与发布说明中的 MSI 条目；当前事实与验收文档同步回 setup.exe 口径（影响范围：`lilt/Bern.toml`、`.github/workflows/multiplatform-beta.yml`、`scripts/build-windows-beta.ps1`、`AGENTS.md`、`TODO.md`、`docs/BETA-RELEASE.md`；验证口径：工作流 YAML 解析、`bern check --target windows` 与 Bern 0.7.1 源码 `InstallerKind::Exe`/`setup_name` 核对通过；本机 `bern package --target windows` 已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`（6,018,048 字节）与同名 ZIP；**未触发 CI，未安装实测 setup.exe**）。

## 2026-12-29 发布 v0.4.2-alpha.1

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-alpha.1`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.8` 起的 commit 生成，缺失板块写“无”，不带入旧版本描述）。

**修复**
- 无（本版汇总 `FEAT-037` 与 `FIX-060`/`FIX-061`；验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-29 本地歌词查找限流误报修复与收藏同步限流

**新增功能**
- 无。

**修复**
- [FIX-060] 本地曲目在线歌词补全在网易云限流/空响应时误报“在线来源没有提供逐行歌词。”，每次搜索还会连发 4 类 cloudsearch 且失败不重试 → `lilt-lua` 新增 `PluginRuntime::search_songs` 向插件传 `types: ["songs"]`；`sulafat.netease`/`sulafat.bilibili` 搜索支持可选 `types` 分类过滤（歌词补全只发歌曲类请求，网易云由 4 次 cloudsearch 降为 1 次）；后端 `retry_gateway_call` 对 405/406/429/-460、5xx、裸 `Request failed` 与 `PluginError::Network/Timeout` 做最多 3 次退避重试（700ms/1.8s），歌词搜索分页间隔 300ms；网易云插件 `wire.lua` 将 HTTP 2xx 空/不可解析响应从 `Gateway code 70` 改为可重试的 `502`，`entry.lua` 将 405 归为 `httpStatus=429` 限流（影响范围：`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`../sulafat-plugins/plugins/sulafat.netease/{entry.lua,ncm/catalog.lua,ncm/wire.lua}`、`../sulafat-plugins/plugins/sulafat.bilibili/{entry.lua,bili/catalog.lua}`、`docs/LAZER-LUA-REFERENCE.md`；验证口径：新增 `local_media_retry_classifies_transient_errors_and_keeps_no_lyrics_immediate`、扩展 runtime 搜索参数与分页匹配单测；离线 `cargo test --locked --offline --workspace` **170 passed / 4 ignored**（backend 99）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；真实 `sulafat.netease` live smoke 用仓库插件验证加载、搜索、歌词返回正常（匿名取流断言失败为测试前提，非本次改动）；**未重建 Windows 安装实例、未在线实测 405/空响应恢复与重试节奏，未在 Android/Linux 实测**）。
- [FIX-061] 应用启动即自动同步在线喜欢（本机 1176 条需约 15+ 次请求），与本地曲目歌词查找叠加触发上游限流 → 移除 `scan_plugins` 末尾的启动同步，改为进入“我喜欢”页（`maybe_start_online_favorites_sync`）或会话刷新成功时按需同步；`run_online_favorites_worker` 分页间隔 400ms，并复用 `retry_gateway_call` 对限流/网络错误退避重试后返回具体错误（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **170 passed / 4 ignored**、fmt/clippy/deny 通过；**未在原生窗口实测打开我喜欢页后的同步与限流节奏**）。

## 2026-12-29 Windows 工作流打包改为 MSI

**新增功能**
- [FEAT-037] Windows 发行安装包由单窗口 Direct2D `setup.exe` 改为标准每用户 MSI（`lilt/Bern.toml` `installer = "msi"`）→ Windows 工作流继续执行 `bern check --target windows` + `bern package --target windows`，改为检测并上传 `Sulafat-<version>-windows-x64.msi`（保留便携 ZIP），CI 发布说明同步改为 MSI 推荐 + ZIP 便携版；Bern 0.7.1 内置 `makecab`/`msi.lib` 构建无需 WiX，MSI 默认每用户安装（无需管理员/UAC）、含目录选择向导、文件关联与系统设置卸载（影响范围：`lilt/Bern.toml`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`；验证口径：工作流 YAML 校验、Bern 0.7.1 源码 `msi_name`/`package` 路径核对；本机 ASCII 路径用 PowerShell 环境（避开 Git Bash PATH 引号问题）执行 `bern package --target windows` 成功产出 `Lilt-0.4.1-alpha.8-windows-x64.msi` 与同名 zip；**未安装测试该 MSI、未触发 CI，待下次 tag 或手动 workflow_dispatch 验证**）。

**修复**
- 无。

## 2026-12-29 发布 v0.4.1-alpha.8

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.8`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.7` 起的 commit 生成，缺失板块写“无”，不带入旧版本描述）。

**修复**
- 无（本版汇总 `FIX-056`–`FIX-059`；验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-29 在线缓存 P1/P2 待办入 TODO

**新增功能**
- 无。

**修复**
- [FIX-059] 在线缓存 P1/P2 改造项只停留在分析对话、未进入任务清单 → 在 `TODO.md`「当前任务」新增 `### F. 在线缓存 P1 / P2（未开始）`，记录动态有效缓存上限、低存储保护与主动 trim、低资源运行时预算、设置页约可缓存曲目数文案、跨音质 `CacheGroupKey` 聚合淘汰、访问时间延迟写回、占用对账统计与备份瘦身后续，并同步重启基线为 169 passed / 4 ignored（影响范围：`TODO.md`；验证口径：仅文档更新，未改代码，未重跑构建测试）。

## 2026-12-29 拆分持久缓存/传输上限与续传一致性校验

**新增功能**
- 无。

**修复**
- [FIX-057] 单曲 48 MiB 同时充当持久缓存准入上限和传输硬上限，长曲/Hi-Res 超过 48 MiB 时播放与下载直接失败 → 拆为 `PERSISTENT_TRACK_MAX_BYTES`（48 MiB，仅用于持久缓存准入与配额预留，定义在 `stream_cache.rs`）与 `ONLINE_STREAM_TRANSFER_MAX_BYTES`（512 MiB，传输硬上限）；`StreamStoragePolicy::admit(expected_size)` 对已知超过持久上限的曲目改走 `SessionSpool`；大小未知时 `stream_online_media` 在累计写入超过持久上限后 `mark_no_store()`，播放结束后由最后一个租约释放清理；`online_start_buffer_bytes` 上限随传输硬上限，下载到曲库同样使用 512 MiB 传输上限（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`；验证口径：新增 `oversized_expected_tracks_use_session_spool` 单测并更新缓冲上限断言；离线 `cargo test --locked --offline --workspace` **169 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）通过；**未用真实长曲/Hi-Res 实测流式播放与 spool 清理，未在 Android 真机验证**）。
- [FIX-058] 断点续传只校验 206 与 `Content-Range` 起始偏移，远端内容变化时可能把新旧字节拼接并标记 Complete → 首次响应记录 ETag/Last-Modified/Content-Length（`StreamResumeState`）；续传请求带 `If-Range`（仅强 ETag 可用，弱 ETag 回退 Last-Modified；无可用校验器直接拒绝续传）；续传响应必须为 206、ETag/Last-Modified 与首次响应一致、`Content-Range` 起始/结束/总长度与预期一致，完成后校验已写字节数等于 Content-Length；不一致或返回 200 时直接失败，不截断/覆盖正在被解码的增长文件；`Cache-Control: no-store` 跨重试保留（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `resume_validators_require_strong_match_and_reject_changed_content` 单测并扩展 `media_retry_helpers_classify_transient_and_range_errors`；离线 `cargo test --locked --offline --workspace` **169 passed / 4 ignored**、fmt/clippy/deny 通过；**未做断流注入或真实 CDN 续传回归，未在 Android/Linux 实测**）。

## 2026-12-29 在线缓存迁移到平台缓存目录（Android 备份瘦身）

**新增功能**
- 无。

**修复**
- [FIX-056] Android 备份把在线流缓存整包打包（215 MB 备份来自 `Android/data/.../files/lilt/streams` 的无损 FLAC）→ `cache_root()` 优先 `bern::storage::cache_dir()`（Android 为系统 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`；Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`），`LILT_DATA_DIR` 覆盖时落在其 `cache/` 下保持隔离；`StreamCache` 的 `streams/`、`spool/` 与 `materialize_document` 的 `streams/saf/` 改到 `cache_root()`；启动时 `migrate_legacy_stream_dirs` 删除旧 `<data>/streams`、`<data>/spool`（缓存可再生，`streams/saf` 会重新 materialize）；`stream_cache` 补外部清缓存自愈：lookup/prepare 清理文件缺失或大小不符的 Complete 条目并归还 `used_bytes`，`clear`/LRU 对已不存在文件也释放账目（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`；验证口径：新增 `cache_root_prefers_platform_cache_unless_data_dir_is_overridden`、`legacy_stream_dirs_are_removed_when_cache_moves`、`externally_removed_cache_files_are_reaped_and_reused`、`clear_releases_accounting_for_files_missing_on_disk` 单测，离线 `cargo test --locked --offline --workspace` **167 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）通过；Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 使用 `.tools/android-ndk-r30` 的 API 28 clang wrapper 通过；**未在 Android 真机验证新缓存路径、系统备份排除与旧目录清理，也未重新生成 Android 备份确认体积；已导出的旧备份不会自动缩小**）。

## 2026-12-29 发布 v0.4.1-alpha.7

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.7`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.6` 起的 commit 生成，缺失板块写“无”，不带入旧版本描述）。

**修复**
- 无（本版汇总 `FEAT-035`/`FEAT-036` 与 `FIX-049`–`FIX-055`；验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试，原 tag 移至升版提交并重新推送，CI 产物待 CI 构建完成）。

## 2026-12-28 本地曲目在线补全分页匹配修复

**新增功能**
- 无。

**修复**
- [FIX-055] 播放缺少封面/歌词的本地曲目时在线补全常提示“没有找到匹配的在线歌词”或不补封面（真实 `sulafat.netease` 搜索中，本地《晴天》前 10 条全是翻唱/伴奏/其他版本，原曲排在第 67 条，严格匹配全部拒绝）→ `lookup_local_media_worker` 改为按 `local_media_search_queries` 依次尝试原标题+歌手、标题+歌手+专辑、标题+专辑、纯标题查询；`search_lyric_song_entry` 每页 30 条、最多收集 90 条候选后再统一执行 `pick_online_song_entry` 严格匹配（精确标题、歌手、时长差 ≤10 秒、专辑一致加分），避免第一页 Live 干扰项压过后续页原曲；仍只在播放缺少封面/歌词的本地曲目时后台触发，不补 ID3、不回写音频文件（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `local_media_lookup_pages_past_decoy_results_and_prefers_the_original` 单测、扩展查询候选断言；离线 `cargo test --locked --offline --workspace` **163 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；Windows release 重构建 + 隔离实例真实 `sulafat.netease` 插件实测：播放无封面/无内嵌歌词的《晴天》本地 MP3（269 秒）约 4 秒后 `has_cover=true`、`has_lyrics=true`、`lyric_source=在线来源 · 网易云音乐`，生成 `covers/online_local_d604218d020b50bc.png`（1,913,288 字节）与 `lyrics/online_local_d604218d020b50bc.json`（6,335 字节）；未做 Android/Linux 实机与 `sulafat.bilibili` 实机回归）。

## 2026-12-28 曲库内容去重（保留 / 移入回收站）

**新增功能**
- [FEAT-036] 扫描曲库时检测文件名不同但内容相同的歌曲，并让用户在设置→存储选择保留或移入系统回收站 → 扫描阶段先按文件大小分组，仅对同大小文件计算 SHA-256 内容哈希（`scan_folder`/`scan_saf_folder` 均支持，SAF 也读取 `Entry.size`），按 `(size, sha256)` 分组；每组默认保留文件名更干净的一首（不含 `(1)`/`（1）`/`[1]`/`副本`/`copy` 后缀优先，其次文件名更短、路径更浅、字典序稳定）；`Snapshot` 新增 `has_duplicates`/`duplicates_removable`/`duplicate_rows`/`duplicate_summary`/`duplicate_note`，命令新增 `keep_duplicates()`（持久化 `kept_duplicate_hashes`，之后扫描不再提示）与 `remove_duplicates()`（把非保留重复文件移入系统回收站：Windows `SHFileOperationW` 走回收站，Linux/Unix 按 XDG Trash 规范写 `.trashinfo` 并支持跨挂载点 `$topdir/.Trash-$uid`；Android 返回不支持并隐藏删除按钮）；已导入曲库的重复行移除后更新 `library/by_id`、停止被删当前曲目并重建视图；Windows/Linux 界面在设置→存储新增「重复歌曲」面板，列出每组保留/重复文件、摘要、`保留重复项` 与带确认的 `移入回收站`（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/{lib.rs,trash.rs}`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `duplicate_groups_prefer_clean_file_name_and_skip_kept_hashes`、`scan_folder_hashes_identical_content_with_different_names`、`trash_info_path_is_percent_encoded` 单测通过，离线 `cargo test --locked --offline --workspace` **162 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android` 49 components / 3 windows 通过；Windows release 构建 + 隔离实例 `LILT_DATA_DIR`/`LILT_LIBRARY_DIR` 实测扫描出 1 组重复并生成预览 `vibe_images/sulafat-storage-duplicates-preview.png`，CLI `lilt remove-duplicates` 成功把夹具重复文件移入回收站并更新为 2 首/无重复；**UI 改动待用户预览确认；未点击 UI 确认弹窗按钮，未在 Linux 实机验证 XDG Trash / Android SAF 去重流程**）。

## 2026-12-28 修复 Linux GTK LazyGrid/LazyRow 悬空父指针崩溃

**新增功能**
- 无。

**修复**
- [FIX-054] Linux Flatpak 0.4.1-alpha.6 浏览界面多次 SIGSEGV（`sulafat-crash-report-0.4.1-alpha.6.md`，GTK finalize 警告 `Finalizing BernLazyGrid ..., but it still has children left`，崩溃在 `g_object_unref`/`gtk_widget_unparent`）→ 根因是 Bern 0.7.1 `bern-gtk` 的 `LazyGrid`/`LazyRow` 在 `on_cleanup`/`set_trimmed`/`update_sliced` 把行 `holder` 移入 `DEFERRED_QUEUE` 时仍是容器子控件，而 `ObjectImpl::dispose()` 只清理 `built`/`leaving`，容器带着已入队子控件 finalize 后队列再访问残留的失效 parent 指针（Use-After-Free，非 double free）；仓库内新增 `lilt/vendor/bern-gtk`（Bern 0.7.1 源码，仅去掉 `../bern-*` path 依赖并保留 MIT LICENSE，`pictures.rs` 的测试夹具 `faulty_server` 一并收入以保持 crate 测试可编译），在 `LazyGrid`/`LazyRow` 的 `dispose()` 末尾补 `while let Some(child) = self.obj().first_child() { child.unparent(); }`；新增回归测试 `cleanup_drained_rows_are_unparented_when_parent_destroys_before_idle` 并注册到 `on_a_display()`，精确模拟 `on_cleanup` 已把 `built` 移入 `DEFERRED_QUEUE`、GLib idle 尚未执行时销毁父/网格，验证 `dispose()` 解除子控件 parent、延迟队列随后释放 owner 与强引用不崩溃；`DeferredItem` 强引用与 1.2 ms/frame 分片逻辑未改；新增 `scripts/linux-cargo-wrapper.sh`（CI Linux/Android 的 cargo wrapper 改为调用它）对生成的 `target/bern/*/app/Cargo.toml` 注入 `[patch.crates-io] bern-gtk`（影响范围：`lilt/vendor/bern-gtk/{Cargo.toml,LICENSE,src/{lazy.rs,pictures.rs,lib.rs},tests/faulty_server/mod.rs}`、`scripts/linux-cargo-wrapper.sh`、`.github/workflows/multiplatform-beta.yml`；验证口径：`bash -n` 与 cargo shim 注入/幂等模拟通过（Linux 清单注入 1 次、Android 清单 0 次），`cargo metadata` 实测 `bern-gtk 0.7.1` 解析为 `source=null` 且 `manifest_path` 指向 `lilt/vendor/bern-gtk/Cargo.toml`，`rustfmt --edition 2024 --check` 通过；Bern pin `BERN_VERSION=0.7.1`、`lilt/Cargo.toml`/`Cargo.lock` 未改；**新增 GTK 回归测试需 GTK display/Xvfb 未在本机运行，未在 Linux/Flatpak 实机构建复现验证，需触发 CI 验证 GTK 构建与运行**）。

## 2026-12-28 Linux 目录本地化与 Flatpak 打包修复

**新增功能**
- 无。

**修复**
- [FIX-051] Linux 默认曲库文件夹硬编码 `$HOME/Music`，在本地化目录或 Flatpak（仅授权 `xdg-music`）下扫不到实际音乐目录并提示“文件夹不存在” → 非 Android 默认音乐目录改为按 `XDG_MUSIC_DIR` → `$XDG_CONFIG_HOME/user-dirs.dirs`（展开 `$HOME`/`${HOME}`，忽略禁用项 `$HOME/`）→ `$HOME/Music` 顺序解析并优先已存在目录，`LILT_LIBRARY_DIR` 仍优先；新增 `music_folder_follows_xdg_localized_user_directory` 单测（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **159 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 警告）、`bern check --target windows` 49 components / 3 windows 通过；**未在 Linux 桌面/Flatpak 实机验证**）。
- [FIX-052] Flatpak 默认 `command` 与桌面 `Exec` 指向 802 KB CLI，导致 `flatpak run` 与桌面菜单只打印用法后退出；且缺少托盘 D-Bus 权限使最小化到托盘后无法找回窗口 → 新增 `/app/bin/sulafat` 链接到 GUI `/app/opt/dev.lilt.player/lilt`，`command: sulafat`、桌面 `Exec=sulafat %U`，保留 `/app/bin/lilt` 作为 CLI（`flatpak run --command=lilt dev.lilt.player ...`）；finish-args 增加 `--talk-name=org.kde.StatusNotifierWatcher` 与 `--own-name=org.kde.StatusNotifierItem-2-1`，同步发行说明（影响范围：`packaging/flatpak/dev.lilt.player.yml`、`.github/workflows/multiplatform-beta.yml`；验证口径：YAML 解析通过与代码审阅；**未构建 Flatpak，未在 Linux 实机验证桌面启动/托盘**）。
- [FIX-053] Flatpak 使用已 EOL 的 `org.gnome.Platform//48`（用户报告在 Linux Mint 上提示 2026-03-24 停止支持） → 清单与 CI 升级到 GNOME Platform/SDK `50`，发行说明同步为 GNOME 50（影响范围：`packaging/flatpak/dev.lilt.player.yml`、`.github/workflows/multiplatform-beta.yml`；验证口径：YAML 解析通过；**未在 CI/本地实际构建 Flatpak，需触发 CI 验证 SDK 50 依赖**）。
- 未在本仓库修复的 Linux 崩溃：用户崩溃报告 `sulafat-crash-report-0.4.1-alpha.6.md` 的 3 次 SIGSEGV 根因为 Bern 0.7.1 GTK 后端 `LazyGrid`/`LazyRow` 的 `on_cleanup` 把已构建行 `holder` 放入 `DEFERRED_QUEUE` 时未先 `unparent`，网格 finalize 时报 `Finalizing BernLazyGrid ..., but it still has children left`，空闲 `dispose_deferred_item` 再对已销毁父控件 `unparent`/`g_object_unref` 造成 UAF/双释放；Bern 0.7.1 与上游 0.7.4 原始 `lazy.rs` 仍为同一实现，需上游修复（建议 `defer_dispose` 入队时立即 `widget.unparent()`，或在网格 dispose 时清理延迟队列中的子项），见 `TODO.md`。

## 2026-12-28 设置新增「网络」分区

**新增功能**
- [FEAT-035] 「允许 Fake-IP」开关错放在设置→存储页 → `SettingsSection` 新增 `Network`（网络/Network），设置总览新增「网络」卡片（副标题仅「代理」，不在主页面暴露 Fake-IP 字样），新建二级网络页承载「代理与 Fake-IP」说明与开关，并从存储页移除该分组；存储页仅保留曲库、缓存上限与下载相关项（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：用户已确认预览 `vibe_images/sulafat-settings-network-overview-preview.png`、`vibe_images/sulafat-settings-network-section-preview.png`，Windows release 构建 + 隔离实例 CLI 点击进入网络页实拍通过，`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **158 passed / 4 ignored**、Android `cargo check`、`bern check` 双端 49 components / 3 windows、`cargo deny --offline check` 通过；未在 Android 真机复测）。

**修复**
- 无。

## 2026-12-28 在线播放流式下载断点续传

**新增功能**
- 无。

**修复**
- [FIX-050] Windows 在线播放中途报 `decode failed: 音频下载失败：network: HTTPS read failed … os error 10054`，一次 CDN TCP 重置就整曲播放失败 → `stream_online_media` 对可重试传输错误最多尝试 3 次：保留已写前缀，以 `Range: bytes=<written>-` 请求续传，要求 206 且校验 `Content-Range` 起始偏移后追加到同一缓存文件（非 206/范围不符即失败，避免破坏正在解码的增长文件）；`stream_online_to_file` 对可重试传输错误最多重跑 3 次；本地磁盘错误、HTTP 非 2xx、取消均不重试；新增 `media_retry_helpers_classify_transient_and_range_errors` 单测（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：真实网易 CDN 实测 Range 请求返回 206 且 10 次整曲下载全部成功，离线 `cargo test --locked --offline --workspace` **158 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`、`cargo deny check` 通过；**未复现 10054 断流本身，也未在原生播放中注入断流验证续传恢复**）。

## 2026-12-28 修复 Android 在线请求证书加载

**新增功能**
- 无。

**修复**
- [FIX-049] Android `host.http` 全部请求失败、插件会话/搜索在诊断日志里只显示“上游请求失败” → `lilt-lua/http.rs` 新增 `parse_certificates`（解析 PEM 证书块，无 PEM 时回退原始 DER），Android `platform_root_ders` 从 `/apex/com.android.conscrypt/cacerts`、`/apex/com.android.runtime/etc/security/cacerts`、`/system/etc/security/cacerts` 读取系统根证书并按 PEM 解码为 DER（原先直接把 AOSP `cacerts/*.0` 的 PEM 文本当 DER，导致 `RootCertStore` 加载 0 张证书、`tls_config` 返回 “no system CA certificates found”，插件 `wire.lua` 把传输失败折叠为 `Request failed`，应用显示“上游请求失败”）；Linux CA bundle 复用同一解析器（影响范围：`lilt/crates/lilt-lua/src/http.rs`；验证口径：新增 `parse_certificates_reads_pem_bundles_and_raw_der` 单测通过、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **157 passed / 4 ignored**、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`、`cargo deny check` 通过；**未在 Android 真机验证在线请求恢复**）。

## 2026-12-28 发布 v0.4.1-alpha.6

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.6`，刷新 `docs/BETA-RELEASE.md`）。

**修复**
- 无（本版汇总 `FIX-034`–`FIX-047` 与 `FEAT-033`/`FEAT-034`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **156 passed / 4 ignored**、`cargo deny check`、Android `cargo check`、双端 `bern check` **49 components / 3 windows**、Windows 本机固定 IP rustls live HTTPS 冒烟通过；本次发布仅版本/文档变更，未重跑本地打包与原生界面/真机测试，CI 产物待 tag 推送后构建）。

## 2026-12-28 Bug 修复、需求补齐与安全审计整改

**新增功能**
- [FEAT-033] 存储页缺少缓存/下载上限与 SAF 导出设置 → `lilt-protocol` 新增 `CacheLimit`（256 MB/512 MB/1 GB/2 GB/4 GB）、`Snapshot.cache_limit/cache_usage/download_folder_label/allow_fake_ip` 与命令 `set_cache_limit`/`clear_stream_cache`/`set_download_folder`/`clear_download_folder`，持久化 `cache_limit_mb`/`download_folder`；`stream_cache` 配额改为运行时可调（修改即按 LRU 驱逐未租用条目）并新增 `clear()` 清理未播放缓存；Android 下载与诊断日志导出优先写入 SAF 下载/导出文件夹（回退媒体库 SAF 文件夹），桌面下载目标保持原逻辑；设置→存储新增缓存上限 Picker、占用/上限文案、清理在线缓存按钮、Android SAF 下载/导出文件夹选择与清除（影响范围：`lilt-protocol`、`lilt-core`、`lilt-backend`、`lilt-ui`；验证口径：离线测试、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、Android `cargo check`、双端 `bern check` 通过；新增 `stream_cache` 配额/清理单测；**UI 改动待用户预览确认，未在原生窗口/Android 真机实测 SAF 选择与导出**）。
- [FEAT-034] 本地歌曲缺失封面/歌词时自动从可用在线源补全并本机缓存 → 合并原在线歌词查找为 `lookup_local_media_worker`：一次严格匹配后按需下载封面（≤4 MiB，存 `<data>/covers/online_local_<key>.<ext>`）与抓取歌词（存 `<data>/lyrics/online_local_<key>.json`），播放本地曲目缺封面或歌词时后台触发并回填当前/库内封面与歌词，扫描与启用 Lua 时从磁盘恢复匹配媒体，关闭 Lua 时隐藏在线补全封面/歌词（磁盘缓存保留）；`IndexedTrack.online_cover` 与 `effective_cover` 接入缩略图/当前封面/专辑聚类（影响范围：`lilt-backend`；验证口径：离线测试、clippy、Android `cargo check` 通过；**未用真实插件/真实在线源验证封面下载、歌词匹配与关闭 Lua 隐藏流程**）。

**修复**
- [FIX-034] 在线“我喜欢”只同步第一页（网关单页上限 100 首） → `run_online_favorites_worker` 改为按 `limit=100` 递增 `offset` 翻页直到短页/空页（最多 50 页），去重后返回全部在线喜欢（影响范围：`lilt-backend`；验证口径：编译与离线单测通过；**未用真实账号联网验证 >100 首喜欢同步**）。
- [FIX-035] 每日推荐冷启动或候选缺失时只出现 1–2 个板块 → `recommendation::generate_daily` 冷启动把 8 张专辑轮流分配到四类（`RecommendationReason::DailyPick`），非冷启动在严格分类后为不足配额的板块从未选加权池补齐，每日缓存校验四类齐全否则当日重算（影响范围：`lilt-backend/recommendation.rs`；验证口径：离线单测 `quotas_fill_two_per_category_when_candidates_exist`、`cold_start_samples_eight_and_prefers_distinct_artists`、`spare_slots_are_backfilled_into_categories_with_candidates` 通过；未在原生界面复查首页四张卡片）。
- [FIX-036] 在线歌词/封面匹配到翻唱或版本不符 → 新增 `pick_online_song_entry`：精确标题优先于包含匹配、歌手冲突（归一化后无包含/无 token 重叠）直接拒绝、时长差 >10 秒拒绝、时长接近/专辑一致加分；封面从同一匹配条目 `coverUrl` 下载，避免音画/歌词跨曲（影响范围：`lilt-backend`；验证口径：`lyric_query_and_match_helpers_pick_the_right_song` 扩展错误歌手/时长不符/精确优先断言通过；未联网回归真实搜索结果）。
- [FIX-037] 本地歌曲正在播放页仍显示下载按钮 → `now_actions`/`now_actions_stacked`/`now_actions_compact` 仅在 `current_online` 时显示下载按钮，本地曲目隐藏（影响范围：`lilt-ui`；验证口径：`bern check` 双端通过；**UI 改动待预览确认**）。
- [FIX-038] Android 我喜欢列表行内红心/更多按钮被长标题挤小或挤没、当前行高亮错位 → `track_row` 尾部收藏按钮与更多菜单放入固定宽度列（44/40），避免 `Button(width: fill)` 内容挤压（影响范围：`lilt-ui`；验证口径：`bern check` 双端通过；**UI 改动待预览确认，未在 Android 真机复测**）。
- [FIX-039] Android 导出错误日志写到普通文件管理器不可见的 `Android/data/.../files/lilt/logs` → 新增 `finish_log_export`：Android 上先生成脱敏日志，再通过 `bern::platform::export_path` 写入已选 SAF 下载/导出文件夹（未选时回退媒体库 SAF 文件夹），结果显示可访问路径；未选 SAF 文件夹时提示到设置→存储选择并保留应用目录副本；关于页补充提示（影响范围：`lilt-backend`、`lilt-ui`；验证口径：Android `cargo check`、`bern check` 通过；**未在 Android 真机验证 SAF 写入与文件管理器可见性**）。
- [FIX-040] 安全审计 H-1/L-1：DNS 预检与实际连接地址不一致（Windows/Android 丢弃已验证地址）且应用自身 `app_https_get` 跳过 DNS 预检 → 直连传输统一为「一次解析+全部地址校验（显式 Fake-IP 策略）→ 固定 IP TCP + rustls，使用原始域名做 SNI 与证书主机名校验」，Windows 从系统 ROOT 证书库（`CertOpenStore`/`CertEnumCertificatesInStore`）、Android 从系统 `cacerts` 目录、Linux 从系统 CA bundle 加载根证书；Windows/Android 检测到静态系统代理/PAC 时保留 WinHTTP/HttpURLConnection 代理传输（仍做域名白名单、URL 解析与目标地址预检，代理端解析域名的信任边界在文档注明）；`app_https_get` 恢复公网 DNS 预检（影响范围：`lilt-lua/http.rs`、`lilt-lua/Cargo.toml`、`lilt-backend`；验证口径：离线测试/clippy/Android `cargo check` 通过；Windows 本机 `live_https_permission_smoke`（music.163.com，固定 IP 直连 rustls）`status=200` 通过；**未实测 Windows 系统代理路径、Android/Linux 真机路径，Windows proxy bypass 仍由平台代理决定解析**）。
- [FIX-041] 安全审计 M-1：`Cookie`/`Authorization`/`X-Api-Key` 可随任意白名单主机请求发出且 `CROSS_ORIGIN_STRIP_HEADERS` 为死代码 → `http.rs` 新增 `strip_cross_origin_credentials`：敏感头仅发送到插件首个显式网络主机所属 registrable domain 的主机，跨域时按 `CROSS_ORIGIN_STRIP_HEADERS` 剥离（影响范围：`lilt-lua/http.rs`、`lilt-lua/manifest.rs`；验证口径：`credential_headers_only_reach_the_primary_domain` 单测通过）。
- [FIX-042] 安全审计 M-2：198.18.0.0/15 fake-IP 无条件放行且环境变量回环代理/网卡推断不能证明实际透明代理 → 改为显式策略：默认 `deny`；设置→存储新增「允许 Fake-IP (198.18.0.0/15)」开关（持久化 `allow_fake_ip`，通过 `lilt_lua::set_fake_ip_allow_198_18` 生效）；环境变量 `LILT_FAKE_IP_POLICY=deny|configured|allow_all` 与 `LILT_FAKE_IP_RANGES=<CIDR,...>` 可配置 CIDR（configured 默认 198.18.0.0/15）；回环/私网/链路本地/CGNAT/组播/保留地址始终硬拦截；移除环境代理与 `/sys/class/net`、Win32 网卡检测的自动授权（影响范围：`lilt-lua/http.rs`、`lilt-protocol`、`lilt-backend`、`lilt-ui`；验证口径：`explicit_fake_ip_policy_controls_resolved_address_validation`、`fake_ip_range_is_allowed_as_proxy_resolution` 等单测通过；UI 开关待预览确认）。
- [FIX-043] 安全审计 M-3：`PUBLIC_SUFFIXES` 仅 10 项（`*.workers.dev` 等可被通配符授权绕过） → 扩充常见 gTLD、两级 ccTLD 与免费托管域（`workers.dev`、`pages.dev`、`github.io`、`vercel.app`、`netlify.app`、`cloudfront.net` 等），新增 `registrable_domain`/`primary_credential_domain` 供通配符校验与凭据域隔离复用（影响范围：`lilt-lua/manifest.rs`；验证口径：`manifest_auth_and_network_rules` 新增 `*.workers.dev`/`*.pages.dev`/`*.github.io` 拒绝断言与 `registrable_domain_and_credential_scope_use_public_suffixes` 通过）。
- [FIX-044] 安全审计 L-1：插件商店下载无完整性校验 → `parse_store_tree` 解析 git tree 的 blob SHA-1 并要求 40 位十六进制，`fetch_store_entries` 校验 `manifest.json`，`install_store_entry` 对每个下载文件校验 `git blob SHA-1` 后才写入暂存与原子替换（影响范围：`lilt-backend`、`lilt-backend/Cargo.toml` 新增直接依赖 `sha1 0.10`；验证口径：`store_tree_groups_plugin_files_and_rejects_unsafe_paths` 更新并通过；**仍为 GitHub 仓库/TLS 信任模型，无 tag 签名或已知-good hash 列表**）。
- [FIX-045] 安全审计 L-2：Lua 控制台可提交超长代码，需确认 Android 无 Intent 暴露控制台入口 → `run_lua_console` 限制输入 ≤64 KiB；核对生成的 `AndroidManifest.xml` 仅 `MainActivity`（LAUNCHER）exported=true，FileProvider 与 `BernPlaybackService` exported=false，且无控制台 Intent 入口（影响范围：`lilt-backend`、Android 清单生成结果；验证口径：编译/清单检查；未做 Android 真机测试）。
- [FIX-046] 安全审计 L-3：在线下载整曲缓冲到内存（最高 48 MiB）且 Windows 状态持久化替换失败时先删除旧文件可能丢失整份数据 → 在线下载改为 `download_media_stream` 直接流式写入临时文件+`sync_all`+原子替换，封面下载维持 4 MiB 上限；`state.json`/`recommendation.json`/插件 `storage.json` 写入改为临时文件同步后原子替换，失败不再删除旧目标；`stream_cache::atomic_replace` 移除失败时 remove+rename 数据丢失回退；新增 `runtime_limit_shrink_and_clear_respect_leases` 单测（影响范围：`lilt-backend`、`stream_cache.rs`、`recommendation.rs`、`lilt-lua/host.rs`；验证口径：离线测试/clippy 通过；**未做 Windows 崩溃注入与真实在线下载实测**）。
- [FIX-047] GitHub Release 发布说明只有「本版本要点」且混有旧边界描述 → CI `release` 作业的发布正文改为「功能更新」「Bug 修复」两个板块，补齐本轮 FIX/FEAT，删除“各平台成熟度不同，请按下方说明选择包；”，并把已过时的 Linux HTTPS/Android SAF 边界描述更新为当前实现（影响范围：`.github/workflows/multiplatform-beta.yml`；验证口径：仅发布说明文本与 YAML 编辑，未触发 CI）。
- [FIX-048] CI 构建提示 `rustls::crypto::ring::default_provider` 与 `ClientConfig::builder` 弃用警告 → `tls_config` 改为 `ClientConfig::builder_with_provider(Arc::new(ring_provider())).with_safe_default_protocol_versions()...with_root_certificates(roots)`，仅对离线依赖锁定的 ring provider 构造保留 `#[allow(deprecated)]`（影响范围：`lilt-lua/http.rs`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`platform_tls_config_loads_system_roots` 与 Windows 本机 `live_https_permission_smoke`（status=200）通过；未重新触发本地打包）。

## 2026-12-28 工作区与文档整理

**新增功能**
- 无。

**修复**
- [FIX-033] AGENTS.md/TODO.md 逐轮历史堆积、过时结论混杂，旧版发布归档、历史截图与本地预览占用工作区和上下文 → 把 `2026-12-27` 及更早的逐轮记录、旧工作树说明与历史基线归档到新建 `docs/HISTORY.md`，AGENTS.md/TODO.md 精简为当前事实/任务并修正过时结论（Linux HTTPS、Android HTTP、队列/推荐/缓存现状、项目路径 `Player`、测试基线）；删除旧版 `docs/BETA-RELEASE-0.2.0-beta.1.md` 至 `0.4.1-alpha.4.md` 归档、除最新 20261227 外的历史 `artifacts/` 截图、本地 `artifacts/release/` 暂存与旧 `vibe_images/` 预览；工作区历史压缩为单个初始提交（影响范围：`AGENTS.md`、`TODO.md`、`README.md`、`docs/`、`artifacts/`、本地忽略目录；验证口径：仅文档与文件整理，未改代码，未重跑构建测试）。

## 1. 硬约束与文档职责

- **唯一正式主线是 `lilt/`**：Rust 引擎 + Bern 0.7.1 生成的原生界面（WinUI 3 / XAML Islands），交付为不携带 Node.js、Chromium 或 WebView 的原生单二进制应用。
- 禁止用 Electron、Tauri/WebView2、PWA、Node 本地服务或 HTML 前端壳替代原生主线；旧 Node + Edge/Chrome 预览（原 `legacy-desktop/`）已移除，**不要重新接回构建或交付**。
- `.tools/` 是未入库的本工作区工具链（Rust / Cargo registry / Bern CLI / 短临时目录），是本地构建依赖，**不要删除**。实际工作区根目录是 `C:\Users\houmu\Documents\deepseek-harness\Player`（不是文档旧称“播放器”）。
- **路径长度硬约束（约 100 字节）**：启动/调试/打包原生应用时，**不要**把可执行文件、生成的 CLI、`LILT_DATA_DIR`、夹具库或 `TEMP`/`TMP` 放在长路径下。Bern IPC 套接字位于 `%TEMP%\bern-<16hex>\`，路径超过约 100 字节会导致实例启动后立即退出（exit 0、无控制通道）、`os error 10013` 或 CLI 报 `no running engine was found`；这不是应用崩溃。运行原生应用时统一把 stage、夹具和 `TEMP`/`TMP` 放到短 ASCII 目录（例如 `%LOCALAPPDATA%\Temp\sv`），启动后用随包 `bin\lilt.exe state` 确认实例存活。控件的套接字路径还追加 `\bern-<16hex>\<14hex>.windows.sock`，自定义 `BERN_IPC_DIR` / 短临时目录自身必须 ≤50 字节。
- **不要夸大能力**：Lua 支持只是 Lazer Lua API v1 的一个子集；Luau（mlua）不等价于 Lazer 使用的 Lua 5.3，不能称为“完整 Lazer 兼容”。只有经过真实原生构建、控件/UIA 操作或实测指标的项才可标 `[x]`；没做或没验证的写 `[~]`/`[ ]`，假设不得写成事实。
- **平台只保留通用接口，具体平台实现交给 Lua 插件**：登录（含二维码/Cookie）、收藏、歌词、取流、搜索等能力由插件 `describe` 声明与通用 operation 驱动；平台侧不得硬编码某个音乐平台的协议、URL 或网关优先级。新增能力先扩展通用接口与插件声明，再由各平台 Lua 插件实现。
- **闭源插件 `lazer.netease`（License: Private）不得复制进仓库或打进发行 ZIP**；仓库只提供从用户本机 Lazer 副本导入的脚本。
- **文档分工**：
  - `README.md`：人类向，只写项目级、相对稳定的定位与特点。不写当前测试版的特定环境与前提、某个 beta 才有的界面细节、版本验证摘要、工程实现、测试边界、发行产物或构建命令。
  - `AGENTS.md`（本文件）：AI 向的工程事实、能力/边界、构建测试基线与重启指引。
  - `TODO.md`：AI 向的任务列表（`[x]` 已实测、`[~]` 部分实现或缺验证、`[ ]` 未做）。
  - `docs/BETA-RELEASE.md`：当前版本验收记录；`docs/HISTORY.md`：历史逐轮记录归档（不默认加载）。

## 2. 当前版本基线（v0.4.2-beta1，2027-01-01）

- 当前发行标签：`v0.4.2-beta1`（`lilt/Bern.toml` 应用版本 `0.4.2-beta1`，验收见 `docs/BETA-RELEASE.md`）；历史版本序列：`v0.4.2-alpha.3`、`v0.4.2-alpha.1`、`v0.4.1-alpha.8`、`v0.4.1-alpha.7`、`v0.4.1-alpha.6`、`v0.4.1-alpha.5`、`v0.4.1-alpha.4`、`v0.4.1-alpha.3`、`v0.4.1-alpha.2`、`v0.4.1-alpha`、`v0.3.4-rc1`、`v0.3.3`、`v0.3.2-beta.2`、`v0.3.2-beta.1`、`v0.3.1`、`v0.3.0-beta.6`。平台：Windows x64、Linux x86_64/arm64、Android arm64；工具链：rustc 1.100.1 / cargo 1.100.1 / Bern 0.7.1。
- 当前能力摘要：本地曲库扫描与两级缩略图、专辑聚类/分页、队列分页与拖拽排序、全量歌词跟随、歌词三层视觉状态（FEAT-029）、确定性每日专辑推荐（FEAT-030，四类板块补齐）与播放队列意图/持久化（FEAT-031）、本地缺失封面/歌词自动在线补全（FEAT-034）、系统“打开方式”/外部文件直接播放、Android SAF 媒体库与下载/导出文件夹选择（无所有文件访问权限）、音频输出流断开自动重建、Lua 插件管理（启用开关、卸载、网络授权、商店哈希校验、控制台）、外部 `sulafat.netease`/`sulafat.bilibili` 插件、在线播放边下边播与完整缓存秒开（FEAT-027）、在线流缓存治理/运行时可调配额与清理（FEAT-032/033）、按 Lua 来源分组的远程歌单同步与按需曲目缓存（FEAT-053）、Windows/Linux/Android 直连固定 IP + rustls HTTPS 与平台代理传输（FEAT-028/FIX-040）、显式 Fake-IP 策略与存储设置、导出错误日志到 SAF、检查更新。
- 发行包由 `.github/workflows/multiplatform-beta.yml` 构建并发布到 GitHub Releases；本地 `artifacts/release/` 只是未入库暂存，可随时清理。

## 3. 架构与工程实现

### 3.1 工作区与主要组件

```text
Player/
├─ README.md                  人类向：项目介绍与特点
├─ AGENTS.md                  AI 向：工程实现、边界、构建测试基线（本文件）
├─ TODO.md                    AI 向：当前任务清单与下一步
├─ LICENSE                    GPL-3.0-or-later 官方 GPLv3 全文
├─ scripts/build-windows-beta.ps1   原生测试版构建/冒烟/打包脚本
├─ lilt/                      唯一正式主线（Rust + Bern）
│  ├─ Bern.toml               应用元数据、默认系统主题、IPC 通道、图标与资源
│  ├─ assets/sulafat.png      Sulafat 图标（V2 dark 1024 源图）
│  ├─ lilt-protocol/          页面、曲目、专辑、艺术家、歌单、队列、歌词、色板状态与命令契约
│  ├─ lilt-backend/           共享权威后端：扫描、封面/歌词/色板、搜索、收藏、歌单、队列、推荐、流缓存、音频控制、Lua 运行时
│  ├─ lilt-core/              Bern 协议适配层：缓存 Snapshot、发布 BackendEvent、转发命令
│  ├─ lilt-ui/                Sulafat 设计的 Bern 原生界面（52 个组件 / 3 个窗口）
│  └─ crates/                 lilt-domain / lilt-audio / lilt-lua（Lazer 风格运行时）
├─ examples/plugins/          Lua 插件示例（manifest.json + entry.lua）与接入边界说明
├─ docs/                      架构、当前版本验收、历史归档、Lua 参考、UI 规划、网易云插件文档
├─ artifacts/                 最新实测截图（20261227 批次；旧批次已清理）
├─ licenses/                  Bern 与 Fluent 图标许可
└─ .github/workflows/         多平台 CI 构建与发布
```

### 3.2 共享后端、Snapshot 与事件

- `lilt-backend` 持有曲库/队列/播放/歌单/推荐/流缓存/Lua 运行时等全部可变状态；`lilt-core` 只做 Bern 协议适配。持久化仍是 Backend 独占写入的 `state.json`，**没有 SQLite**。
- `lilt-protocol` 的状态类型为 `#[state] Snapshot`，含 `backend_revision: i64`；适配层在命令或 `wake` 后拉取新快照并生成 `BackendEvent::SnapshotPublished { revision }`。CLI `state` 外层 `revision` 是 Bern 自身快照发布计数；`values.backend_revision` 是共享后端的权威修订号（首次 `wake` 初始化持久化、音频 worker 与扫描计划，初始 `backend_revision` 可比 Bern 外层高一位）。前后端仍在同一原生进程内，事件是进程内日志。
- **系统“打开方式”/外部文件（FEAT-016）**：`lilt/Bern.toml` 的 `[[app.opens]]` 声明 `.flac/.mp3/.wav/.ogg/.oga/.m4a/.aac`；Windows 由 `setup.exe` 写入 `OpenWithProgids`/`Capabilities\FileAssociations` 与右键菜单。引擎在 `LiltEngine::wake()` 调 `bern::files::take_opened()`，经 `bern::files::file_path()` 转本地路径后调 `Backend::open_files`（只接受 `AUDIO_EXTENSIONS` 中存在的文件，加入会话 `opened_tracks`、替换队列并播放、跳转正在播放页）；`file:` 之外的 URL（如 Android `content:`）被忽略。

### 3.3 Lua 插件运行时（Lazer 风格子集）

- **清单/包**：Lazer schema 1 风格字段；**目录加载**，校验文件类型/数量（256）/大小（8 MiB 总量、2 MiB 单文件）/路径（200 字符）/软链接；允许包内 Lua 模块与文本资源；**不含 ZIP 安装器**。
- **运行时**：入口只执行一次，返回 `{ call = function(operation, args) ... end }`；每插件独立 Luau VM；默认 250,000 预算单位（每回调 interrupt 计 1）+ 40s 墙钟 + 64 MiB 内存，超时后惰性重建 VM 并保留 storage/log；数据边界拒绝函数、非法键、NaN、超深嵌套与超表。
- **离线 host**：`json/url/log/info/resource/storage/cookie/now/random_hex/sleep` 与 `crypto`（md5、sha1、sha256、hmac、AES-128/192/256 CBC+ECB + PKCS7、`rsa_modpow`、base64、xor、zlib）。
- **受限网络 host**：`host.http` 仅 `https://`，按 manifest `permissions.network` 匹配 host+port 白名单，敏感头（Cookie/Authorization/X-Api-Key 等）仅发往首个显式网络主机所属 registrable domain，跨域剥离；公网后缀表覆盖常见 gTLD/两级 ccTLD 与免费托管域；DNS 一次解析并校验全部地址（默认拒绝非公网，Fake-IP 采用显式策略：存储页开关放行 198.18.0.0/15，或 `LILT_FAKE_IP_POLICY=deny|configured|allow_all` + `LILT_FAKE_IP_RANGES` 配置 CIDR；回环/私网/链路本地/CGNAT 始终拒绝）；直连时用已验证的固定 IP 建 TCP + rustls（Windows 系统 ROOT 证书库 / Android 系统 cacerts / Linux 系统 CA bundle），以原始域名做 SNI 与主机名校验；Windows/Android 检测到静态系统代理/PAC 时走 WinHTTP/HttpURLConnection（代理端解析域名，仍执行白名单、URL 校验与本地地址预检）；禁自动重定向；请求体 2 MiB / 响应体 8 MiB；过滤头并拒绝 CRLF 注入；单次 40s 预算 + 30s 接收超时。`download_media` 是仅后端可用的受限下载入口（持久缓存准入上限 48 MiB、传输硬上限 512 MiB，下载流式写文件），支持流式回调 `download_media_stream`；`app_https_get` 仅访问应用固定域名（`api.github.com`/`raw.githubusercontent.com`），同样执行 DNS 预检。
- **仍未实现**：ZIP 安装器、socket/WebSocket/timer/player/UI/data 授权、`host.add_setting`、KRC 解密；`search/lyrics/stream` 之外的写入类 provider 操作未接 UI。`scan_plugins` 在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`。
- 参考取证与差距见 [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。

### 3.4 网易云/哔哩哔哩等外部插件接入

- **外部 clean-room 网关（不随 Sulafat 分发）**：`sulafat.netease`（provider `netease`，v0.2.1）与 `sulafat.bilibili`（provider `bilibili`，v0.1.1）位于独立仓库 `houmu05/sulafat-plugins`，本机工作区同级目录 `../sulafat-plugins`。Sulafat 仓库不内嵌/自动安装任何插件；用户把插件文件夹复制到 `%LOCALAPPDATA%\Lilt\plugins\`（或 `LILT_DATA_DIR/plugins/...`）后，在设置→Lua 插件启用总开关、重载并打开单插件开关。平台侧不硬编码平台协议/网关优先级：登录方式与能力按插件 `describe.providers[].auth` 声明，经 `gateway_supports_auth`/`account_gateway_index` 选择，多网关时账户页提供“登录平台”胶囊（FEAT-013/024）。插件商店经 GitHub tree/raw 列表安装（路径/扩展名/大小/ID 校验+原子替换）。`sulafat.bilibili` v0.1.1 声明 `favorites-as-playlists`：默认收藏夹与自定义收藏夹都通过 `playlists`/`playlistSongs` 作为远程歌单，默认收藏夹保留原名且不再进入「我喜欢」。
- **Lazer 后备**：`lazer.netease` 1.3.8 为闭源 `Private`，不得入库或进发行 ZIP。`scripts/install-lazer-netease.ps1` 只复制允许的 Lua/JSON/Markdown/文本文件，跳过 `.network-enabled` 与 `lua_plugin_data` 凭据；它是可选的本机导入方式。
- **音质与会员**：`sulafat.netease` 的 `describe()` 暴露 `qualities = { levels, labels, default: "exhigh", caps: { free: "higher", vip: "lossless", svip: "hires" } }`；会员由 `vip_info_v2` 按 `expireTime > now` 判定（`vipType=110` 黑胶 VIP 兜底），stream 请求封顶并按 cap→低逐级回退，`freeTrialInfo` 返回错误码 70。应用协议 `OnlineQuality`（Standard/Higher/Exhigh/Lossless/Hires）→ `Snapshot.online_quality` + `set_online_quality`，默认 `Exhigh`，设置→音频 `online_quality_picker`。
- **应用侧边界**：搜索页经插件搜索；只把规范化后的标题/歌手/专辑/时长/来源写入 `Snapshot.online_tracks`；播放走插件 `stream` + `<data>/streams/<provider>/` 缓存（FEAT-032 治理；缓存上限可在设置→存储调整并清理）；在线封面缓存 `<data>/covers/online_<id>.jpg` 并走色板提取；在线歌词取候选 `lrc` 交 `parse_lrc`。在线喜欢改为进入“我喜欢”页或会话刷新时按需同步（100/页翻页、页间 400ms、限流退避重试）；声明 `favorites-as-playlists` 的网关不参与该同步或本地喜欢写回，其旧在线喜欢缓存会在下次同步时清理，未声明能力的来源保持原行为（`sulafat.bilibili` v0.1.1 已声明）。本地曲目缺封面/歌词时经插件严格匹配（仅歌曲类搜索，精确标题优先、歌手冲突或时长差 >10s 拒绝）自动补全并缓存到 `covers/online_local_*` 与 `lyrics/online_local_*.json`，关闭 Lua 后隐藏。设置→账户页含二维码登录主卡片（`start_qr_login`/`cancel_qr_login`，约 2 秒轮询，状态 801/802/803/800/8821）、Cookie 备用卡片、检查会话/退出；`online_login` 只把 Cookie 转发给插件隔离 storage，不进入 Snapshot/事件/日志；`loginPassword/loginCaptcha/sendCaptcha/exportCookie` 已在插件内实现但未接界面。关闭 Lua/重载插件/切回本地搜索会清空在线结果；磁盘插件 storage 保留。
- **艺术家页在线聚合（FEAT-052）**：`open_artist(artist)` 打开艺术家页后，本地歌曲/专辑按 `artist_group_key` 匹配，同时后台对每个已启用的 search-capable 网关执行 `search`（`types: ["artists"]`）→ `artistSongs`/`artistAlbums` 分页（每页 100、各最多 10 页）→ 在线专辑卡点击后 `open_album` 走 `albumSongs` 分页；结果存入快照 `artist_online_status/has_artist_online_tracks/artist_online_tracks/has_artist_online_albums/artist_online_albums/detail_is_online/detail_online_status/has_detail_online_tracks/detail_online_tracks`，`AlbumCard` 新增 `online/source` 字段；在线歌曲播放沿用 `play_online_track`（按 `online_songs`→`artist_online_songs`→`online_album_songs` 查找）；搜索/插件重载/关闭 Lua 时由 `clear_online_results` 一并失效；艺术家页 UI 为横向滚动专辑条 + 本地/在线歌曲区（FEAT-052，用户已确认，`a291db8`）。

### 3.5 界面实现要点

- 播放模式：协议 `PlaybackMode` 写入 `Snapshot.play_mode`；`Shuffle → shuffle`、`RepeatOne → repeat.1`、`RepeatAll → repeat`、`Sequence → list.bullet`；默认模式 target 保留 `bar_mode`/`now_mode`/`settings_cycle_mode`，其他模式带后缀。圆角：`Button`/`IconButton` 基础 10，导航 11、卡片/设置 16、紧凑行 8、圆形播放 22。
- 动态强调色：解码当前封面→主色 HSL 归一化（饱和度 0.45–0.82、亮度 0.54–0.70）→ `accent`/`on_accent` 色板 → `WindowSet(palette:)`；无封面回退品牌 `#F0646C`。
- 布局档位：`[layouts] compact_below = 900`、`expanded_below = 1800`；桌面 `min_width: 1360`（恒走 expanded）、`min_height: 640`。compact（手机/窄窗）走 `mobile_shell`：页面滚动区 + 圆角迷你播放条 `mini_bar` + 悬浮 Dock `tab_bar` + `queue_sheet`（`BottomSheet`），各页有 compact 变体；FEAT-023 移动端改版含正在播放顶栏封面/歌词切换（`now_lyrics_view`、`now_show_lyrics`/`now_show_cover`）。medium 为 80px 图标导航栏。**compact 只有 `bern check` 编译校验，无真机实拍**。
- **正在播放页**：仅 `Page::NowPlaying` 时全幅主内容区，封面 `blur: 72` 铺底 + `surface.canvas` 0.72 遮罩 + `accent` 0.07 薄染；expanded 左列 400 宽封面/信息/控制，右列 600 宽大字歌词；medium/compact 为单列；无当前曲分支也保留 `ScrollView`。底栏 `bar_open_now` 封面入口进入正在播放页。
- **歌词（FEAT-029，预览已确认）**：`LyricLine.distance`（0 当前、±1 上下句、其余）、`set_lyrics_browsing(browsing)`/`follow_lyrics()`；后端手动滚动暂停跟随、结束 3 秒冷却后自动恢复并重新居中；UI 整行按层级 `opacity` 平滑过渡（1.0/0.75/0.42），当前行 secondary/accent 双层交叉淡入 + `lit` 逐字填充；四个 `ScrollView` 使用 `scroll_to`/`scroll_key`/`anchor: 0.5`/`browsing` 平滑居中。
- **首页推荐（FEAT-030）**：四张封面拼图式推荐卡片（近期常听/重温经典/你的收藏/探索发现），`play_recommendation_group(category)` 播放该组专辑并记 `QueueOrigin::Recommendation`；旧 Hero 与每日推荐 8 首已移除（Hero 字段保留在协议/后端）。
- **设置与关于页**：设置总览两列卡片 + 分组页；外观页含外观模式、无边框窗口开关 `borderless_window_toggle`、退出最小化 `minimize_on_exit_toggle`（Android 隐藏）；音频页音量/在线音质/播放模式/音频输出；存储页目录选择（Android 为 SAF 文件夹选择 `pick_folder` + `rescan_folder_android`，另可设 SAF「下载与缓存导出文件夹」供下载与日志导出；桌面输入路径）+ 在线缓存上限 Picker/占用文案/清理在线缓存 + Fake-IP 代理开关；Lua 插件页含总开关、每插件开关/网络授权按钮/卸载、插件商店（Git blob SHA-1 校验）与 Lua 控制台（`/help`、`/clear`、`/logs`，输入上限 64 KiB）；关于页保留标题、版本、平台行与 `about_check_update`、导出错误日志（Android 写入 SAF 文件夹）。无边框窗口 `chrome: borderless` + `window_titlebar` + 窗口控制（最小化/最大化/关闭）与 `exit_prompt` 询问窗；正在播放页本地曲目隐藏下载按钮，列表行尾部收藏/更多按钮使用固定宽度列。
- 搜索框 `TextInput` 仍是 Bern 原生默认小圆角（Bern 0.7.1 无圆角属性，用户选择保持跨平台一致）。
- **DSL 坑（Bern 0.7.1）**：`width: fill` 仅 Button 支持（Column/Row 报错）、`ScrollView` 没有 `height`（用 `Stack(height:)` 包）、元素语法是 `{ children } => action`、同一控件在 `Adaptive` 两个分支可复用 id 但普通 `if` 分支内不可、`pick:` 必须绑定 `MediaSource` 会话草稿字段、行内 `Switch` 需 `label_hidden: true`（Android 上否则渲染全宽行）、图标必须在 WinUI 图标集内（`terminal` 不存在，用 `keyboard`）、flyout 最小宽度 240 DIP。

### 3.6 数据目录与环境变量

- 数据目录：桌面 `%LOCALAPPDATA%\Lilt`；非 Windows 依次 `XDG_DATA_HOME/lilt`、`$HOME/.local/share/lilt`、`.lilt-data`；Android `external_files_dir()/lilt`；`LILT_DATA_DIR` 始终优先并重定向整个目录；`LILT_LIBRARY_DIR` 覆盖默认音乐文件夹，非 Android 默认音乐文件夹按 `XDG_MUSIC_DIR` → `user-dirs.dirs` 的 `XDG_MUSIC_DIR` → `$HOME/Music` 解析并优先已存在目录（Linux 本地化目录与 Flatpak `xdg-music` 授权）。
- 目录内容：`state.json`（收藏/加入与收藏时间/最近播放/歌单/远程歌单与来源状态 `remote_playlists`/`remote_playlist_sources`/音量/外观/在线音质/播放模式/队列 `queue_tracks/queue_origins/queue_current/play_mode/queue_touched_at`/上次扫描文件夹/插件开关与网络授权/账户网关/退出最小化/无边框窗口/缓存上限 `cache_limit_mb`/Android SAF 下载文件夹 `download_folder`/Fake-IP 开关 `allow_fake_ip`/保留重复哈希 `kept_duplicate_hashes` 等；临时文件同步后原子替换，解析失败备份 `state.json.corrupt-*`）、`recommendation.json`（确定性每日推荐与曝光历史，不写 SQLite）、`diagnostics.report.txt`（导出错误日志；Android 成功导出到 SAF 时删除应用目录临时副本）、`covers/`（含 `online_*.jpg` 与本地曲目在线补全 `online_local_<key>.<ext>`）、`lyrics/online_local_<key>.json`（本地曲目在线补全歌词）、`plugins/`、`plugin_data/<id>/storage.json`、`lua.enabled`。
- **可再生缓存目录（FIX-056）**：`cache_root()` 优先 `bern::storage::cache_dir()`（Android 为应用内部 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`、Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`），`LILT_DATA_DIR` 重定向时落在 `<data>/cache`；其中含 `streams/<provider>/<request-key>.<variant-key>.<suffix>` + sidecar `.meta`（FEAT-032/033：SHA-256 稳定键、状态 Writing/Complete/Invalid、默认配额桌面 512 MiB / Android 256 MiB 可在设置调整（256 MB–4 GB）、LRU、租约、取消、启动恢复清理，跳过 `streams/saf`）、`spool/<provider>/<nonce>.<suffix>`（非持久化临时）、`streams/saf/`（Android SAF 播放缓存；上述三目录均随缓存根目录迁移）。启动时删除旧 `<data>/streams`、`<data>/spool`；缓存文件被系统清理后 lookup/prepare/clear/LRU 会回收失效条目并归零账目。
- **Android SAF**：通过系统文件夹选择器（`content://.../tree/...`，自动 `takePersistableUriPermission`）选择媒体库，无需 `all_files_access`/`MANAGE_EXTERNAL_STORAGE`：`LiltDraft.picked_folder: MediaSource` 经 `Button(pick:, files: "folder")` 返回，动作 `scan_document(folder: MediaSource)` 进入 `begin_scan`；tree URI 持久化在 `state.json` 的 `library_folder`；扫描用 `bern::files::walk` + `bern::files::open` 交给 lofty，播放时 `materialize_document` 流式复制到 `<data>/streams/saf/<hash>.<ext>`；SAF 下载导出暂不支持。设置/首页文案用快照 `platform_label` 与运行时 `data_dir`。
- Lua `storage` 按插件隔离、1 MiB 上限；未声明 permission 时读静默、写报错。

### 3.7 许可证

- **项目许可**：除 `licenses/` 与其它另有声明的第三方材料外，Sulafat / 天琴原创代码与文档采用 **GPL-3.0-or-later**（SPDX 统一写 `GPL-3.0-or-later`，不要写成 `GPL-3.0`/`GPL-3.0+`/`GPL-3.0-only`）。根 `LICENSE` 是 GNU GPL v3 官方全文（35,149 字节）。
- `lilt/Cargo.toml` `[workspace.package]` 设 `license = "GPL-3.0-or-later"`，7 个自有成员包继承并保持 `publish = false`；Bern 0.7.1 的 `Bern.toml` schema 没有 `license` 字段，不要往 `[app]` 塞未知键。
- 第三方保持原许可（`licenses/*`、`THIRD-PARTY-NOTICES.md` 等）；闭源 `lazer.netease` 不复制进仓库或发行包。

## 4. 当前本地能力

- **本地曲库**：扫描“音乐”文件夹或任意文件夹，支持 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；读取标题、艺术家、专辑、时长、采样率、位深、曲目号与年份；中文拼音全拼/首字母搜索；分页（50 首/页、专辑与艺术家 30 张/页）；两级缩略图 384/768px 后台缓存；同大小文件按 SHA-256 检测内容相同的重复歌曲并在设置→存储保留或移入回收站。
- **本地封面与歌词**：内嵌封面缓存、同名 `.lrc`/内嵌歌词（多时间戳、逐字标签清理、UTF-8/UTF-16 BOM）；三层视觉状态与居中滚动跟随（FEAT-029）。
- **推荐与队列**：确定性每日 8 张专辑推荐（四类各 2 张，本地行为评分 + 队列意图，`recommendation.json` 持久化）；队列来源 `QueueOrigin` 与跨会话持久化（FEAT-030/031）。
- **我喜欢与最近播放**：收藏持久化、最近播放去重、完整播放度记录。
- **在线能力**：外部插件提供搜索/歌词/取流/音质选择/二维码与 Cookie 登录；边下边播（约 10 秒预缓冲）与完整缓存秒开 + FEAT-032 流缓存治理；Linux HTTPS / Android JNI HTTPS。
- **Lua 插件**：设置→Lua 插件含启用开关、重载、网络授权、商店、控制台、卸载；示例在 [`examples/plugins`](examples/plugins)。

## 5. 当前边界与未验证（v0.4.2-beta1）

- **在线能力依赖外部插件**：应用默认不随包分发任何在线插件；纯本地模式不发起在线请求；本地与在线结果未做统一来源去重；写入类操作（歌单增删改/收藏/评论/推荐等）仍只暴露给插件，未接 UI，界面只接公开搜索、歌词、取流、登录与远程歌单只读同步。
- **登录与凭据**：真实二维码扫码端到端登录与会话识别未做完整联网实测；VIP/SVIP 音质提升仅由插件层联网探针验证，应用内下载/播放页未重新点击复查；短信/密码/导出 Cookie 未接界面。
- **流缓存与在线播放**：FEAT-032 的 `stream_cache` 仅单测与编译验证，**未在原生窗口/真实在线音源实测**首播、缓存秒开、切歌取消、配额驱逐、租约释放删除时序与 Android `statvfs`/文件句柄；未重跑 `bern check` 与 release 打包；FIX-056 将 `streams`/`spool`/`streams/saf` 迁至平台缓存目录并清理旧目录，FIX-057 拆分持久准入 48 MiB/传输硬上限 512 MiB、FIX-058 补齐 ETag/Last-Modified/`If-Range` 续传校验，均未在真实长曲/断流注入或 Android 真机验证。在线曲目不跨重启续播、不参与本地搜索/本地歌单（仅远程歌单缓存元数据与曲目引用）；seek 到未下载位置等待顺序下载（无 Range 续传）；降级音质需 resolve 后按 `(requested,actual,suffix)` 精确复用；快路径仅接受 `actual_quality==requested_quality`。
- **外部文件打开（FEAT-016）**：需重新安装新版本 `setup.exe` 才会写入文件关联（便携 ZIP 不注册）；只消费 `file:` URL（Android `content:` 未接入）；外部文件仅会话保留；未做原生安装/点击实测。
- **歌词视觉状态（FEAT-029，预览已确认）**：仅单测、`cargo check`/双端 `bern check`、Windows release 构建与静态预览图 `vibe_images/sulafat-now-playing-lyrics-states-preview.png` 验证，**未在原生窗口/Android 真机实测滚动动画、暂停恢复与布局**。
- **网络与平台**：`host.http` 直连为固定 IP + rustls（Windows 系统 ROOT 证书库 / Android `cacerts` / Linux 系统 CA bundle），Windows/Android 静态系统代理或 PAC 时走 WinHTTP/HttpURLConnection（代理端解析域名，属信任边界；Windows proxy bypass 仍可能导致平台直连）；Fake-IP 默认拒绝，需在设置→存储打开 198.18.0.0/15 或通过 `LILT_FAKE_IP_POLICY`/`LILT_FAKE_IP_RANGES` 显式配置；Linux 传输仅在 WSL 单测/live 与 Windows 本机 live 冒烟验证，**未在 Linux 桌面应用内构建与播放实测**，且 Linux 仍不支持 `HTTPS_PROXY`；Android 直连 rustls 与 JNI `ProxySelector` 检测只通过编译校验，**未真机实测**。
- **Android / 真机未验证**：`bern check --target android` 与 Android Rust check 通过、无 `MANAGE_EXTERNAL_STORAGE`，但真机/模拟器安装、竖屏 compact 布局、系统返回手势、SAF 文件夹选择/持久授权/递归扫描/播放缓存/下载与日志导出（只有 `file://` 替身单测与编译校验）、音频输出流断开自动重建、在线 JNI/rustls 传输与登录同步均**未真机实跑**；Android `content:` URI 的外部打开未接入；「我喜欢」行布局修复、Fake-IP 开关、存储页新增控件与「重复歌曲」面板**待预览确认**；Android 去重仅支持检测与保留，移入回收站不支持。
- **重复歌曲去重边界**：扫描仅对同大小文件计算 SHA-256（先按大小分组）；保留决策按内容哈希持久化在 `state.json` 的 `kept_duplicate_hashes`；Windows 隔离实例已用 CLI 实测 `SHFileOperationW` 回收站移动成功，UI 确认弹窗按钮未实点；Linux XDG Trash 仅编译与编码单测校验，Android 仅支持检测/保留；设置→存储新增面板预览 `vibe_images/sulafat-storage-duplicates-preview.png` **待用户确认**。
- **Linux 已知崩溃边界**：Flatpak 0.4.1-alpha.6 报告 3 次 SIGSEGV 根因为 Bern GTK 后端 `LazyGrid`/`LazyRow` 延迟销毁与父控件 finalize 的生命周期缺陷；本仓库已 vendoring 修补版 `lilt/vendor/bern-gtk`（`dispose()` 清理残留子控件），由 `scripts/linux-cargo-wrapper.sh` 在生成的 GTK glue 清单注入 `[patch.crates-io]`（FIX-063 修正为匹配 Bern 规范化后的 `[dependencies.bern-gtk]` 清单，Linux 构建步骤并断言补丁已写入；此前 FIX-054 起 CI 实际从未注入）；WSL Debian 已实测修补版构建、`on_a_display` 回归测试与 WSLg 运行无警告（未修补对照可复现 `Finalizing BernLazyGrid` + 段错误）；**已发布的 `0.4.2-alpha.1` 及更早 Flatpak 仍使用 crates.io 未修补 `bern-gtk`，重建后的 Flatpak bundle 尚未实际构建/实机复测**；Flatpak 入口/托盘/GNOME 50 打包修复仅 YAML 校验，未实机构建验证。
- **本轮新增边界**：本地缺失封面/歌词自动补全仅在播放该本地曲目时触发后台匹配（未做全库批量预取），匹配规则仍为启发式（无歌词内容校验），关闭 Lua 隐藏但不删除磁盘缓存；FIX-060 仅歌曲类搜索、瞬时限流/空响应退避重试与错误提示区分，FIX-061 终止启动自动同步在线喜欢并加页间限流，均只通过单测与插件 live 冒烟，**未重建 Windows 安装实例实测限流恢复，未在原生窗口复查我喜欢页同步，未在 Android/Linux 或 `sulafat.bilibili` 实测**；Windows 隔离实例已用真实 `sulafat.netease` 插件实测按需补全封面与歌词（FIX-055 分页/专辑查询回退）；在线喜欢翻页未用真实账号验证；插件商店校验的是 GitHub tree 的 git blob SHA-1（无 tag 签名或已知-good 列表）；流量下载/状态崩溃注入未实测；存储页 UI 新增控件与正在播放大按钮隐藏**待用户预览确认**。
- **Lua 子集**：不是完整 Lazer：无 ZIP 安装器、socket/WebSocket/timer/player/UI/data 权限、`host.add_setting`、KRC；Luau 与 Lua 5.3 语义不等价；`scan_plugins` 同步执行无独立 worker/崩溃隔离。
- **外观与 DPI**：浅色/深色/跟随系统已发布；Bern 0.7.1 无运行时 UI 缩放/字号缩放 API，系统 DPI 自动跟随；搜索框为原生小圆角；系统字体。
- **发行**：Windows `setup.exe` 未签名（SmartScreen 可能提示）；无自动下载安装更新；Android 自 v0.3.2 release 签名，旧 debug 包升级需卸载重装。
- **性能与 UI 限制**：首次扫描逐个解析标签，无曲库索引缓存与进度百分比；列表未虚拟化；本地无歌词歌曲在线歌词查找与插件商店未做全量真实联网回归；多个历史 UI 变更仅编译/模拟验证（见 `TODO.md`）。
- **打包冒烟**：`artifacts/release/` 未入库可清理；打包脚本冒烟前需 `TEMP`/`TMP` 为短合法 Windows 路径且本机无运行中的 Sulafat 实例（Bern 单实例互斥锁全局 `Local\Bern.dev.lilt.player`）。

## 6. 构建、运行与调试

### 6.1 环境与一键打包

环境：Rust 1.100.1、Bern 0.7.1 CLI、MSVC 生成工具；工作区工具链在 `.tools/`（未入库），脚本自动优先使用。本地 registry 缓存完整时保持离线（`CARGO_NET_OFFLINE=true`）。

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\Player"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

- 脚本默认版本标签 `0.4.2-beta1`（应用版本从 `lilt/Bern.toml` 读取）：Rust 单元测试 → `bern check --target windows` → `bern build --target windows --release` → 组装便携目录 → 隔离数据目录冒烟（3 首 WAV 夹具、进度推进、暂停/继续、随机模式、Lua 启停、截图）→ ZIP + `.sha256`。同名发布拒绝覆盖；改 `-Version` 或先清理旧产物。**脚本含中文字面量，必须保持 UTF-8 with BOM 与 CRLF**；不能用 Git Bash 默认 `/tmp` 作 `TEMP`（需传短 Windows 路径如 `TEMP='C:\Users\houmu\s3' TMP='C:\Users\houmu\s3'`）。

### 6.1a 跨平台 GitHub Actions 构建

- 公开仓库 `github.com/houmu05/sulafat`；工作流 `.github/workflows/multiplatform-beta.yml`（`workflow_dispatch` 或 `v*` tag 触发）。`release` job 汇总产物生成 `SHA256SUMS.txt` 并创建/更新预发布 `v<version>`。
- **Android STL**：`lilt/Bern.toml` `[targets.android]` 必须保持 `cxx_runtime = true`，否则 `libbern_app.so` 缺少 `libc++_shared.so` 启动崩溃；Android CI 解包 APK 用 NDK `llvm-readelf -d` 检查 DT_NEEDED 闭包。
- **Bern glue 版本锁定**：CLI 固定 0.7.1，glue Cargo.toml 的 `^0.7.1` 会被解析到 0.7.3（Bern 0.7.2 增加必填 `window_drag` 导致 Header 不匹配）；CI 用 cargo wrapper 把 `lilt/target/bern/**` glue 的 `^0.7.1` 改为 `=0.7.1`（不要改 `--manifest-path` 斜杠）；Linux 与 Android 的 wrapper 现统一调用 `scripts/linux-cargo-wrapper.sh`，其中 Linux GTK app 清单（Bern `modules::configure` 会重写为 `[dependencies.bern-gtk]` 分表格式）会追加 `[patch.crates-io] bern-gtk = { path = "<repo>/lilt/vendor/bern-gtk" }`（修复 FIX-054/FIX-063），Linux 构建步骤显式把 shim 置于 `PATH` 最前并断言补丁已写入；本地 Linux 构建需使用同一脚本作为 cargo shim 或设置 `LILT_REAL_CARGO`。Windows 在 `bern check/package` 前复制仓库内 `packaging/windows/{glue,tools}-Cargo.lock`（`bern* v0.7.1`）。升级 Bern 时 CLI、`BERN_VERSION`、glue 与 `lilt/vendor/bern-gtk` 一起改。
- **Android versionCode（FIX-070）**：Bern 0.7.1 原生 `version_code()` 忽略预发布后缀（`0.4.2-alpha.3`/`0.4.2-beta1` 都是 402），不能用于预发布升级；`scripts/linux-cargo-wrapper.sh` 在 Android glue 编译时调用 `scripts/patch-android-version.py` 重写 `target/bern/android/project/app/build.gradle.kts`（该工程在 `bern package` 阶段才生成，CI 在 `bern package` 后 `--check` 并用 `aapt2 dump badging` 断言 APK），不要手工改生成工程。新增预发布/稳定版本时脚本会按 `versionName` 自动算码；本地通过 Gradle 直接打包也必须经过该脚本，否则仍是 402。
- **release job 的 gh**：`cd upload` 后无 `.git`，需 `GH_REPO` 或 `gh release ... -R "$REPO"`。
- 工具链：CI 从 `AimesSoft/Bern` v0.7.1 下载 CLI；Rust `1.100.1`；Gradle 9.5.0（AGP 9.3.3 要求，wrapper 9.4.0 失败）、JDK 21、Android SDK `platforms;android-37.0`、`build-tools;37.0.0`、`ndk;29.0.14206865`。
- 产物：Windows x64 `setup.exe` + 便携 ZIP（`installer = "exe"`，每用户安装到 `%LOCALAPPDATA%\Programs\Lilt`，含卸载器与 HKCU 文件关联；CI 冒烟 CLI `--help` 与 GUI 体积）；Linux x86_64/arm64 `.tar.gz`/`.deb`/`.flatpak`（GTK 4.14 / libadwaita 1.5，依赖 `libsoup-3.0-dev`、`libdbus-1-dev`、gstreamer 等；Flatpak 基于 `packaging/flatpak/dev.lilt.player.yml` + GNOME 50 SDK，图标上限 512×512；默认命令 `sulafat` 指向 GUI，`lilt` 保留为 CLI）；Android arm64 APK。
- **Android release 签名（v0.3.2 起）**：密钥库 `C:\Users\houmu\sulafat-keystore\sulafat-release.p12`（alias `sulafat-release`，RSA-2048，证书 SHA-256 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`），**绝不提交**；GitHub secrets `ANDROID_KEYSTORE_B64`/`ANDROID_KEYSTORE_PASSWORD`/`ANDROID_KEY_ALIAS`/`ANDROID_KEY_PASSWORD`；CI 用 `apksigner verify --print-certs` 比对指纹，不符即失败；secret 缺失回退 debug。**keystore 或密码丢失 = 无法再发可覆盖升级更新，必须离线备份**。

### 6.2 手工调试命令

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\Player"
$tools = "$root\.tools"
$env:RUSTUP_HOME = "$tools\rustup"; $env:CARGO_HOME = "$tools\cargo"
$env:TEMP = "$tools\tmp"; $env:TMP = "$tools\tmp"
$env:CARGO_NET_OFFLINE = 'true'
$env:PATH = $env:PATH.Replace('"','') + ";$tools\cargo\bin;$tools\bern-cli"
cd "$root\lilt"

cargo test --locked --offline --workspace
& "$tools\bern-cli\bern.exe" check --target windows
& "$tools\bern-cli\bern.exe" build --target windows --release

# 运行构建产物前：应用与 CLI 都复制到短 ASCII 目录；TEMP/TMP 也不要太长
$env:LILT_DATA_DIR = "$tools\tmp\dev-data"
$env:LILT_LIBRARY_DIR = "$env:USERPROFILE\Music"
Start-Process "$root\lilt\target\bern\windows\Lilt\lilt.exe"

# 另一个终端驱动它
$cli = "$root\lilt\target\bern\windows\bin\lilt.exe"
& $cli state
& $cli lilt play-first        # 协议命名空间是 lilt，内置命令不需要前缀
& $cli lilt go --page Library
& $cli lilt set-library-tab --tab Favorites
& $cli ui inspect
& $cli ui activate --target sidebar.nav_now
& $cli window screenshot --output "$tools\tmp\shot.png"
```

- CLI 细节：内置命令 `state`、`ui …`、`window …`、`catalog`、`sessions`；协议命令带命名空间 `lilt ...`。`state` 输出 `{revision, values}`；`ui inspect` 的 `target` 是真实挂载控件语义标识。`bern check` 编译基线 52 components / 3 windows（windows 与 android 相同）。
- 应用 exe 与生成 CLI 都要从短 ASCII 目录运行；控制套接字路径限制见 §1。`cargo test --locked --offline -p …` 可用（本地 registry 缓存完整时）；`cargo fmt --all`。
- 演示请自备本地曲库（旧演示库已移除）；打包冒烟自建 3 首 WAV 夹具，不触碰个人曲库/个人状态目录。

### 6.3 当前发行产物（v0.4.2-beta1）

- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta1>（prerelease，CI 产物待 tag 推送后构建）；验收与限制见 `docs/BETA-RELEASE.md`。
- 资产：Windows x64 `setup.exe` 与便携 ZIP；Linux x86_64/arm64 `.deb`/`.flatpak`/`.tar.gz`；Android arm64 APK；每个文件附 `.sha256` 与 `SHA256SUMS.txt`。
- 本地 `artifacts/release/` 只是临时暂存（未入库、可清理）；发行以 GitHub Release 与 CI 产物为准。

## 7. 测试与验证口径

- 当前基线（v0.4.2-beta1 / FEAT-054 后）：离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（audio 5、backend 115、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0 并注明原因；仅上游 duplicate 告警）通过；双端 `bern check`（52 components / 3 windows）与 Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`：`CC_aarch64_linux_android`/`CXX_aarch64_linux_android` 指向 `aarch64-linux-android28-clang.cmd`、`AR_aarch64_linux_android=llvm-ar.exe`、`CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` 同 clang wrapper）通过；Windows release 重构建 + 隔离实例用通用 Lua 夹具源与真实插件验证远程歌单、艺术家页与紧凑端界面（见 FEAT-052/053/054）。Windows live HTTPS 冒烟与真实在线账号歌单同步保持为未验证/历史记录。
- 真实插件 live 测试：`LILT_NETEASE_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_netease -- --ignored --nocapture`；`LILT_BILIBILI_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`；网络/Schannel 需要正常权限进程。测试**不得打印 Cookie、完整签名 URL 或请求头**；不要读取 Lazer 的 `lua_plugin_data`。
- 完成口径：没有原生构建、真实控件/UIA 操作、包体/内存实测，不写“已完成”；未验证项写进 `TODO.md` 与 §5。界面截图放 `artifacts/`（只保留最新批次或按需清理）；冒烟与测试使用独立临时数据目录和短 ASCII 路径。
- 许可证核验口径：`LICENSE` 为 GPLv3 官方文本（35,149 字节，SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`），`cargo metadata --no-deps` 中 7 个 workspace 包许可均为 `GPL-3.0-or-later`。历史验证细节见 `docs/HISTORY.md`。

## 8. 上下文重启后的第一件事

1. 先读本文件、[`TODO.md`](TODO.md)、当前 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；需要时再读 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)、[`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)、[`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)、[`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。**不要默认读取 `docs/HISTORY.md`**（仅在需要追溯旧变更时检索）。
2. 在 `lilt/` 设置 `.tools` 工具链环境（§6.2），先跑 `cargo test --locked --offline --workspace`（基线 186 passed / 4 ignored），再按需 `bern check --target windows` / `--target android`（52 components / 3 windows）与 `bern build --target windows --release`。`scripts/build-windows-beta.ps1` 默认标签 `0.4.2-beta1`，同名发布会拒绝覆盖；脚本必须保持 UTF-8 with BOM。
3. 开发调试：按 §6.2；应用与 CLI 从短 ASCII 目录运行，启动用 `UseShellExecute=false`；TEMP/TMP 不要过长。不要删除 `.tools/`。
4. **下一步**：源码主线仍是 `lilt/` Rust + Bern 原生单二进制（无 WebView/Chromium/Node）；不把 Lua 子集称为“完整 Lazer 兼容”，闭源插件源码严禁打进包。当前任务见 [`TODO.md`](TODO.md)（含等待用户决定外观 DPI 与播放引擎方向、Android 真机验证、真实账号联网回归等）。

## 9. 文档与历史归档索引

- [`TODO.md`](TODO.md)：当前任务清单、下一步与已确认产品边界。
- [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)：当前 `v0.4.2-beta1` 发布的变更、CI/产物、已知限制。
- [`docs/HISTORY.md`](docs/HISTORY.md)：`2026-12-27` 及更早的逐轮更新记录、旧工作树说明、历史实测基线与 TODO 历史（不默认加载）。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：共享后端架构设计记录（早期时点细节，当前状态以本文件为准）。
- [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)：Lazer Lua API v1 取证、差距与当前子集边界。
- [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)：颜色、圆角层级、字阶、布局、交互原则与路线图。
- [`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)：网易云插件来源/授权、安装、host 依赖、界面/播放接入与安全边界。
- [`docs/ADR-001-DAEMON.md`](docs/ADR-001-DAEMON.md)：Backend Daemon ADR（Phase 1 状态）。
- Repo Wiki 生成计划：`.qoder/repowiki/wiki_plan.yaml`（本地未入库）；本地尚未生成可列出的 Repo Wiki 页面，需在 Qoder 知识中心重新生成。
