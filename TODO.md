# Sulafat / 天琴 — 原生主线 TODO

> 主线：`lilt/`（Rust + Bern 0.7.1，Windows x64 便携原生应用）。
> 旧 Node + Edge/Chrome 预览（`legacy-desktop/`）已于 2026-12-27 移除，不再扩展或交付。图例：`[x]` 已实测；`[~]` 部分实现或缺验证；`[ ]` 未做。
> 验证证据与截图见 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)。
> 本文件与 [`AGENTS.md`](AGENTS.md) 供 AI 阅读：工程实现、本地能力与实测基线、当前边界、构建/测试命令和上下文重启指引在 AGENTS.md；这里只记任务与验证记录。[`README.md`](README.md) 只保留给人类看的项目介绍与特点。

## 2026-12-27 发布 v0.4.1-alpha.5

- [~] **发布 `v0.4.1-alpha.5`**：`lilt/Bern.toml` 应用版本、`.github/workflows/multiplatform-beta.yml` 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.1-alpha.5`；`docs/BETA-RELEASE.md` 归档为 `docs/BETA-RELEASE-0.4.1-alpha.4.md` 并刷新本版记录；汇总 `FEAT-026`–`FEAT-032` 与 `FIX-029`–`FIX-032`。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo test --locked --offline --workspace` **151 passed / 4 ignored**、`cargo deny check`、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core` 通过；**未重跑本地 bern check/打包与原生在线缓存实测，CI 产物待 tag 推送后构建**。

## 2026-12-27 在线流式缓存治理 V1（稳定键/Sidecar/配额/LRU/租约/取消/Spool）

- [~] **[FEAT-032] Stream Cache Governance V1**：新增 `stream_cache.rs`，SHA-256 稳定 Request/Variant key、`streams/<provider>/<req>.<var>.<suffix>` + sidecar `.meta`（Writing/Complete/Invalid）、Windows `MoveFileExW`/Unix rename 原子替换；快速命中（actual==requested）与 resolve 后精确匹配；配额（桌面 512 MiB/Android 256 MiB、单曲 48 MiB 预留、90% LRU 驱逐、`Reserve=clamp(2%,128MiB,512MiB)`、Windows/Unix 磁盘空间查询与注入）、RAII 租约（下载 `.part`/播放完整缓存/Spool，`AudioEvent::SourceReleased` 后释放）、取消令牌与 `Running→Committing` 提交仲裁（切歌/清空队列/插件变更/drop 取消，`StreamGate::cancel` 静默结束）、Session Spool（`<data>/spool`，配额/空间/并发/no-store/session 策略回退）、后台恢复扫描清理损坏/孤儿/旧版 `.done` 缓存且跳过 `streams/saf`；`docs/LAZER-LUA-REFERENCE.md` 补充 `cachePolicy`。验证：`cargo test --locked --offline --workspace` **151 passed / 4 ignored**（backend 85、audio 5 等）、fmt/clippy/deny、Android `cargo check` 通过；**未原生实测在线播放/切歌取消/插件禁用/驱逐/续传（V1.1 未做 Range 续传），未实测真实响应 `cachePolicy`/`no-store`，未重跑 bern check/release**。
- [~] **[FIX-032] 在线缓存无限增长/切歌不停/降级音质误命中**：替换旧目录扫描与 `.done` 前缀匹配，改为双路径音质匹配、配额/LRU、取消与提交仲裁、租约保护及旧缓存迁移清理；验证同 FEAT-032；**未原生实机复核**。

## 2026-12-27 本地每日专辑推荐引擎与播放队列短期意图/持久化（已确认，原生复核通过）

- [x] **[FEAT-030] 确定性每日 8 张本地专辑推荐**：新增 `lilt-backend/src/recommendation.rs` 与独立 `recommendation.json`；评分 `0.30R+0.25F+0.20D+0.15C+0.10E`、四类各 2 张可补位、本地日期+持久化种子加权无放回抽样、同日固定缓存、实际曝光历史（今日禁止/1–2 天 ×0.25/3–6 天 ×0.5/7–13 天 ×0.75/≥14 天 ×1）、冷启动艺术家多样性、7 天新导入加权、`excluded_albums` 预留、80%/播完完成度统计；首页改为四张封面拼图式推荐卡片（近期常听/重温经典/你的收藏/探索发现，顶部两类专辑封面网格、底部类别标题/说明与两条专辑+推荐理由；移除 Hero UI、原每日推荐歌曲列表与 `play_daily`，新增 `play_recommendation_group(category)` 点击卡片播放该组推荐专辑）；预览图 `vibe_images/sulafat-daily-album-recommendations-preview.png`（已确认）。验证：干净工作树离线测试 **126 passed / 3 ignored**（当前工作树含并行改动 **133 passed / 4 ignored**）、fmt/clippy/deny、Android `cargo check`、双端 `bern check` **49 components / 3 windows**、Windows release 构建通过；短路径隔离实例 `C:\Users\houmu\svrec` 原生实测首页四张卡片与真实封面正常、四类各 2 张，截图 `artifacts/native-recommendations-20261227/home.png`；原生点击 `home_page.rec_play_explore` 后队列载入 ORIGINS 与十一月的萧邦 4 首并播放 ORIGINS 01；**未跨真实日期验证次日轮换、未在 Android 真机复核**。
- [x] **[FEAT-031] 播放队列短期意图与跨会话持久化**：`QueueOrigin` 来源区分（`play_album` 首页 Hero 为 Recommendation、歌单、单曲/手动、在线 AutoQueue），队列操作保持来源对齐；队列信号 `Q` 按当前专辑/手动添加/多曲专辑/同艺术家与来源权重、2 天半衰期衰减、随机 ×0.5、队列内专辑重复惩罚，按 `Score'=0.85×Score+0.15×Q` 参与下次日推荐生成且队列变化不重算当日缓存；`Persist` 持久化本地队列内容/顺序/当前索引/`play_mode`/`queue_touched_at` 并在启动恢复，临时权重不落盘，在线缓存单曲不持久化、重启不自动开播。验证：新增领域/后端/推荐模块单测；干净工作树 **126 passed / 3 ignored**（当前工作树 **133 passed / 4 ignored**）、clippy/fmt/deny、双端 `bern check` **49 components / 3 windows**、Android check、Windows release 构建通过；隔离实例原生实测点击推荐卡片后写入 4 条队列/来源 Recommendation/当前索引/`RepeatAll`/touched，强制关闭重启后队列 4 首、顺序与当前索引（ORIGINS 02）及播放模式恢复，`has_current=false` 不自动开播；**未做真实鼠标拖拽/排序来源保持交互实测**。

## 2026-12-27 提交前质量门槛复核（fmt / clippy / cargo-deny 全绿）

- [x] **质量门槛全部通过**：`lilt/deny.toml` 新增 `[advisories] ignore` 精确忽略并注明由 Bern 0.7.1 锁定依赖链引入、当前无法升级修复的 `RUSTSEC-2026-0543`（chrono 0.4.46 unmaintained）与 `RUSTSEC-2026-0724`（zbus 5.19.0，修复需 6.x）两条上游既有公告；实跑 `cargo fmt --check`、`cargo fmt --all --check`、`cargo clippy -- -D warnings`、`cargo deny check` 全部通过（`advisories ok, bans ok, licenses ok, sources ok`）。

## 2026-12-27 歌词三层视觉状态、居中平滑滚动与手动滚动暂停跟随（预览待确认）

- [~] **[FEAT-029] 歌词三层视觉权重与居中平滑滚动**：协议 `LyricLine.distance`（0/±1/其余）+ `set_lyrics_browsing(browsing)`/`follow_lyrics()`；后端手动滚动暂停自动跟随，结束后 3 秒冷却自动恢复并重新居中，暂停期间仍更新当前行/上下句/其他层级与逐字填充；UI 透明歌词按钮按层级 1.0/0.75/0.42 以 `opacity + animate: smooth` 过渡，当前行以 secondary/accent 双 Text 交叉淡入并用 `lit` 逐字填充，四个歌词 `ScrollView` 使用 `scroll_to/scroll_key/anchor: 0.5/browsing` 平滑居中；预览图 `vibe_images/sulafat-now-playing-lyrics-states-preview.png`（待确认）。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo check -p lilt-ui`、离线测试当前工作树 **127 passed / 4 ignored**（含并发改动）、双端 `bern check` **50 components / 3 windows**、Windows release 构建通过；`cargo deny check` 全通过（deny.toml 精确忽略并注明既有上游 zbus/chrono 两条公告）；**未原生/真机实测滚动动画、暂停与恢复、居中效果，预览待确认**。

## 2026-12-27 补充提交前代码质量门槛约定

- [x] **提交前代码质量门槛写入 AGENTS.md**：除 UI 方面（`lilt-ui` 界面/样式）更改外，其他更改提交前必须全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录使用 `.tools` 工具链）。仅文档变更。

## 2026-12-27 在线播放边下边播（10 秒预缓冲/完整缓存秒开）与 Linux HTTPS 传输（工作树草稿）

- [~] **[FEAT-027] 在线播放边下边播（Lazer 式 10 秒预缓冲）**：`lilt-lua` 新增 `ResponseSink` 与 `download_media_stream` 流式 HTTPS 回调；`lilt-audio` 新增 `StreamGate`/`GrowingSource`/`AudioHandle::load_stream`（增长文件读取、播切/seek/stop 中断、M4A `moov` 尾置回退等完整缓存）；`lilt-backend` 在线播放先查 `<data>/streams/<provider>/<id>.<quality>.<actual>.<nonce>.<suffix>.done` 完整缓存命中秒开，未命中后台边下边写，按搜索时长+插件 `size`/`bitRate` 估算 10 秒预缓冲（未知 256 KiB，最小 64 KiB）达标后再开播并继续下完；旧版无 `.done` 缓存不复用。验证：新增 `linux_body_readers_decode_chunked_and_length_limited_bodies`、`growing_source_waits_for_more_bytes_then_reports_eof_or_failure`、`online_start_buffer_targets_ten_seconds_with_fallbacks_and_clamps`、`cached_online_stream_requires_matching_quality_and_done_marker`；Windows 离线 **116 passed / 4 ignored**、clippy/fmt 通过；**未在原生桌面应用内实测首播预缓冲、播放不卡顿、缓存秒开与 seek 到未下载位置，待用户实机测试**。
- [~] **[FEAT-028] Linux HTTPS 传输与流式响应**：`lilt-lua` 为 `target_os = "linux"` 接入 `rustls 0.23`（ring/std/tls12），系统 CA bundle + 直连 TCP，支持 HTTP/1.1 chunked/Content-Length、禁重定向、头/体上限；`host.info().features` 在 Linux 声明 `http`；`deny.toml` 许可白名单新增 `ISC`；`app_https_get`/`download_media`/`download_media_stream` Linux 可用。验证：WSL Debian + rustc 1.100.1 下 `lilt-lua --lib` **52 passed / 2 ignored**、`cargo clippy -p lilt-lua --lib -- -D warnings` 通过、live `live_https_permission_smoke`/`live_https_stream_sink_smoke` 通过、`live_bilibili` **1 passed**；Windows Android `cargo check --target aarch64-linux-android -p lilt-lua` 通过；**未在 Linux 桌面应用内构建实测，Linux 不支持 `HTTPS_PROXY`/系统 HTTP 代理设置**。
- [~] **[FIX-031] Linux 请求重复 `User-Agent` 导致 Bilibili 搜索空结果**：Linux `send` 仅在插件未提供 `User-Agent` 时追加默认 `Sulafat/0.3`（大小写不敏感匹配），保留插件 UA/Referer 唯一。验证：WSL `live_bilibili` 搜索从 0 首恢复为 5 首并整项通过；Windows/Android 传输不受影响。

## 2026-12-27 修复 Android 音频输出断开误报与 SAF 下载、打开“我喜欢”重试在线同步（工作树草稿）

- [~] **[FEAT-026] 打开“我喜欢”按需重试在线喜欢同步并补齐 Android 在线能力声明**：`Backend.favorites_sync_last` + `maybe_start_online_favorites_sync()` 在进入 `Page::Library`（当前为 Favorites）或 `set_library_tab(Favorites)` 且启用 Lua 时按 15 秒节流重试 `start_online_favorites_sync()`；`lilt-lua` 的 `host.info().features` 在 Android 也声明 `http`（与 JNI `HttpURLConnection` 传输一致）。验证：离线 `cargo test --locked --offline --workspace` 当前工作树 **115 passed / 3 ignored**（backend 50、audio 5、lua 52 + 1 ignored、2 live ignored；含同工作区并发改动，本轮改动单独验证时 111 passed / 3 ignored）、`cargo clippy --locked --offline --workspace -- -D warnings`、Android `cargo check` 通过；**未在 Android 真机验证插件联网、登录与在线喜欢显示**。
- [~] **[FIX-029] SAF 媒体库下载报“暂不支持直接下载到媒体库目录”**：`download_current` 对 `content://` tree 改为下载到 `<data>/downloads/stage-<pid>-<nonce>/` 后调用 `bern::platform::export_path(&staged, tree_uri)` 写入授权目录；返回 URI 写入 `local_online_links`，反馈显示 `folder_label` 解码相对路径；本地目录仍写 `Sulafat Downloads/`。验证：新增 `download_target_uses_document_tree_export_for_saf_libraries`，离线测试、`cargo clippy`、Android `cargo check` 通过；**未在 Android 真机实测 SAF 导出写入与只读目录失败分支**。
- [~] **[FIX-030] Android 本地播放“播放失败：The requested device is no longer available…”**：`lilt-audio` 改为错误回调发送 `cpal::StreamError`，识别 `DeviceNotAvailable` 后丢弃旧输出流并每 250ms 重建默认输出流，按 `base_ms + rendered_frames` 位置重新打开当前播放（兼容 `load_stream` 的 `StreamGate`）并保留暂停状态，不再作为致命播放错误清空当前曲；非设备不可用错误按原路径上报；新增 `stream_error_is_recoverable` 单测并修复同文件并发流式改动的 3 处 clippy 告警。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线测试当前工作树 **115 passed / 3 ignored**（含同工作区并发改动；本轮改动单独验证 111 passed / 3 ignored）、Android `cargo check` 通过；**未在 Android 真机复现 AAudio 断路/后台切换后的自动恢复**。

## 2026-12-27 发布 v0.4.1-alpha.4

- [~] **发布 `v0.4.1-alpha.4`**：`lilt/Bern.toml` 应用版本、`.github/workflows/multiplatform-beta.yml` 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.1-alpha.4`；`docs/BETA-RELEASE.md` 归档为 `docs/BETA-RELEASE-0.4.1-alpha.3.md` 并刷新本版记录。验证：本版仅版本/文档变更，`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**、`cargo deny check` 与 `cargo audit` 通过；**未重跑本地打包与原生界面回归**，CI 产物待 tag 推送后构建。

## 2026-12-27 清理 clippy 警告并接入 cargo-deny 检查

- [~] **[FEAT-025] 接入 `cargo deny` 依赖审计配置**：新增 `lilt/deny.toml` 许可白名单（0BSD、Apache-2.0、Apache-2.0 WITH LLVM-exception、BSD-2-Clause、BSD-3-Clause、GPL-3.0-or-later、MIT、MPL-2.0、Unicode-3.0、Unlicense、Zlib）；`.tools/cargo` 安装 `cargo-deny 0.22.3`。验证：`cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`（仅 duplicate 版本 warning，退出码 0）；另装 `cargo-audit 0.23.0`，`cargo audit` 为 **0 vulnerability / 9 unmaintained warning**（chrono、paste、ttf-parser、zbus_names、zvariant 等，均无可用修复升级），退出码 0；**未接入 CI**。
- [x] **[FIX-028] 修复 clippy `-D warnings` 45 处失败**：`lilt-audio` 修复 `unnecessary_unwrap` 与 `collapsible_if`（2 处）；`lilt-backend` 自动修复 39 处、手工修复 5 处（`too_many_arguments` allow、`repeat_n`、去多余括号、`sort_by_key`+`Reverse`、`clamp`）。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 通过，离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**（无新增单测）。

## 2026-12-27 账户登录平台选择与长链接二维码修复（预览待确认）

- [~] **[FEAT-024] 多插件登录平台选择**：协议新增 `AccountGatewayRow`、`Snapshot.account_gateways`/`show_account_gateway_picker` 与命令 `select_online_gateway(id)`；后端 `Persist.account_gateway` 持久化并统一让登录/二维码/会话/退出/在线喜欢按所选平台生效，切换时清空旧平台二维码、账号与在线喜欢缓存并刷新会话；网关候选完全由已启用插件的 manifest `provider` 与 `describe.providers[]`（name/auth）动态生成，无平台 ID/名称硬编码，接受任意已声明登录方式（排除仅 `exportCookie`），未来新增 Lua 插件自动进入列表；UI 在多个可登录网关时于设置→账户用 `ForEach + Flow` 显示可换行的「登录平台」胶囊按钮（`account_gateway_on`/`account_gateway`，`Button.plat`/`plat_on`）；新增 backend 单测 `account_gateway_selection_persists_and_scopes_login_capabilities`（cookie/qr/sms 三模拟网关）；原生预览图 `vibe_images/sulafat-account-gateway-preview.png`（**界面改动待用户确认，未提交/未合并**）。验证：离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**（backend 47）、`cargo fmt --all --check`、`bern check --target windows` **50 components / 3 windows**、`bern build --target windows --release` 通过；隔离实例（`C:\Users\houmu\sv8`，`sulafat.bilibili`+`sulafat.netease`，`Flow` 泛化前构建）原生实测默认选中哔哩哔哩，点击网易云音乐后 `online_provider` 切换、`account_gateway` 持久化、二维码刷新，再切回哔哩哔哩成功。**未验证**：`Flow` 泛化后的多平台换行原生复测（本机安装版实例占用单实例锁），真实账号登录后的跨平台会话/退出/喜欢同步，Android 设备。
- [~] **[FIX-027] 长链接二维码生成失败（哔哩哔哩扫码报“登录链接过长”）**：`qr_generate_matrix` 扩展为 Version 1–10 Level L 自动选版，支持多块 RS 交织、V7+ Version Info 与对齐图形；139 字节 Bilibili URL 生成 V7（45×45/424px PNG），NetEase URL 生成 V3（29×29/296px PNG）。验证：QR 单测通过并与 Python `qrcode`（EC L/mask 0/8-bit byte）V3/V7 矩阵哈希比对一致；隔离实例账户页生成并显示 Bilibili 二维码（`qr_state=waiting`）；**未用手机实际扫码确认登录**。

## 2026-12-27 移动端 compact 界面适配（预览待确认）

- [~] **[FEAT-023] 移动端 compact 界面改版**：仅改 `lilt/lilt-ui/src/lib.rs` 的 compact 分支：悬浮圆角 Tab Dock（选中 accent 胶囊含图标+文字、未选中仅图标）、圆角迷你播放条卡片、搜索页全宽输入+独立搜索/清除行+分类胶囊+居中空态、音乐库分类 Flow 胶囊（`lib_tab_*`/`_on`）、歌单新建/重命名输入与按钮纵向堆叠、正在播放页顶栏折叠/歌曲信息/歌词↔封面切换（`LiltDraft.now_lyrics_view`、`now_show_lyrics`/`now_show_cover`）+ 底部常驻迷你曲目/进度/`now_controls_compact` 控制区，并拆出 `now_actions_compact`；参考移动端设计图但不照搬不存在模块，未改桌面路径与协议。预览图 `vibe_images/sulafat-android-mobile-refresh-preview.png`（源 `sulafat-android-mobile-refresh-mockup.html`，HTML 静态渲染，非 Android 真机截图），**界面改动待用户确认，未提交/未合并**。验证：`cargo fmt -p lilt-ui --check`、`cargo check --locked --offline -p lilt-ui`、双端 `bern check` **50 components / 3 windows**、离线测试当前工作树 **109 passed / 3 ignored**（含同工作区并发未提交的 backend 47 网关改动；本 UI 轮未新增单测）。**未验证**：Android 真机/模拟器、Windows 原生 compact 交互与实拍。
- [~] **[FIX-026] 移动端窄屏拥挤与控件错位**：搜索页输入/按钮同排挤压与长状态文案导致顶部拥挤（改为全宽输入+操作行+分类胶囊+单一空态卡片）；歌单新建/重命名输入与按钮同排截断（compact 纵向堆叠+全宽主按钮）；音乐库顶部分类 Picker 改触控胶囊；正在播放 compact 控制区夹在内容中部/固定 320 歌词框（改为顶栏切换封面/歌词 + 底部常驻迷你曲目、进度与播放控制）。验证同 FEAT-023；**未做 Android 真机/模拟器与 Windows 原生窗口回归**。

## 2026-12-27 新增哔哩哔哩 Lua 插件（sulafat.bilibili）

- [~] **[FEAT-022] 哔哩哔哩 Lua 网关（`sulafat.bilibili` v0.1.0）**：在独立插件仓库 `../sulafat-plugins/plugins/sulafat.bilibili/` 实现 `manifest.json` + `entry.lua` + `bili/*`（WBI 签名搜索、DASH 音频取流与档位映射、站内字幕/LRCLIB 歌词 LRC 输出、QR/Cookie 登录、收藏夹读写、UP 主/热门/排行/评论/电台等）；9 项网络白名单含 `*.bilivideo.{com,cn}:8082` 媒体端口；匿名 `Set-Cookie` 不污染登录 Cookie；新增可选联网测试 `lilt/crates/lilt-lua/tests/live_bilibili.rs`；更新插件仓库 `README.md`/`AGENTS.md` 并复制到 `%LOCALAPPDATA%\Lilt\plugins\sulafat.bilibili`。验证：live 测试 `LILT_BILIBILI_PLUGIN=... cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture` **1 passed**（describe、qrKey/qrUrl、无效 Cookie 40/401、search 5/3 首、stream standard/exhigh、`download_media` 下载 1,305,890 字节 m4a、`lyrics` 命中 2045 字节 LRC；合集视频匿名无字幕返回 code 70）；离线 `cargo test --locked --offline --workspace` **108 passed / 3 ignored**、`cargo fmt --all --check` 通过。**未验证**：真实账号扫码/Cookie 登录、登录态站内字幕、收藏/歌单写入联调、原生应用内重新加载/网络授权/播放与歌词界面。

## 2026-12-27 移动端 compact 静态预览图

- [~] **移动端 compact 布局静态预览**：新增 `vibe_images/sulafat-android-compact-preview.png`（源 `sulafat-android-compact-mockup.html`），展示音乐库顶部分类 Picker、迷你播放条、底部五 Tab 与正在播放 compact 页（含透明返回按钮/音质胶囊）；**HTML 静态渲染，非 Android 真机/模拟器截图**。

## 2026-12-27 艺术家合并与播放页沉浸顶栏修复

- [~] **[FIX-021] 相同艺术家不同标签写法合并**：`artist_entries` 按 `artist_group_key` 归一化词集合分组，合并逗号/空格等分隔符差异的重复艺术家；`artist_display_name` 选取代表写法；艺术家详情歌曲与专辑过滤同步按组键匹配；新增单测 `same_artist_tag_variants_merge_into_one_entry_and_detail`。验证：离线测试 **108 passed / 2 ignored**（backend 46）、`cargo fmt --all --check`；**未在真实曲库界面复测**。
- [~] **[FIX-022] 无边框播放页顶部黑条改沉浸**：`now_page` 接收 `borderless`，在 `now_stage` 背景层上方内容列顶部放透明 `window_titlebar`，背景全幅透出、内容下移避免遮挡；修正浮层错位到中部的问题。预览图 `vibe_images/sulafat-now-playing-immersive-preview.png`（WAV 夹具实拍，无封面）。验证：离线测试 **108 passed / 2 ignored**、`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实测按钮在右上角且背景全幅；**未用带封面曲目复核模糊背景透出**。
- [~] **[FIX-023] 窗口控制按钮改透明/跟随主题**：`IconButton.winctl` 移除固定背景/边框/hover/pressed，仅保留主题前景色与圆形圆角，使用 Bern subtle 透明样式（静止无底、悬停淡色圆形高亮）。验证：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实拍播放页与外观页按钮透明、悬停高亮；**未用真实带封面曲目复核彩色背景对比度**。
- [~] **[FIX-024] 播放页返回按钮改透明/跟随主题**：`IconButton.now_back` 移除固定背景/边框/hover/pressed，仅保留主题前景色与圆角，使用 Bern subtle 透明样式。验证：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实拍返回按钮透明。
- [~] **[FIX-025] 播放页音质控件改为透明胶囊菜单**：`now_actions`/`now_actions_stacked` 的 `Picker` 换成 `Menu(style: icon, shape: capsule)`（“{quality} ▾”动态标签 + 五个音质 `MenuItem` + `checked`），静止透明、悬停高亮、跟随主题。验证：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实拍预览 `vibe_images/sulafat-now-playing-immersive-preview.png`；**未打开菜单逐项点击复核**。

## 2026-12-27 侧栏主导航调整（待确认）

- [~] **[FEAT-021] 放大 Sulafat 品牌并把“我喜欢 / 专辑 / 艺术家”移到左侧主菜单**：侧栏品牌 `font_size: 30`；`sidebar`/`nav_rail` 新增“我喜欢、专辑、艺术家”一级入口并用 `set_library_tab` 直达；音乐库主入口固定 `Tracks`；各入口独立高亮；桌面音乐库页移除二级分类 Picker，标题随 `library_tab` 显示；移动端 compact 保留顶部分类 Picker。预览图 `vibe_images/sulafat-sidebar-library-nav-preview.png`（原生实拍，**待用户确认**）。验证：离线测试 **107 passed / 2 ignored**、`cargo fmt --all --check`、双端 `bern check` **48 components / 3 windows**、Windows release 构建通过；隔离实例实测点击 `sidebar.nav_favorites` 生效、选中态与标题正确；**未在 Android 真机/模拟器复核**。

## 2026-12-27 无边框窗口自绘集成顶栏（待确认）

- [~] **[FEAT-020] 无边框窗口自绘集成顶栏**：`main_borderless` 改为 `chrome: borderless`，新增 `window_titlebar`（`WindowDragArea` + 主内容列顶部 56px 集成条，右侧简洁线框最小化/最大化/还原/关闭图标，扁平 `winctl` 样式）；侧栏 `sidebar`/`nav_rail` 与品牌区保持原样；协议/后端新增 `Snapshot.window_maximized`、`window_minimize()`/`window_toggle_maximize()`/`window_close_main()` 与 Windows `native_window` 控制（`borderless_window_supported` 仅 Windows）。预览图 `vibe_images/sulafat-borderless-integrated-preview.png`（原生实拍，**待用户确认**）。验证：离线测试 **107 passed / 2 ignored**（backend 45）、`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实测最大化/还原状态与图标切换、最小化/激活恢复、自定义关闭触发退出询问；**未真实鼠标拖动/边缘缩放验证**。

## 2026-12-27 退出时最小化（待确认）

- [~] **[FEAT-019] 退出时最小化 / 首次退出询问 / 设置可改**：协议新增 `Snapshot.exit_minimize`/`exit_choice_pending`/`tray_supported` 与 `set_exit_minimize(enabled)`、`cancel_exit_prompt()`；`Persist.exit_minimize: Option<bool>` 持久化（`None` 待询问）；后端新增 `start_window_watcher`（120ms 轮询窗口状态唤醒）、`sync_exit_prompt`：首次待选择时关闭主窗口后打开 `exit_prompt` 询问窗，选“最小化到系统托盘”驻留托盘、选“直接退出”隐藏托盘后延迟关闭询问窗退出、取消恢复主窗口；UI 新增 `StatusItem(shown: exit_choice_pending || exit_minimize)`、`exit_prompt` 工具窗与 `exit_prompt_page`、外观设置 `minimize_on_exit_toggle` 开关行（Android 隐藏）；预览图 `vibe_images/sulafat-exit-minimize-preview.png`、`vibe_images/sulafat-window-options-preview.png`（原生实拍，**界面待用户确认**）。验证：离线 `cargo test --workspace` **107 passed / 2 ignored**（backend 45）、`cargo fmt --all --check`、双端 `bern check` **44 components / 3 windows**、Windows release 构建通过；隔离实例原生实测首次关闭弹询问窗、取消恢复、最小化驻留托盘、直接退出、重启持久化，以及 FEAT-018 无边框切换与托盘恢复联动均通过；**未验证真实鼠标点击托盘图标/右键菜单与询问窗标题栏关闭按钮**。

## 2026-12-27 无边框窗口开关（待确认）

- [~] **[FEAT-018] 设置→外观“开启无边框窗口 / 关闭后使用系统原生窗口边框和标题栏”**：协议新增 `Snapshot.borderless_window`/`borderless_window_supported` 与 `set_borderless_window(enabled)`；`Persist.borderless_window` 持久化；后端在 `main`（标准边框）与 `main_borderless`（Bern `chrome: unified` 应用内统一标题栏）两个窗口间通过 `bern::window::{open,close,is_open}` 切换并带 120ms 重试补醒；`app_shell` 抽为两窗口共用组件，外观页新增 `borderless_window_toggle` 开关行（Android 隐藏）。预览图 `vibe_images/sulafat-borderless-window-preview.png`（**界面待用户确认**）。验证：离线 `cargo test --workspace` **106 passed / 2 ignored**（backend 44）、`cargo fmt --all --check`、双端 `bern check` **43 components / 2 windows**、Windows release 构建通过；**未原生实测**（本机已有运行中的 `lilt.exe` 占用单实例互斥锁，未终止用户进程；切换窗口会重置未提交会话草稿）。

## 2026-12-27 二维码登录 RS 纠错码修复

- [~] **[FIX-020] 登录二维码无法识别**：`lilt/lilt-backend/src/lib.rs` 的 `qr_generate_matrix` 的 Version 5-L Reed-Solomon 纠错码生成多项式系数索引方向写反，数据码字正确但 26 字节纠错码全错（解码截图 URL 数据区正确、RS 校验子 25/26 非零），标准扫码器因此拒识；抽出 `qr_reed_solomon(data, ecc_len)` 按标准 LFSR 修复并新增标准向量回归断言。验证：离线 `cargo test --locked --offline --workspace` **105 passed / 2 ignored**、`cargo fmt --all --check` 通过，独立 Python 校验修复后码字 26 个校验子全零；**未在原生应用内重新生成二维码并用手机实测扫码**。

## 2026-12-27 Android SAF 媒体库选择（移除所有文件访问权限）

- [~] **[FEAT-017] Android SAF 媒体库**：`lilt/Bern.toml` 移除 `all_files_access = true`（清单无 `MANAGE_EXTERNAL_STORAGE`）；协议移除 `grant_storage`/`storage_allowed`，新增 `scan_document(MediaSource)` 与 `Snapshot.folder_label`；Android 设置→存储改为 `pick_folder`（`Button(pick: draft.picked_folder, files: "folder")` → 系统 `OpenDocumentTree` + Bern 自动持久授权）+ `rescan_folder_android`，移除共享存储权限块；后端 `scan_saf_folder` 用 `bern::files::walk`/`open` 扫描 SAF 树与同名 `.lrc`，播放前 `materialize_document` 缓存到 `<data>/streams/saf/`；旧版 `/storage/...` 已保存路径初始化时清除；SAF 媒体库下载返回 `download_unsupported`。验证：离线 `cargo test --workspace` **105 passed / 2 ignored**（backend 43，新增 SAF 标签/扫描/缓存 3 单测）、`cargo fmt --all --check`、`bern check` 双端 **42 components / 1 window**、`cargo check --target aarch64-linux-android -p lilt-core`、`bern build --target windows --release` 通过；UI 预览图 `vibe_images/sulafat-android-saf-storage-preview.png` **待用户确认**；**未在 Android 真机/模拟器验证选择器、持久授权、walk 与播放缓存**。

## 2026-12-27 系统“打开方式”文件关联与 Repo Wiki/文档基线更新

- [~] **[FEAT-016] 系统“打开方式”/外部音频文件直接播放**：`lilt/Bern.toml` 新增 `[[app.opens]]`（`.flac`/`.mp3`/`.wav`/`.ogg`/`.oga`/`.m4a`/`.aac` + 右键菜单“用 Sulafat 打开”）；`LiltEngine::wake` 消费 `bern::files::take_opened()` → `file_path()` → `Backend::open_files`，加入曲库与会话 `opened_tracks`（重扫后保留）、替换队列、跳转正在播放页并播放；新增 `lilt-core`/backend 单测。验证：离线 `cargo test --workspace` **102 passed / 2 ignored**（backend 40、core 4）、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **42 components / 1 window**、`bern build --target windows --release` 通过；**未原生安装/点击“打开方式”实测**（本机已安装 0.4.1-alpha.2 未含 opens 且持有单实例互斥锁）；Android `content:` URI 未接入。
- [~] **[FIX-019] Repo Wiki 计划与 AGENTS 基线修正**：重写 `.qoder/repowiki/wiki_plan.yaml` 移除已删除的 `legacy-desktop/`/`spikes/`/`scripts/package-windows-test.ps1` 引用，同步 42 组件/102 测试基线、Windows `setup.exe` 安装器（`%LOCALAPPDATA%\Programs\Lilt`、卸载项 `dev.lilt.player`、文件关联仅安装版注册）、外部 `sulafat.netease` 插件与会员判定基线、知识卡边界；同步修正 `AGENTS.md` §2/§3.1/§3.2/§3.4/§5/§6.3/§7/§9。**Repo Wiki 页面尚未在 Qoder 知识中心重新生成**（`list_wiki` 返回 `wiki_not_generated`）。

## 2026-12-27 发布 v0.4.1-alpha.3

- [~] **发布 v0.4.1-alpha.3**：版本号 `lilt/Bern.toml` → `0.4.1-alpha.3`，`scripts/build-windows-beta.ps1` 默认标签与 `.github/workflows/multiplatform-beta.yml` 默认版本/说明同步；`docs/BETA-RELEASE.md` 更新为 alpha.3 验收记录，上一版归档 `docs/BETA-RELEASE-0.4.1-alpha.2.md`。验证：离线 `cargo test --locked --offline --workspace` **100 passed / 2 ignored**、`bern check --target windows` **42 components / 1 window**、`bern build --target windows --release` 通过；短 Windows `TEMP` 且无运行中实例时本地打包与隔离冒烟通过（`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=115412 bytes`，ZIP 7,058,357 bytes，SHA-256 `49097221…00e1`）；已推送 tag `v0.4.1-alpha.3`（`faadb69`）触发 CI run **52074509809**，结果待 CI 完成。
- [x] **冒烟前置条件记录**：`AGENTS.md` §6.1 注明打包冒烟需短 Windows `TEMP`/`TMP`（Git Bash 默认 `TEMP=/tmp` 不行）且本机无运行中的 Sulafat 实例（全局互斥锁 `Local\Bern.dev.lilt.player`）。

## 2026-12-27 黑胶 VIP 会员判定修复

- [~] **[FIX-018] 黑胶 VIP（`vipType=110`）误判为免费账号导致无损下载变 192 kbps MP3**：`sulafat.netease/ncm/model.lua` 的 `M.membership` 增加 `vipType == 110 → vip`；参考 `SPlayer-Dev/ncm-api-rs` 增加 `vip_info_v2`（`/api/music-vip-membership/client/vip/info`）按到期时间区分有效 `redplus→SVIP` 与 `associator/musicPackage→VIP`，失败回退 `vipType`；同步到本机已安装插件，插件 `manifest.json` 版本升至 `0.2.1` 并更新插件仓库 `AGENTS.md` 与 `docs/PLUGINS-NETEASE.md`。验证：真实黑胶 VIP 账号联网探针 `session.membership=vip`，`stream(lossless)` 返回 `quality=lossless / suffix=flac / bitRate=1774392`；**未在应用内重新点击下载复查文件属性（需重载插件/重启应用）**。

## 2026-12-27 在线歌词富文本 JSON 行解析修复

- [~] **[FIX-017] 网易云新版富文本歌词 JSON 行解析**：`parse_online_lyrics` 预处理 `{"c":[{"tx":...}]}` 行，拼接 `tx` 文本（丢弃 `li`/`or`），无时间戳时进入纯文本回退并保留后续普通歌词；带 `t` 毫秒时间戳时还原为 LRC 时间轴行；覆盖所有插件来源，无需修改 `sulafat.netease`/`lazer.netease`。验证：`cargo fmt -p lilt-backend --check`（工作区未跟踪探针文件已排除）、离线 `cargo test --workspace` **100 passed / 2 ignored**（backend 39 passed）；**未联网重拉曲目做原生界面验证**。

## 2026-12-27 发布 v0.4.1-alpha.2

- [~] **发布 v0.4.1-alpha.2**：版本号 `lilt/Bern.toml` → `0.4.1-alpha.2`，`scripts/build-windows-beta.ps1` 默认标签与 `.github/workflows/multiplatform-beta.yml` 默认版本/说明同步；`docs/BETA-RELEASE.md` 更新为 alpha.2 验收记录，上一版归档 `docs/BETA-RELEASE-0.4.1-alpha.md`。验证：`cargo fmt --all --check`、离线 `cargo test --workspace` **100 passed / 2 ignored**、`cargo check -p lilt-ui`、`cargo check --target aarch64-linux-android -p lilt-core`、双端 `bern check` **42 components / 1 window**、Windows release 构建通过；`pwsh -File scripts/build-windows-beta.ps1 -Version 0.4.1-alpha.2` 本地打包与隔离冒烟通过（ZIP 7,056,647 bytes，SHA-256 `ad2ca664…caaf`）；实拍与 SMTC 实测见 `docs/BETA-RELEASE.md`。已推送 tag `v0.4.1-alpha.2`（提交 `a106785`）触发 CI run **52069478075**；**Android 真机未测；CI 结果待完成。**
- [x] **[FIX-016] 打包脚本冒烟路径与编码修复**：冒烟夹具移到短临时目录、`Remove-Item Env:BERN_IPC_DIR` 避免空字符串、控制台 UTF-8 解码；`pwsh` 全流程打包/冒烟通过。
## 2026-12-27 接入 Lyricify Fusion（SMTC）与 Android 系统媒体控件

- [~] **[FEAT-015] 系统媒体控件（SMTC / Android MediaSession）**：`LiltEngine` 接入 `bern::now_playing`，同步标题/歌手/专辑/封面/时长/进度/播放状态/喜欢；Windows 播放中每秒刷新 SMTC 时间轴；`wake()` 处理系统 Play/Pause/Toggle/Next/Previous/Seek/Like 回控。验证：Windows 原生隔离实例 SMTC 会话正确显示并推进（2.3s→5.5s），暂停/继续/seek 60s/下一首回控与 CLI 状态一致；Lyricify Fusion 使用同一 SMTC 通道（本机已安装，未驱动其 UI 截图）；Android `cargo check --target aarch64-linux-android -p lilt-core` 与清单媒体服务检查通过；全量离线测试 **100 passed / 2 ignored**、双端 `bern check` **42 components / 1 window**、Windows release 构建通过；**未在 Android 真机/模拟器复测通知/锁屏/耳机键；已确认，纳入 v0.4.1-alpha.2**。

## 2026-12-27 正在播放页对齐预览与 Android 紧凑布局修复（已确认，v0.4.1-alpha.2）

- [~] **[FEAT-014] 宽屏正在播放页 `large` 档位**：`[layouts] expanded_below = 1800`，`now_layout` 增加 `Layout(size: large)`（540 封面、50/60 标题、46/64 歌词、27/40 译文）；所有 `window.expanded` 判断兼容 `window.large`。验证：Windows 原生隔离实例 2582×1437 实拍 `artifacts/native-now-playing-20261227/now-playing-large-dark.png`；双端 `bern check` **42 components / 1 window**；离线测试 **99 passed / 2 ignored**；已确认，纳入 v0.4.1-alpha.2。
- [~] **[FIX-014] 桌面正在播放页对齐预览**：expanded/medium 全幅隐藏侧栏与返回按钮，封面 400、标题 36/44、单行动作、歌词栏 640、歌词 34/48、译文 20/30、行距 28、遮罩 0.82、来源随歌词滚动并隐藏滚动条；compact 使用 260 封面与紧凑字号。验证：Windows 原生实拍 `artifacts/native-now-playing-20261227/now-playing-expanded-dark.png`；`cargo fmt --all --check`、离线测试 **99 passed / 2 ignored**、`cargo check -p lilt-ui`、双端 `bern check` 与 Windows release 构建通过；**未在 Android 真机复测；已确认，v0.4.1-alpha.2**。
- [~] **[FIX-015] Android 0.4.1 紧凑布局修复**：搜索页顶部与在线结果标题在 compact 下纵向堆叠，修复“在线来源”竖排与状态重叠；播放页 compact 改圆形返回按钮与紧凑封面/歌词字号。验证：`bern check --target android` 与 `cargo check -p lilt-ui` 通过；**未真机/模拟器截图复测；已确认，v0.4.1-alpha.2**。
- [x] **路径限制规则**：`AGENTS.md` §1 写入“路径长度硬约束（约 100 字节）”，隔离实例统一放短 ASCII 路径并先以 `lilt.exe state` 确认存活。

## 2026-12-27 清理 CI 编译警告

- [x] **[FIX-013] 清理 CI（Linux/Android）编译警告**：`lilt-lua/src/host.rs` `features()` 非 Windows 下 `mut` 无效（`#[cfg_attr(not(windows), allow(unused_mut))]`）；`lilt-audio/src/lib.rs` 删除未构造的 `AudioCommand::SetVolume` 及 match 分支、未读取的 `Playback.input_rate` 字段，仅单测使用的 `ring_rate` 字段与 `rate()` 标为 `#[cfg(test)]`；`lilt-backend/src/lib.rs` 去掉多余 `mut matches`。验证：CI run `52058161515` 已完成 job 日志仅有这 5 个警告；`cargo fmt --all --check` 通过；离线 `cargo test --workspace` **99 passed / 2 ignored**；`cargo check --target aarch64-linux-android -p lilt-audio -p lilt-lua -p lilt-backend` 无警告通过；**未推送触发新 CI 复验**。

## 2026-12-27 Lua 插件二维码登录与平台接口化（v0.4.1-alpha）

- [~] **发布 v0.4.1-alpha**：版本号 `lilt/Bern.toml` → `0.4.1-alpha`，发布脚本默认标签与 CI 发布说明同步；已提交 main（`1b2763e`）并推送 tag `v0.4.1-alpha`，多平台 CI run **52058161515** 已触发（结果待补，本地测试 **99 passed / 2 ignored**、双端 `bern check` **35 components / 1 window**、Windows release 构建通过）。

- [~] **[FEAT-013] Lua 插件二维码登录**：新增 `start_qr_login`/`cancel_qr_login`、`qr_state/qr_status/qr_has_image/qr_image`、`online_qr_supported/online_cookie_supported`；通过插件 `qrKey`/`qrUrl`/`qrCheck` 生成并轮询二维码，内置 QR Version 5-L 编码与 PNG 输出（`data_dir/qr/`），状态映射 801/802/803/800/8821，登录成功刷新会话并同步在线喜欢；进入账户页未登录时自动生成。界面二维码主卡片 + Cookie 备用卡片（预览 `vibe_images/sulafat-qr-login-preview.png`），按 `describe.auth` 显示可用方式。平台侧移除 NetEase 专用网关选择，改用 `gateway_supports_auth`/`account_gateway_index`。验证：离线测试 **99 passed / 2 ignored**、`cargo fmt --all --check`、`cargo check -p lilt-ui`、双端 `bern check` **35 components / 1 window**、Windows release 构建通过；**未做真实扫码联网登录与原生截图验证**。
- [x] 协作约定：AGENTS §1 补充“平台只保留通用接口，具体平台实现由 Lua 插件完成”。

## 2026-12-27 我喜欢合并页、红心同步、逐词歌词与交互/底栏精简

- [~] **[FEAT-009] 本地与在线红心同步**：`Persist.online_favorites`/`local_online_links`、后台 `FavoriteSet`/`FavoritesSync`；在线红心调用插件 `setFavorite` 并维护镜像，本地红心在 Lua 启用时按链接/匹配同步；登录/加载插件后拉取 `favorites` 合并。验证：单测通过（97 passed / 2 ignored），**未真实账号联网验证**。
- [~] **[FEAT-010] 合并的“我喜欢”页与来源详情**：本地/在线同名同歌手同曲去重合并、来源汇总标签 `本地`/`在线`/`双源`、点击/右键打开 `favorite_source_modal` 查看具体来源；状态栏统计本地/在线/已合并。**未原生截图/点击验证**。
- [~] **[FEAT-011] 逐词歌词与双语翻译**：YRC/增强 LRC 解析 + `translation`；`LyricLine` 新增 `lit/lit_path/lit_clock/lit_since` 接入 Bern `Text` 逐字高亮；字号 34/28/17。单测覆盖 YRC 与字符路径；`cargo check -p lilt-ui`、双端 `bern check` 与 release 构建通过；**未真实联网/实拍验证逐帧效果**。
- [~] **[FIX-012] 音乐库布局、表格与列表/底栏交互**：顶部三行结构；排序收进 `排序方式` 下拉；表格单行省略与列间距修正；行单击/双击、右键菜单、当前行强调条+低透明底色、收藏 hover；底栏左侧整块可点击进正在播放页（悬停仅低透明底色），中栏精简为上一首/播放/下一首/进度，右侧保留音量与播放队列。验证：离线测试 **97 passed / 2 ignored**、`bern check` Windows/Android 均 **35 components / 1 window**、`bern build --target windows --release` 通过；**未原生实拍/点击验证**。
- [x] 预览记录：`vibe_images/sulafat-favorites-layout-preview.png`、`sulafat-favorites-interactions-preview.png`、`sulafat-favorites-source-preview.png`、`sulafat-player-bar-preview-v3.png`（HTML 静态渲染预览，非原生截图）。

## 2026-12-27 正在播放页改版与在线下载/音质切换

- [~] **[FIX-011] 播放页底栏隐藏与歌词上移**：`Page::NowPlaying` 不再渲染 `player_bar`，compact 播放时隐藏底部 `tab_bar` 并加返回按钮；expanded/medium 左右双栏、歌词区上移顶部对齐，compact 封面缩为 200px；`now_controls` 补 `now_volume` 音量 Popover。验证：`cargo fmt --all --check`、`cargo test` **94 passed / 2 ignored**、`cargo check -p lilt-ui`、`bern check` Windows/Android 均 **34 components / 1 window**、`bern build --target windows --release` 通过；**未做原生截图/点击复核**（本机已有安装版实例占用单实例互斥锁）。
- [~] **[FEAT-006] 歌曲信息按钮与弹层**：`Snapshot.current_source/current_quality/current_online` + `now_info_toggle`（`info.circle`）打开 `now_song_info_modal`，默认关闭保留大封面；验证同 FIX-011，**未原生点击复核**。
- [~] **[FEAT-007] 播放页下载当前在线歌曲**：协议 `download_current()`、`Snapshot.download_note/download_busy`；仅启用 Lua 且当前为在线曲目时可点，后台按所选音质下载到曲库 `Sulafat Downloads/`、重名去重并完成后重扫；离线单测覆盖启用条件与文件名清理/去重，**未真实联网下载验证**。
- [~] **[FEAT-008] 播放页音质切换**：`now_quality_picker` 菜单 Picker；`set_online_quality` 变化时重载当前在线曲并恢复进度/暂停状态；验证同 FIX-011，**真实会员音质与切换未联网实测**。
- [x] 预览图：`vibe_images/sulafat-now-playing-preview-v3_1798339969852_8c39c14e.png`（设计示意图，非原生截图）。
- [x] **协作流程**：`AGENTS.md` §0 已写入“UI/UX 修改先生成渲染图/预览图给用户确认，效果确定后再合并”的标准流程。

## 2026-12-27 工作区整理与过时状态清理（已完成）

- [x] **[FIX-009] 清理工作区遗留与过期文件**：删除 `spikes/`（含约 4.3 GB 未跟踪 `target/`）、`lilt-build/`、`package-test.cmd`、`scripts/package-windows-test.ps1` 与空 `artifacts/release/`；`legacy-desktop/` 已由用户移除，同步删除其 48 个跟踪文件、`.gitignore` 规则与文档引用；`.gitignore` 去掉旧预览规则；`.qoder/` 保持未跟踪不动。验证：`git status` 确认 73 个跟踪文件删除，`scripts/`、`.github/`、`lilt/` 无残留引用（仅文件整理，未运行构建/测试）。
- [x] **[FIX-010] 刷新过时文档状态**：AGENTS §2/§4.2/§5/§6/§7/§8/§9 与顶部历史记录标注、TODO 顶部与旧轮次标题、README 平台/歌词/队列/许可证文案、`docs/ARCHITECTURE.md` 与 `docs/UI-UX-PLAN.md` 的旧预览说明统一更新到 `v0.3.4-rc1` 时点；`scripts/build-windows-beta.ps1` 默认标签 `0.3.0-beta.4` → `0.3.4`（保持 UTF-8 BOM + 398 CRLF，PowerShell 语法解析通过）。历史更改 ID 含义未改，仅补“已随后续版本发布”状态。
- [x] **远程同步**：`git pull --ff-only origin main` 快进 2 个提交（`b54f0f8` README 鸣谢、`115bb1e` UI-UX-PLAN 修订）。

## 2026-12-26 变更 ID 记录（已发布 v0.3.4-rc1）

> 约定见 AGENTS.md §0：每轮必须列出 [FIX-NNN] 与 [FEAT-NNN]。本轮明细见 AGENTS.md 顶部 2026-12-26 块。

- [x] **[FEAT-001] Lua 插件卸载**：卡片卸载按钮 + 确认 Alert + `uninstall_plugin(id)`，删除插件目录与 `plugin_data`、清理禁用/授权记录并刷新商店；隔离原生控件实测通过。
- [x] **[FEAT-002] 导出错误日志**：关于页 `about_export_log` + `export_error_log(current)`，写 `data_dir/logs/sulafat-diagnostic-<unix>.log`，脱敏 Cookie/Token/URL/账号/路径；隔离原生实测与脱敏单测通过。
- [x] **[FEAT-003] 音乐库专辑/艺术家分页**：每页 30 张，翻页控件与 `next_page/previous_page` 修复；真实曲库合并后 1043 张 / 35 页可翻页。
- [x] **[FEAT-004] “此刻的色调”迁入外观页**：原生截图确认。
- [x] **[FEAT-005] 两级持久化缩略图（384/768px）+ 2 Worker 有界调度**：当前页优先、相邻页预取、切页取消、按 hash@side 去重；列表页只生成 384，详情/当前曲才生成 768；真实曲库专辑页内存约 96–120 MB、30 张封面全部加载。
- [x] **[FIX-001] 曲库默认 A-Z，数字与未知置后**：单测通过。
- [x] **[FIX-002] 大队列内存/卡死**：队列面板/底部抽屉分页 50 首；隔离实测 1584 首队列内存私有约 108 MB、控件 140 个（此前 664 MB / 3206 个）。
- [x] **[FIX-003] 同名专辑按曲目歌手误拆**：专辑聚类按专辑标题归并（非单曲/非未知专辑）+ albumartist/封面/歌手 token/紧凑歌手名多命中合并；真实曲库实测专辑 1305 → 1043，剩余同名仅未知专辑与 3 组独立单曲（Alone / 不负韶光 / 囚笼）。
- [x] **[FIX-004] 专辑页卡顿/内存暴涨**：改缩略图 + 2 Worker 后台解码，隔离实测不再卡死。
- [x] **[FIX-005] 专辑/艺术家页翻页无效**：`current_page_count`/`show_current_page` 修复。
- [x] **[FIX-006] 图片请求重复/不可见区域解码**：调度计划去重与保留集；隔离实测首屏约两页两级缩略图。
- [x] **[FIX-007] 缩略图过小模糊**：列表缩略图 160→384px、详情/正在播放 320→768px，按需分档生成；安装版实测封面清晰、内存约 96–120 MB。
- [x] **[FIX-008] 同名正辑仍拆多张**：非单曲专辑按标题归并 + 单曲多命中合并修复；真实曲库专辑 1060→1043，剩余同名分组为独立单曲/未知专辑。
- [x] **发布 `v0.3.4-rc1`**：tag `v0.3.4-rc1`（提交 `720dfa4`）推送，CI run **51906148680** 全部成功，GitHub Release「Sulafat 0.3.4-rc1 (multi-platform beta)」19 资产已发布；验收记录见 `docs/BETA-RELEASE.md`。
- [~] **未完成/待决定**：外观 DPI 缩放（Bern 0.7.1 无运行时缩放 API，待用户决定）；播放引擎报告已给出，待用户决定是否更换；Android 端本轮改动仅 `bern check` 通过，未真机实测。

## 2026-12-25 插件商店、更新检查网络修复、Android 返回与控制台改版（历史记录；后已随版本发布）

- [x] **检查更新/插件商店网络修复**：`lilt-lua::app_https_get`（仅用于内置固定 GitHub 主机）跳过 DNS 公网预检，修复 fake-IP 代理（198.18.0.0/15）下报“target resolves to a non-public address”；插件 `host.http` 预检放行 198.18.0.0/15，其余私网/回环仍拒绝；`update_note_for` 处理“数值版本 + 同核心 beta tag”并映射常见网络错误为中文。
- [x] **Android HTTPS 传输（仅编译验证）**：`lilt-lua` Android 目标新增 `jni = "0.21"`、`ndk-context = "0.1"`，`send()` 经 `ndk_context::android_context()` 调 `java.net.HttpURLConnection`（超时 15s/30s、禁重定向、头/体限制、状态与响应头读取）；`cargo check --locked --offline --target aarch64-linux-android -p lilt-lua`（NDK clang）通过；**未在真机/模拟器运行**。
- [x] **Lua 插件商店**：协议 `StorePluginRow`、`Snapshot.plugin_store`/`has_plugin_store`/`plugin_store_status`/`plugin_store_busy`、命令 `refresh_plugin_store()`/`install_store_plugin(id)`；后端用 GitHub tree API + raw 文件读取 `houmu05/sulafat-plugins` 插件列表，安装到 `data_dir/store_tmp` 经 `PluginSource::load_dir` 校验（路径/扩展名/大小/清单 id）后备份替换 `plugins/<id>` 并重扫；UI 设置→Lua 插件新增“插件商店”区（刷新、安装/重新安装按钮）；单测覆盖 tree 路径校验与危险路径拒绝。
- [x] **Android 返回上一页**：后端 `page_history`（上限 32）+ `Snapshot.can_go_back`，`navigate()`/`pop_back_target()` 实现页面历史与设置子页优先回总览；根 Stack 加入 `Shortcut(key: "escape")`（按层级关授权弹窗、加歌单弹窗、队列，再 `app.back()`；Home 空栈不注册快捷键交给系统退出）；单测覆盖返回路径。
- [x] **窄屏与文案修复**：行内 `Switch` 加 `label_hidden: true`（修复 Android“插件总开关”竖排挤压与插件/授权开关同问题）；设置→存储 compact 两个扫描按钮改纵向 `width: fill` 消除截断；设置→音频在线音质说明去掉“网易云”，改为“实际音质取决于音源与账号会员等级…”。
- [x] **在线来源去网易云硬编码**：后端从插件 `describe.providers[]` 缓存显示名与 `qualities.labels`；播放在线曲目/歌词/状态文案、音频缓存目录（`streams/<provider>`）和账户页平台名改用当前来源，`Snapshot.online_provider` 暴露来源显示名；设置→音频说明不再列举具体会员档位。离线测试 backend 20 passed；`cargo check -p lilt-ui`、`bern check --target windows`（31 components / 1 window）与 `cargo fmt --all --check` 通过。
- [x] **Lua 开发者控制台改版**：参考 Lazer 控制台布局，颜色复用 `panel`/`note` 主题表面并随浅色/深色外观设置切换（非固定深色）；`ConsoleTab`（控制台/插件日志）胶囊标签 + `lua_console_help`/`lua_console_refresh_logs`/`lua_console_copy`/`lua_console_clear` 工具栏 + 200 高可滚动输出区（`style: code`、`selectable: true`）+ 底部单行输入与圆形 `paperplane` 发送按钮；后端支持 `/help`、`/clear`、`/logs`，并把 `host.log` 收集进 `lua_console_logs`（12,000 字符上限）。
- [x] **本地无歌词歌曲查找在线歌词**：`load_current` 在本曲无内嵌/同名 `.lrc` 歌词且 Lua 启用时，选取同时具备 `search` + `lyrics` 能力且网络白名单非空的已启用网关，后台线程重建隔离 `PluginRuntime`，先按“歌名 歌手”搜索（无匹配退回歌名），按标题匹配 + 歌手/专辑/时长打分选最佳结果并调 `lyrics` 解析（含无时间戳纯文本回退）；结果经 generation/曲目 ID 校验后写入现有歌词字段并做内存缓存（`lyric_cache`），来源与说明使用插件显示名；在线曲目由在线播放 worker 在音频就绪后异步抓取封面/歌词并缓存。单测覆盖搜索词、候选打分与歌词文本提取；**未真实联网验证**。
- [x] **验证**：`cargo fmt --all`；离线测试 **80 passed / 2 ignored**（backend 20、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过；Android `lilt-lua` 检查通过；`bern build --target windows --release` 通过。
- [x] **正在播放页去重进度条**：`player_bar` 在 `Page::NowPlaying` 时隐藏底栏进度行（`bar_seek`），只保留 `now_controls` 的 `now_seek`；其他页面底栏进度条不变，compact 外壳在正在播放页本就隐藏 `mini_bar`。`cargo fmt --all --check`、`cargo check --locked --offline -p lilt-ui`、`bern check --target windows`（31 components / 1 window）与 `bern build --target windows --release` 通过；因本机已有 Sulafat 实例占用单实例互斥锁，隔离实例未启动，**未做原生截图复核**。
- [x] **引擎响应性与状态安全修复**：在线搜索、在线播放（流解析+最多 48 MB 音频下载）、登录、会话查询、退出登录均移到后台线程，经 generation 校验与 `wake` 回收；封面与在线歌词在音频就绪后由同一 worker 异步回填并缓存（`online_track_cache`），单曲循环/重播保留在线封面、歌词与 meta。`save_persist` 改为写 `state.json.tmp` 再 rename，`load_persist` 解析失败先备份 `state.json.corrupt-*`；队列的 `sort_queue`/`move_queue_at`/`reorder_queue` 改为按原下标追踪当前项（重复歌曲不跳位）；删除当前播放项保留暂停状态，删末尾项停止播放而非跳回上一首；`seek` 在 `audio.seek` 成功后才更新进度；专辑按（专辑名，艺术家）分组，`open_album`/`play_album` 用专辑 ID 定位同名专辑；`add_current_to_playlist` 拒绝非本地曲库的在线歌曲；`publish_snapshot` 仅在状态变化时递增 revision，适配层改用 `publish_if_changed`（`Snapshot: PartialEq`）。**验证**：backend 25 passed、core 2 passed；`cargo fmt --all --check`、`cargo check -p lilt-ui`、`bern check --target windows`（31 components / 1 window）通过；未做真实联网/原生实拍。
- [~] **未验证/边界**：未做 Android 真机/模拟器验证（JNI HTTPS、系统返回手势、竖屏实拍）；插件商店未真实联网下载安装（当前沙箱访问 GitHub 返回 403）；检查更新未完成真实请求验证；控制台、商店与设置页未实拍；本会话隔离 GUI 冒烟未连上实例；未重建发行包。

## 2026-12-25 v0.3.2-beta.2 发布：响应式布局、曲目交互、歌词跟随与文案清理（已完成）

- [x] **窗口与断点**：`lilt/Bern.toml` `[layouts]` 为 `compact_below = 900`、`medium_below = 1360`；主窗口 `min_width: 900`、`min_height: 640`（150% 缩放的 1920×1080=1280 逻辑宽落在 medium 而非被迫溢出）。`root_shell` 新增 `Layout(size: medium)` → `medium_shell`（80 px `nav_rail` 图标导航 + 页面区 + `player_bar`；队列在 medium 仍用 `queue_sheet`），expanded ≥1360 沿用侧栏 + 队列侧栏。
- [x] **窄屏布局修复**：`library_page`/`album_detail_page` 表头与 `track_row`/`online_track_row`/`playlist_track_row` 改为按 `window.expanded` 显示固定列，compact/medium 用弹性两行并去掉 300 宽硬编码；`mini_bar` 去掉 `mini_prev`、封面+标题合成 `width: fill` 按钮；设置总览 `Grid(min_width: 280)`；账户行、Cookie 输入、共享存储权限、插件目录、插件总开关、关于更新行新增 compact 堆叠；`plugin_consent_modal` 宽度 540→420，允许联网行改纵向（**真机仍需确认**）。
- [x] **正在播放布局**：expanded 改为左侧 280 宽可滚动封面/信息/控制列 + 右侧弹性歌词列（不再 400+56+600 硬拼，1360+队列打开仍可容纳）；新增 medium 单列布局；为 compact/medium 歌词区提供固定高度滚动区。
- [x] **底栏视觉**：`player_bar` 左右两列各 200 宽（右侧 `Spacer` 贴右），中间控制列弹性；进度条随窗口变长，大窗口不再固定 360。
- [x] **曲目行交互**：当前曲目在曲目行/每日推荐/最近播放/歌单/在线行显示 `speaker.wave.2` + accent 标题；`track_row` 新增收藏按钮与 `ellipsis` 菜单（`track_add_queue` 调 `add_to_queue(id)`、`track_add_playlist` 打开根级 `add_to_playlist_modal`，选歌单调 `add_track_to_playlist(playlist_id, track_id)`，由 `Snapshot.playlist_add_tick` + 根 `Watch` 自动关闭）；后端补 `add_to_queue`、`add_track_to_playlist`；`Snapshot.playlists` 由 rebuild_view 始终刷新以便菜单/弹窗可用。
- [x] **歌单删除确认**：`playlist_delete` 改写入 `draft.delete_playlist_id`，`playlist_detail_page` 用 `Alert` 弹出 `delete_playlist_cancel` / `delete_playlist_confirm`，删除后页面切走即卸载弹窗。
- [x] **输入保留**：`search_input`、`folder_input`（expanded/compact）与 `lua_console_input` 去掉 `submit: clear`，回车提交后保留内容；Cookie 输入仍保留 `submit: clear`。
- [x] **图标**：顺序播放模式图标改 `line.3.horizontal`（now_controls / player_bar / settings 双端），队列按钮保持 `list.bullet`。
- [x] **歌词跟随与点击跳转**：后端 `sync_lyrics` 返回全部歌词并写 `LyricLine.progress`（千分比）、`Snapshot.current_lyric_id`、`lyric_scroll_tick`（活动行变化即递增）；`now_page` 三种尺寸歌词区用 `ScrollView(scroll_to: app.current_lyric_id, scroll_key: app.lyric_scroll_tick, anchor: 0.5)` 跟随，每行 `Button(lyric_line)` 调 `seek(line.progress)`。
- [x] **拖拽排序**：队列抽屉/队列底板/歌单曲目改用 `Reorderable`（`move_buttons: false`），移除 `queue_up`/`queue_down`/`playlist_up`/`playlist_down`；后端新增 `reorder_queue(from,to)`（保持当前曲目身份与播放不重启）与 `reorder_playlist(id,from,to)`；`QueueRow.id` 改为基于曲目 id 的稳定键。
- [x] **视觉与文案**：歌单列表图标块改为 `music.note.list`；移除首页底部空“原生测试版”卡片；眉题改为中文（本地曲库/查找音乐/我的歌单/偏好设置/专辑色调/接下来播放等）；搜索、账户、存储、插件页与后端状态文案移除“Lua 网关”“LILT_DATA_DIR”“128 kbps”等开发者用语，账户/插件/控制台提示改写为普通用户语言。
- [x] **验证**：`cargo fmt --all --check`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **72 passed / 2 ignored**（backend 13、lua 50、domain 4、core 2、audio 3）；`bern check --target windows` / `--target android` 均 **31 components / 1 window**；`bern build --target windows --release` 通过（EXIT=0，产物 `lilt/target/bern/windows/Lilt/lilt.exe`）。
- [x] **发布**：提交 `6f2cf73`，tag `v0.3.2-beta.2` 已推送；CI run **51792379697** success（prepare / windows-x64 / linux x86_64 / linux arm64 / android / release）；Release <https://github.com/houmu05/sulafat/releases/tag/v0.3.2-beta.2>（prerelease，19 资产）。`docs/BETA-RELEASE.md` 改写为 beta.2 验收记录，beta.1 归档到 `docs/BETA-RELEASE-0.3.2-beta.1.md`。
- [~] **未验证/边界**：未做 Windows/Android 原生点击、实拍或真机竖屏复核；隔离 GUI 冒烟本轮在当前会话未启动成功（CLI 未读到状态），新队列/歌单/拖拽/歌词/窄屏布局与 420 授权弹窗、Reorderable 拖拽手感均待实机确认；旧 TODO 项的“9 行歌词窗口”已被全量歌词 + 跟随滚动取代。

## 2026-12-25 发布 v0.3.2-beta.1 测试版（已完成）

- [x] **版本与提交**：`lilt/Bern.toml` 应用版本 `0.3.1` → `0.3.2`；提交 `b391f75`（`chore(release): prepare v0.3.2-beta.1 plugin manager and consent`），main 合并远程 `e4b4998` 后为 `387f718`（树与 tag 一致）。
- [x] **Tag 与 CI**：tag `v0.3.2-beta.1` 已推送；CI「Multi-platform beta packages」run **51787155283** success（prepare / windows-x64 / linux x86_64 / linux arm64 / android / release）。
- [x] **GitHub Release**：<https://github.com/houmu05/sulafat/releases/tag/v0.3.2-beta.1>，prerelease，19 个资产（Windows setup/zip、Linux x86_64/arm64 的 tar.gz/deb/flatpak、Android arm64 APK 及各 `.sha256`、`SHA256SUMS.txt`）；Android release keystore 已解码并通过证书指纹守卫。
- [x] **文档**：`docs/BETA-RELEASE.md` 改写为 0.3.2-beta.1 验收记录，0.3.1 记录归档到 `docs/BETA-RELEASE-0.3.1.md`。
- [~] **边界**：CI 构建产物未在 Windows/Android 真机实拍验收；在线音质 VIP/SVIP 提升与其他插件操作仍未真实联调。

## 2026-12-25 重新授权入口、插件仓库上传 GitHub 与使用声明（历史记录；后已随版本发布）

- [x] **拒绝后重新授权入口**：`PluginRow` 新增 `network` / `network_allowed`；后端 `plugin_network_info` 缓存原始 manifest 的白名单/meta/存储信息；`lilt-backend`/`lilt-core`/协议新增 `open_plugin_consent(id)`。设置→Lua 插件卡片在声明网络时显示 `plugin_network_btn_manage`（已允许→“网络权限”）或 `plugin_network_btn_regrant`（未授权/已拒绝→“重新授权”）按钮，点击重新弹出 `plugin_consent_modal` 并以已保存选择初始化开关，关闭后再次持久化并应用到运行时。
- [x] **上传 GitHub**：创建公开仓库 <https://github.com/houmu05/sulafat-plugins>，推送 `main`（`ee5fbad`、`27cc5c9`、`a374e32`）。
- [x] **使用声明**：在插件仓库 `README.md` 与 `docs/PLUGINS-NETEASE.md` §8 增加非官方第三方项目声明（与网易云音乐无隶属/合作/授权/官方支持；Web 接口非官方公开稳定 API，仅学习研究与技术交流；不提供/不托管/不分发音乐内容、不内置在线平台账号/私有接口/音源；不得绕过访问控制/会员/DRM/付费墙或替代官方客户端；作者独立开发/非官方背书、责任自负；尊重版权仅管理合法持有文件）。提交 `79b95a2`。
- [x] **验证**：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **70 passed / 2 ignored**；`bern check --target windows` / `--target android` 均 **24 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过。
- [~] **边界**：重新授权按钮只做了编译校验（`bern check`、`cargo check`）与离线持久化测试，未做 Windows 原生点击/截图验收；重新打开授权框/切换开关的端到端 UI 行为待实机确认；未重建发行包。

## 2026-12-25 Lua 插件首次网络访问授权（历史记录；后已随版本发布）

- [x] **授权模型**：`Persist.plugin_network_grants: HashMap<String, bool>` 按插件持久化网络访问选择（缺失=首次待确认，true=允许，false=拒绝）；`scan_plugins()` 对声明 `permissions.network` 且无记录的启用插件清空运行时 manifest 的 `permissions.network`（`host.http` 与 `download_media` 全部拒绝），并把插件名/meta、白名单域名列表、存储权限写入 `Snapshot.plugin_consent_*`。
- [x] **Lazer 风格授权弹窗**：新增 `plugin_consent_modal`（`Modal(width: 540)`，挂在根 `Stack`），显示插件图标/名称/`id · v版本 · provider · Lua`、网络访问权限白名单列表、`plugin_consent_allow` 开关（默认开）、本地数据存储说明与全宽 `plugin_consent_close` 关闭按钮；`set_plugin_consent_allow(allow)` 暂存开关，`confirm_plugin_consent()` 保存 true/false 并重扫（队列化下一个待确认插件）。
- [x] **白名单强制**：允许后恢复 manifest 的 host+port 白名单，仍由 `host.http` 的 HTTPS/主机匹配/公网 IP 预检/禁重定向强制；拒绝或未确认时白名单为空，任何网络请求失败；插件仍可离线加载/列出。
- [x] **验证**：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **70 passed / 2 ignored**（backend 12、lua 50、core 2、audio 3、domain 3；新增 `plugin_network_grants` 往返/旧 JSON 默认测试）；`bern check --target windows` 与 `--target android` 均 **24 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过。
- [~] **边界**：只做了编译与序列化单测，未在 Windows 原生窗口实拍授权弹窗/开关/关闭流程，也未验证拒绝后 host.http 在真实插件中的错误文案；拒绝后的界面重新授权入口见上一节；未重建发行包。

## 2026-12-25 Lua 插件移出 Sulafat：独立插件仓库与移除内置分发（历史记录；后已随版本发布）

- [x] **独立插件仓库**：在 `C:\Users\houmu\Documents\deepseek-harness\sulafat-plugins` 初始化新的独立 git 仓库（`main`）；包含 `plugins/sulafat.netease/`（`manifest.json`、`entry.lua`、`ncm/*.lua`）、`README.md`、`AGENTS.md`、GPL-3.0-or-later `LICENSE` 与 `.gitignore`。**已上传 GitHub**：<https://github.com/houmu05/sulafat-plugins>（公开仓库，`main` 已推送，含使用声明提交 `a374e32`、`79b95a2`）。
- [x] **移除 Sulafat 内置分发**：删除 `lilt/lilt-backend/src/builtin_plugins/`；移除 `BUILTIN_NETEASE_FILES`（`include_str!`）、`install_builtin_plugins()` 与 `scan_plugins` 中的自动安装调用；Lua 插件默认不再随 Sulafat 分发，用户需手动把插件文件夹复制到插件目录。后端 `netease_runtime_index()` 仍优先选择已安装的 `sulafat.netease`，并保留 `lazer.netease` 导入脚本作为后备。
- [x] **清理内置文案**：`lilt-ui` 插件页提示条改为“插件不随应用分发，需要自行复制到插件目录”；账户页改为“通过 Lua 网关连接”与手动安装提示；后端错误提示去掉“内置网易云网关会自动安装”；`README.md` 与 `scripts/build-windows-beta.ps1` 使用说明同步（脚本保持 UTF-8 BOM + 398 CRLF）。
- [x] **测试调整**：`lilt-lua` 移除依赖仓库内 `builtin_plugins` 路径的两个离线测试与 `bundled_netease_quality_selection_smoke` live 测试；保留 `LILT_NETEASE_PLUGIN` 指向外部插件目录的 `installed_netease_gateway_smoke`。
- [x] **验证**：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **69 passed / 2 ignored**（lua 50、backend 11、core 2、audio 3、domain 3；1 个离线 ignored + 1 个 live ignored）；`bern check --target windows` 与 `--target android` 均 **23 components / 1 window**；`LILT_NETEASE_PLUGIN=<sulafat-plugins/plugins/sulafat.netease> cargo test ... --test live_netease -- --ignored --nocapture` → 1 passed（搜索“周杰伦”5 首/首条《屋顶》`5257138`、歌词 1 候选、`stream` HTTPS `m701.music.126.net` mp3）。
- [~] **边界**：插件仓库未推送远端；插件专用的离线模型/quality 单测随插件从 Sulafat 移除，插件仓库暂未建立自己的测试工具；已安装到 `%LOCALAPPDATA%\Lilt\plugins\sulafat.netease` 的旧副本不会自动删除；未重建发行包、未做 Windows 原生窗口截图验收。

## 2026-12-25 Lua 插件设置：每插件启用开关与 Lua 控制台（历史记录；后已随版本发布）

- [x] **设置项/分组命名**：设置总览卡片与 `SettingsSection::Plugins` 标签改为“Lua 插件”（保留 `settings_plugins_btn` 与 `SettingsSection::Plugins`）；账户页提示同步改为“设置 → Lua 插件”；插件页说明文案改为内置网关/单插件开关，移除“闭源插件不随包附带”的旧文案。
- [x] **插件管理页参考 Lazer 重排**：新增 `Snapshot.plugin_count`（“N 个插件已安装”）；标题改为“插件管理”，右侧保留 Lua 总开关；提示条（图标块 + 沙箱/开关说明）、插件目录/状态/重载卡片；每个插件为卡片行：40×40 图标块、名称、`id · Lua · v版本`、权限、失败/禁用状态（仅必要时显示）、描述与右侧 `plugin_toggle` 开关；页尾保留 Lua 控制台。
- [x] **每插件启用开关**：协议 `PluginRow.enabled` + 命令 `set_plugin_enabled(id, enabled)`；后端 `Persist.disabled_plugins` 持久化禁用 id，`scan_plugins()` 对禁用插件仍校验清单并列出（状态“已禁用”）但不创建 VM，保留文件与隔离存储；切换后保存 `state.json`，Lua 开启时重扫并清空在线结果/账号。UI 每行新增 `Switch(id: plugin_toggle, checked: plugin.enabled)`；插件列表状态行区分已启用（accent）、已禁用（secondary）与失败（error）。
- [x] **Lua 控制台（运行时）**：`lilt-lua` 新增 `PluginRuntime::eval_console(source)`：在插件 VM 上临时安装 `print`（输出行捕获）、在相同 250k 预算/40s 墙钟下执行 `load(...).eval()`、恢复 `print=nil`；返回打印行与返回值（表格转 JSON），超时丢弃 VM 供下次重建；新增 2 个离线单测（print/表格/恢复全局、超时后重建恢复）。
- [x] **Lua 控制台（协议/后端/UI）**：协议新增 `run_lua_console(code)` 与 `Snapshot.lua_console_output`；后端在第一个已启用插件 VM 中执行并把输出/错误写入快照（Lua 关闭或无启用插件时写提示）；UI 新增多行 `TextInput(kind: multiline, id: lua_console_input)`、`lua_console_run` 运行按钮与输出面板（`keyboard` 图标，避开 WinUI 图标集不存在的 `terminal`）。
- [x] **离线与编译验证**：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **71 passed / 3 ignored**（lua 52、backend 11、core 2、audio 3、domain 3；1 个离线 ignored + 2 个 live ignored）；`bern check --target windows` 与 `--target android` 均 **23 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过（仅原有 `Appearance` 未用 import 警告）。
- [~] **未做原生验收**：新增每插件开关与控制台只经过编译/离线测试，未在 Windows 原生窗口点击验证或截图；未重建发行包。

## 2026-12-25 网易云 Lua 插件重写为 clean-room 网关与音质选择（历史记录；内置分发已由上一节迁出仓库取代）

- [x] **内置多模块网关**：`lilt/lilt-backend/src/builtin_plugins/sulafat.netease/` 升为 v0.2.0，拆为 `entry.lua` + `ncm/{config,store,model,wire,account,catalog,discover,social}.lua`；`lilt-backend` 用 `BUILTIN_NETEASE_FILES`（`include_str!`）内嵌并在 `install_builtin_plugins()` 写入插件目录。实现按公开参考（ncm-api-rs 等）clean-room 编写 NetEase eapi/weapi/web 协议（AES-CBC/ECB、textbook RSA、md5 digest、设备 Cookie 仅 eapi 注入），**未复制 `lazer.netease` 源码，未读取 Lazer `lua_plugin_data`**；后端优先选 `sulafat.netease`，本机 Lazer 导入脚本保留作后备。
- [x] **操作与清单**：`manifest.json` 网络白名单 4 主机（`music.163.com`、`interface.music.163.com`、`clientlog.music.163.com`、`*.music.126.net`），14 项 capabilities 与 auth `qr,sms,password,cookie,exportCookie`；`entry.lua` 覆盖账户（Cookie/密码/验证码/QR/logout/exportCookie）、目录（搜索/专辑/艺术家/歌单/收藏/歌词）、发现（首页/排行/推荐/电台）、社交（评论/一起听）与播报/上报操作，并统一映射网关错误为 `{error={code,httpStatus,reason}}`（鉴权→40/401，限流→429）。
- [x] **音质选择与会员封顶（插件侧）**：`describe()` 暴露 `qualities`（`standard/higher/exhigh/lossless/hires`，默认 `exhigh`，caps `free=higher`/`vip=lossless`/`svip=hires`）；`stream(id, quality)` 按 `model.membership`（SVIP=`vipRights.redplus`+`vipCode=300`；VIP=`associator.rights`/`vipType=11`/有效 `musicPackage`；否则 free）封顶并沿音质阶梯向下回退请求 `/api/song/enhance/player/url/v1`；`freeTrialInfo` 试用返回错误码 70；返回实际 `quality`/`membership`/`suffix` 等。
- [x] **应用侧音质入口**：协议新增 `OnlineQuality` 枚举、`Snapshot.online_quality`、`set_online_quality(quality)`；`Persist.online_quality` 持久化（默认 `exhigh`）；`lilt-core` 委托齐全；`lilt-ui` 设置→音频新增 `settings_quality_row` 与 `online_quality_picker`（expanded 行/compact 堆叠，胶囊 chips）；`play_online_track` 不再硬编码 `"low"`，按所选音质调 `stream` 并按实际 `quality` 写 `current_meta` / `online_status`；账户页文案改为“内置 Lua 网关”。
- [x] **离线与编译验证**：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **68 passed / 3 ignored**（lua 50、backend 10、core 2、audio 3、domain 3；1 个离线 ignored + 2 个 live ignored）；`bern check --target windows` 与 `--target android` 均 **23 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过（仅原有 `Appearance` 未用 import 警告）。
- [x] **live smoke（2026-12-25）**：`LILT_NETEASE_PLUGIN=<内置插件目录> cargo test --locked --offline -p lilt-lua --test live_netease -- --ignored --nocapture` → 2 passed：公开搜索“周杰伦”5 首（首条《屋顶》id `5257138`）、歌词 1 候选、`stream` 返回 HTTPS `m801.music.126.net` mp3；weapi 无效 Cookie `loginCookie` 返回错误 40、匿名 `session` null；QR web `qrKey/qrUrl/qrCheck` 返回 800/801/802；匿名音质封顶实测 `low→standard`、`high/lossless/hires→higher`（均 membership `free`）。未打印 Cookie、完整签名 URL 或请求头。
- [~] **未联网验证的操作**：除 search/lyrics/stream/session/loginCookie 拒绝态/qr* web 外，专辑/艺术家/歌单读写/收藏/推荐/首页/排行/电台/评论/一起听/上报等仅编译与部分离线模型单测，未真实联调；`loginPassword`/`loginCaptcha`/`sendCaptcha` 未做真实登录。
- [~] **VIP/SVIP 音质提升未实测**：无真实会员凭据；会员判定与 caps 仅离线单测覆盖（free/vip/svip/package/expired），未能验证 VIP→无损、SVIP→Hi-Res 的真实取流。
- [~] **音质 Picker 未实拍**：仅通过 `bern check` 两目标与 `cargo check -p lilt-ui`，未跑 Windows 原生窗口点击验证或截图；默认 `exhigh` 对未登录账号会被网关降到 `higher`，界面显示实际返回音质文案。
- [ ] **待办**：有真实账号时验证 VIP/SVIP 音质提升与登录态；按需把 QR/短信/密码登录及目录/歌单操作接到 UI；补 Windows 原生截图与发行包。

## 2026-12-25 许可证改为 GPL-3.0-or-later（历史记录；已随 v0.3.2-beta.1 起发布）

- [x] **决定**：按用户要求，项目原创代码与文档许可证由 GPL-3.0-only 改为 **GPL-3.0-or-later**（“either version 3 of the License, or (at your option) any later version”）。根 `LICENSE` 仍是 GPLv3 官方全文，only/or-later 共用同一文本，未改动。
- [x] **同步范围**：`lilt/Cargo.toml` `[workspace.package].license`（7 个成员包经 `license.workspace` 继承）；`scripts/build-windows-beta.ps1` 三处（THIRD-PARTY-NOTICES 头、`使用说明.txt` 许可证段、`BUILD-INFO.json`）；`README.md` 许可证段；`AGENTS.md` §1 工作树说明、目录树、§3.7、§7 核验口径；`docs/BETA-RELEASE.md` 0.3.1 记录与 `docs/BETA-RELEASE-0.3.0-beta.3.md` 工作树补记改为“tag 时点 only、工作树已 or-later”；下方旧“项目许可证：GPL-3.0-only”节保留为历史并加指向本节的说明。
- [x] **验证**：`cargo metadata --locked --offline --no-deps` 显示 7/7 自有包为 `GPL-3.0-or-later`；`scripts/build-windows-beta.ps1` 保持 UTF-8 BOM + 398 CRLF（无裸 LF），PowerShell Parser 语法解析通过。本轮未重跑测试/打包（改动仅许可元数据与文案，不涉及代码逻辑）。
- [ ] **待办**：既有发行 ZIP（含 v0.3.1）仍是 only 时点产物，未回写；下次按 §6 打包时自动带入 or-later 声明。

## 2026-12-25 v0.3.1 发布、首页/关于页描述移除与检查更新（已完成；发布边界见内）

- [x] **v0.3.1 发布**：`lilt/Bern.toml` 应用版本 `0.3.0` → `0.3.1`（`fab7c3e`）；删除首页底部面板的“单二进制 Rust 引擎 + Bern 原生界面…”描述行（`7c0e037`，保留“{platform} 原生测试版 / 版本”行）；tag `v0.3.1` 已重指到 `7c0e037`（首次误指 `fab7c3e`，远端旧 tag 已删）。CI「Multi-platform beta packages」首次 run 51766582416 success；重指后 run 51768771281 进行中，完成后以 `--clobber` 覆盖 release 资产。**含本轮竖屏 UI 与存储改动**（`5c25781` 是 tag 祖先，已用 `git merge-base` 与 tag 树内容核实）。
- [x] **关于页清理**：删除“Sulafat（天琴）是本地优先的音乐播放器：Rust 引擎负责…”与“测试版边界：…”两段描述（用户要求；工程口径本来就在 AGENTS/TODO，README 不受影响）。
- [x] **检查更新（新命令 `check_update`）**：协议 Snapshot 新增 `update_note`、Commands 新增 `check_update(current)`（core 委托齐全）；后端走后台线程 GET `https://api.github.com/repos/houmu05/sulafat/releases?per_page=15`（用列表端点因既有发布均为 prerelease，`/releases/latest` 会 404），跳过 draft、按版本序取最新（`compare_release_versions`：数值核心 + 预发布后缀，stable > pre-release），结果写入 `update_note`（发现新版/已最新/当前更新/失败摘要）。传输复用 `lilt-lua` 新增的 `app_https_get`（同一 WinHTTP 策略层：HTTPS-only、host 白名单 `api.github.com`、DNS 公网预检、禁重定向、2 MiB 响应上限；非 Windows 报“传输不可用”）。关于页新增 `about_check_update` 按钮（icon `arrow.clockwise`）+ `update_note` 文本行。**无自动下载安装**。
- [x] **本地验证**：`cargo fmt --all --check`；测试 **66 passed / 2 ignored**（backend 7→9：新增版本比较与 release 选取两测，纯离线 JSON）；`bern check` windows/android 均 **23 components / 1 window**。
- [x] **Android release 签名（自 v0.3.2 生效）**：本机无 JDK，用 OpenSSL 生成 PKCS12（`C:\Users\houmu\sulafat-keystore\sulafat-release.p12`，alias `sulafat-release`，RSA-2048，到期 2056-12-17，证书 SHA-256 指纹 `7abfdce0…9d6ae1a4`；密码存同目录，**不入库**）；四个 GitHub secrets（`ANDROID_KEYSTORE_B64`/`ANDROID_KEYSTORE_PASSWORD`/`ANDROID_KEY_ALIAS`/`ANDROID_KEY_PASSWORD`）已写入 `houmu05/sulafat`；工作流 Android job 新增 Decode keystore 步骤（secret 缺失回退 debug 签名并提示）与 `apksigner verify --print-certs` 指纹守卫（不符即失败）。Bern 侧机制核实自 `bern-backend-compose/project.rs`：Gradle signingConfig 读这四个 `BERN_ANDROID_*` 环境变量。
- [x] **发布记录归档**：`docs/BETA-RELEASE.md` 改写为 0.3.1 验收记录（19 资产、CI run 51768771281 success、debug 签名说明），beta.3 记录归档到 `docs/BETA-RELEASE-0.3.0-beta.3.md`；AGENTS.md §2 基线、§6.1a 签名条目、§9 索引同步。
- [~] **验证边界**：检查更新的真实 GitHub 请求**未在运行中的应用里端到端验证**（仅离线单测 + 编译）；Android/Linux 上该按钮会显示传输不可用摘要；`update_pending` 并发防护未实测。**release 签名链路未经 CI 实跑**——secrets 已配、工作流已改，但首个签名 APK 要等 v0.3.2 tag 触发才能证明（apksigner 指纹守卫会兜底）；v0.3.1→v0.3.2 的 debug→release 切换需真机验证一次“卸载后装新版、之后覆盖升级不卸载”。

## 2026-12-25 Android 竖屏 UI（compact 布局）与共享存储扫描硬编码（历史记录；已随 v0.3.1 发布）

- [x] **响应式断点**：`lilt/Bern.toml` 新增 `[layouts] compact_below = 900`。手机竖屏/横屏（宽度 <900 dp）走 compact 触摸布局；Windows 窗口 `min_width = 1360`、Linux 桌面同理不会低于 900，桌面渲染路径不变；Android 忽略声明窗口宽度、按真实屏幕宽度选择布局。
- [x] **手机外壳（`lilt-ui` 新组件）**：`root_shell` 改为 `Adaptive`：expanded 保留侧栏 + 底栏 + 队列抽屉；compact 走 `mobile_shell` = 页面滚动区（NowPlaying 全幅舞台，其余页 18 padding）+ `mini_bar` 迷你播放条（封面 38、标题/歌手、`mini_prev/mini_play/mini_pause/mini_next/mini_queue`，点击封面进正在播放，无当前曲时点击跳曲库）+ 5 tab 底栏 `tab_bar`（首页/搜索/音乐库[含专辑/艺术家]/歌单[含歌单详情]/设置，`Button.tab`/`tab_on` 样式，accent 高亮）+ 队列 `queue_sheet`（原生 `BottomSheet(detents: large, drag_indicator:)`，行/排序/上下移/移除与桌面抽屉同 id， scrim 点击或系统返回关闭）。
- [x] **各页 compact 变体**（`window.compact` / `Adaptive`，同一控件在 Adaptive 两个分支复用 id 是 Bern 认可语义）：home hero（`home_hero`：compact 118 封面两列 + 全宽播放按钮）、`daily_row`/`recent_row`/`track_row`/`online_track_row`/`playlist_track_row`（compact 收成“标题 + 艺术家·专辑”两行，隐藏艺术家/专辑列）、library 头部与分类/排序（`library_header`、`library_controls_row`：compact 分类 Picker 与排序分行）、专辑详情（`album_hero`：compact 132 封面 + 26 px 标题 + 按钮行）、歌单详情（`playlist_hero_row`：compact 操作按钮改 `Flow` 自动换行）、正在播放（`now_layout`：compact 单列 280 封面居中、28 px 标题、控件/进度同列，新增 `now_queue` 队列入口，歌词活动行降为 24/33、其余 19/27）、设置（`appearance_mode_row`、`settings_volume_row`、`settings_mode_row`[compact 改 IconButton]、`storage_scan_row`[compact 输入框全宽、按钮分行]；overview hero 的“调整外观”按钮 compact 隐藏；专辑卡 `Grid(min_width: 190/260)` 在 Compose 上自然降为 1–2 列，无需分支）。
- [x] **存储扫描去硬编码**：`data_dir()` 优先级 `LILT_DATA_DIR` → Android `bern::platform::external_files_dir()/lilt`（OnceLock 缓存，engine 线程首次解析；`%LOCALAPPDATA%\Lilt`、XDG、`.lilt-data` 回退保留）；Android 默认音乐文件夹 `/storage/emulated/0/Music`（`LILT_LIBRARY_DIR` 仍优先）；上次扫描的文件夹持久化到新字段 `Persist.library_folder`，重启后 `ensure_initialized` 恢复到 `state.folder`；`begin_scan` 空参数回退到已保存文件夹，且对 `/storage/` 前缀在未授权时返回 `storage_denied` 提示；设置→存储与首页的固定“Windows”文案改为快照字段 `platform_label`（如 `Android arm64` / `Windows x64`），存储路径文本改为运行时 `data_dir`。
- [x] **Android 所有文件访问**：`Bern.toml` `[targets.android]` 增加 `all_files_access = true`（清单加 `MANAGE_EXTERNAL_STORAGE` + ≤API29 旧存储权限）；协议新增命令 `grant_storage`（backend→core 委托齐全）；Snapshot 新增 `data_dir` / `platform_label` / `storage_android` / `storage_allowed`；设置→存储新增“共享存储权限”块（仅 Android 显示），`grant_storage_btn` 调 `bern::platform::ask_all_files()` 跳系统页，返回后经 `wake` 的 `all_files_answered` 轮询自动刷新 `storage_allowed`，首次授权且曲库为空时自动重扫。非 Android 端这些 API 是安全空操作（`all_files_allowed()` 恒 true）。
- [x] **本地验证**：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p …` → **64 passed / 2 ignored live**（backend 5→7：新增 `Persist.library_folder` 往返 + 旧 JSON 缺键回退、`platform_label` 形态；其余同上轮基线）；`bern check --target windows` → **23 components / 1 window**；`bern check --target android` → **23 components / 1 window**。修复了两类 DSL 错误：`Column`/`Row` 不支持 `width: fill`（仅 Button；Slider/TextInput 本就随父宽，已移除）与 `ScrollView` 无 `height` 属性（队列 sheet 改 `Stack(height: 340)` 包 `ScrollView`）；另把新增组件里 `=> action` 写在子节点前的顺序统一改为 `{ children } => action`。
- [~] **验证边界**：**没有在真机/模拟器实拍 compact 布局**——本机无 adb 设备，Windows 端宽度恒 ≥1360 只会编译校验 compact 分支。`bern build/package --target android`（APK）与 Windows release 本轮未重跑（check 已编译 glue）；`grant_storage` 跳系统页、授权返回刷新、`external_files_dir()` 实际落盘路径均待真机确认。桌面原生冒烟未重跑（expanded 分支的组件树只做了结构调整，id 与动作保持不变：`hero_play`、`now_play`、`settings_volume` 等不变）。
- [ ] **待办**：真机安装后补拍竖屏/横屏截图并回填 `docs/BETA-RELEASE.md`；确认 Android 分区存储下 `/storage/emulated/0/Music` 可扫；如 Bern 升级提供 TextInput 圆角再回看搜索框。

## 2026-12-25 Android beta.5 启动崩溃：libc++_shared.so 缺失（beta.6 修复，已完成）

- [x] **现象与根因取证**：用户安装 `Sulafat-0.3.0-beta.5-android-arm64.apk`（7,824,537 B；SHA-256 `b668b9e8ba753543acae9a95c8a13fad79b25638096e47a726093a28aaea1ed7`，run 51739074573）后启动即 `java.lang.UnsatisfiedLinkError: dlopen failed: library "libc++_shared.so" not found: needed by .../lib/arm64-v8a/libbern_app.so`。解包 beta.5 APK：`lib/arm64-v8a/` 只有 `libbern_app.so`（7,534,792 B）与 `libandroidx.graphics.path.so`（10,096 B）；NDK `llvm-readelf -d libbern_app.so` 的 DT_NEEDED 为 `libc++_shared.so libandroid.so libaaudio.so liblog.so libdl.so libm.so libc.so`，其中只有 `libc++_shared.so` 不是 Android 平台库。`lilt/Bern.toml` 的 `[targets.android]` 未设 `cxx_runtime`（Bern 0.7.1 默认 false），而 Bern 的 `crates/bern-backend-compose/src/lib.rs:825-842` 只在 `cxx_runtime = true` 时把 NDK sysroot 的 `libc++_shared.so` 复制到 `app/src/main/jniLibs/<abi>/`；链接命令行里的 `-lc++_shared` 来自 Luau 等 C++ 依赖的 NDK 动态 STL。
- [x] **修复（提交 `13e1d2d`）**：`lilt/Bern.toml` → `android = { min_sdk = 28, network = true, cxx_runtime = true }`；未改 Bern 源码、未手改 APK。`workflow_dispatch` 的 `version` 默认值同步改为 `0.3.0-beta.6`。
- [x] **CI 防回归**：`.github/workflows/multiplatform-beta.yml` 的 Android job 在打包后解包 APK，用 NDK `llvm-readelf -d` 读取 `libbern_app.so` 的全部 DT_NEEDED；缺任何一个既不在 APK `lib/arm64-v8a/` 又不在 NDK sysroot API-level 平台库目录（`sysroot/usr/lib/aarch64-linux-android/<api>/`）中的依赖即失败。用 beta.5 APK 在本地模拟该检查：只有 `libc++_shared.so` 报 MISSING（其余 6 个能在 sysroot 的 28/ 目录找到），说明该检查能拦住 beta.5 这类 APK。
- [x] **修复后重验**：workflow_dispatch run **51743443966**（`13e1d2d`）全绿。Android job 日志显示 APK 的 `lib/arm64-v8a/` 为 `libandroidx.graphics.path.so` 10,096 + `libbern_app.so` 7,534,792 + `libc++_shared.so` 9,485,032 字节，并输出 `libbern_app.so DT_NEEDED: libc++_shared.so ...`；新检查通过。本地 `bern check --target android` 通过（19 components / 1 window）；另在 Windows 用生成的 Gradle 工程直接 `assembleRelease`（本地变通：NDK clang launcher、build-tools 37 override、workspace 内 SDK 许可）得到 10,236,381 B APK，含 `libc++_shared.so` 9,290,184 B，闭包检查通过——本地产物不作为发布资产，本地变通未进仓库。
- [x] **发布与复核**：`v0.3.0-beta.6` prerelease，19 个资产，发布于 2026-12-25T07:10:47Z。从发布页下载 `Sulafat-0.3.0-beta.6-android-arm64.apk` 为 10,240,865 B，SHA-256 `87f41dbfab5189960a929b92951abe64873fea39a97e4d59d35478c77fee2a61`（与同名 `.sha256` 一致）；复核含 `libc++_shared.so` 9,485,032 B，`libbern_app.so` 的 NEEDED 与 beta.5 相同。未设置 `BERN_ANDROID_KEYSTORE` 时 CI 自动用 debug key，不同 runner 可能签名不同：若覆盖安装报签名不一致，先卸载 beta.5 再装 beta.6。**尚未在真机重新安装并启动 beta.6**（本机 `adb` 设备不可用），真机侧待用户安装后确认。

## 2026-12-25 上传 GitHub 与全平台 CI 构建（已完成）

- [x] **跨平台预检**：本地 `bern check --target linux`（gtk-linux）与 `bern check --target android`（compose-android）均通过（19 components / 1 window）；确认 `lilt/Cargo.lock` 为 crates.io 标准源且随 glue 复制，`bern` 系锁在 0.7.1；闭源 `lazer.netease` 未在工作树，自有 `sulafat.netease`（仅 `manifest.json` + `entry.lua`）随源码入库。
- [x] **Linux/Flatpak 数据目录**：`data_dir()` 在非 Windows 增加 `XDG_DATA_HOME` / `$HOME/.local/share/lilt` 回退，避免 Flatpak 只读 `/app` 下回退相对路径不可写；本地 Rust 单元测试与 `cargo fmt --all --check` 通过。
- [x] **GitHub 仓库与 CI 工作流**：公开仓库 `houmu05/sulafat`；workflow `.github/workflows/multiplatform-beta.yml` 构建 Windows x64（setup.exe + ZIP + CLI `--help` 冒烟）、Linux x86_64/arm64（tar.gz + deb + GNOME 48 Flatpak，x86_64 与 aarch64 各一）、Android arm64 APK（debug 签名侧载版），最后汇总 `SHA256SUMS.txt` 并发布 GitHub 预发布。**2026-12-25 run 51736064361（attempt 2，88a7971）全绿**：已发布 `v0.3.0-beta.4`（prerelease；19 个资产 = 9 个包文件 + `SHA256SUMS.txt` + 9 个单文件 `.sha256`）。Windows job 首次 attempt 在 Rust 单测下载时遇到 runner 的 `static.crates.io` DNS 瞬断，failed-job 重跑后通过。
- [x] **CI Bern 版本错配（window_drag E0063）**：`9a61947` 的 cargo wrapper 斜杠剥离让 `lilt/target/bern/**` 的 sed pin 失效，GTK glue 解析 `bern-gtk 0.7.3`（0.7.2 起 `ButtonProps`/`ContentButtonProps` 新增必填 `window_drag`）而 CLI 0.7.1 生成的 `ui.rs` 不写它 → Linux GTK 73 个 E0063（run 51732723179）；**不是 Android**（Android 走 Compose，run 51733237422 起 Android job 均成功）。`bb7d770` 修复 pin 后日志确认解析 `bern-gtk 0.7.1`。另 `cd upload` 后 gh 无 git 仓库导致 release job 失败，`7e81410` 加 `GH_REPO`、`88a7971` 加 `-R "$REPO"` 后 release 成功。详见 AGENTS.md §6.1a。

## ADR-001 2026-12-25：Phase 1 Backend 所有权核对（SQLite 项已移除）

- [x] **确认 Backend 是唯一业务状态所有者**：`lilt-backend::Backend` 持有曲库、队列、播放进度、歌单、Lua 运行时与 `AudioHandle`；`lilt-core::LiltEngine` 只缓存不可变 `Snapshot`、转发命令与记录修订事件，不另存业务状态。
- [x] **Audio Engine 生命周期归 Backend**：唯一 `AudioHandle::start` 在 `lilt-backend::ensure_initialized`；后台音频事件由 Backend 经 `wake` 消费。UI/Core 不直接创建或持有音频句柄。
- [x] **移除 UI 对 Audio Engine 的直接访问（核对）**：`lilt-ui` 依赖树 depth 1 只有 `bern` 与 `lilt-protocol`；UI 源码没有 `AudioHandle`/`AudioEvent`；`lilt-ui/Cargo.toml` 无 `lilt-audio`。
- [x] **统一 Command / Event / Snapshot**：`lilt-protocol` 定义 `Snapshot` 与 `Commands`；`LiltEngine` 在命令和 `wake` 后发布完整快照并记录 `BackendEvent::SnapshotPublished { revision }`；GUI 与生成 CLI 使用同一份协议与同一个运行实例。
- [x] **SQLite 项移除**：当前仓库没有 SQLite；用户明确“如果没有 SQLite 就移除‘确认 SQLite 单写者’这项”。未引入 SQLite，保留 Backend 独占写入的 `state.json`。客户端不直接写状态文件。
- [x] **Rust 测试**：`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **61 passed / 2 ignored live**（lua 48、backend 5、core 2、audio 3、domain 3），退出码 0。
- [x] **Bern 原生构建**：`bern check --target windows`（19 components / 1 window）与 `bern build --target windows --release` 在当前工作树通过。
- [x] **隔离测试目录真实播放**：短 ASCII `%TEMP%` 下 `LILT_DATA_DIR` 隔离数据、16 首演示 FLAC；`lilt play-first` 后《孤勇者》`playing=true`、`progress=4→14‰`；原生控件 `player_bar.bar_pause` → `playing=false`；`player_bar.bar_play` → 恢复播放、进度 `11→21‰`；`backend_revision` 随之递增。
- [~] **ADR 完整边界**：当前仍是单 GUI 进程内 Backend + Bern 自带控制通道；独立 Backend Daemon、单实例锁、IPC Server、IPC 客户端均为 Phase 2–3，未做。`lilt-backend` 仍通过 `bern` 使用协议宏/CommandError 等公共类型，未完成“Backend 不依赖 Bern 公共库”的最终拆分。
- [ ] **Phase 2**：单实例锁；Backend Daemon 启动/Ready/Shutdown；IPC Server；状态查询与健康检查。
- [ ] **Phase 3**：GUI 改 IPC 客户端、Snapshot 同步、Event 订阅与断线重连；验收 GUI + CLI 同控一个实例。
- [ ] **Phase 4**：Windows Named Pipes、Linux UDS、Android Service Adapter、系统媒体控制、崩溃恢复。
- [ ] **Phase 5**：构建脚本、三平台可执行文件、安装升级卸载、校验和、文档与验收。

证据与边界详见 [docs/ADR-001-DAEMON.md](docs/ADR-001-DAEMON.md)。

## 2026-12-25 项目许可证：GPL-3.0-only

> **同日更新（见下一节）**：按用户决定，许可证已由 `GPL-3.0-only` 改为 **`GPL-3.0-or-later`**。本节保留为采用 only 时点的记录，当前口径以下一节与 AGENTS.md §3.7 为准。

- [x] **根许可证全文**：新增根目录 `LICENSE`，为 GNU GPL v3 官方全文（29 June 2007；35,149 字节；SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`）。项目明确采用 **only**（仅 GPL v3），不是 `GPL-3.0-or-later`。
- [x] **Cargo 许可元数据**：`lilt/Cargo.toml` 的 `[workspace.package]` 新增 `license = "GPL-3.0-only"`；`lilt-protocol`、`lilt-backend`、`lilt-core`、`lilt-ui`、`lilt-domain`、`lilt-audio`、`lilt-lua` 7 个自有包均新增 `license.workspace = true` 并保持 `publish = false`。`cargo metadata` 核验 7/7 为 `GPL-3.0-only`。
- [x] **发行脚本与包元数据**：`scripts/build-windows-beta.ps1` 把根 `LICENSE` 列为必需输入并复制到 stage 根目录；包内使用说明新增“许可证”段；`BUILD-INFO.json` 增加 `license = "GPL-3.0-only"`；`THIRD-PARTY-NOTICES.md` 头部说明自有 workspace 包采用 GPL-3.0-only、第三方包保留各自许可。脚本保持 UTF-8 with BOM + CRLF，并通过 PowerShell 语法解析。
- [x] **文档同步**：`README.md` 新增人类向“许可证”段；`AGENTS.md` 更新工作树说明、目录树、§3.7 许可证与 §7 核验口径；`docs/BETA-RELEASE.md` 顶部工作树说明补记。`licenses/`、`legacy-desktop/licenses/`、`Cargo.lock` 依赖许可及 Windows 运行库条款保持原样。
- [x] **验证**：官方全文哈希/长度已核对；`cargo metadata --locked --offline --no-deps` 显示 7/7 自有包为 `GPL-3.0-only`；`cargo fmt --all --check` 通过；重新运行 `cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` 为 **62 passed / 2 ignored live**；`bern check --target windows` 通过（19 components / 1 window）；PowerShell 语法解析无错误、脚本保持 UTF-8 BOM + 398 个 CRLF。另在系统临时目录以 `-Version 0.3.0-gplcheck -SkipTests` 实跑完整打包与隔离冒烟：阶段目录含 35,149 字节 `LICENSE`、`BUILD-INFO.license = GPL-3.0-only`、使用说明“许可证”段、`THIRD-PARTY-NOTICES.md` 中 7 个自有包均为 `GPL-3.0-only`，冒烟通过；临时包随后删除，未写入 `artifacts/release`。
- [~] **未重建发行包**：现有 `artifacts/release` 的 ZIP 是之前产物，不带这次新增的根 `LICENSE` / `BUILD-INFO.license` / 新版说明；待下次打包自动带入。本轮没有伪造新 ZIP 或新校验和。

## 2026-12-25 正在播放页重设计与底栏封面入口（历史记录；后已随版本发布）

- [x] **正在播放页重设计**：`now_page` 占据内容视口，当前封面以 `blur: 72` 全幅铺底并叠 `surface.canvas` 0.72 阅读遮罩与 `accent` 0.07 薄染；左栏 400 宽放 400×400 封面、36 px 标题、歌手/专辑、收藏与查看专辑图标、完整播放控件与进度；右栏 600 宽放无卡片九行歌词（活动行 30 px bold accent，其余 24 px secondary）与歌词来源。去掉“NOW PLAYING · 歌词舞台”页眉、swatch 图例、信息说明卡与歌词面板边框。原生亮/暗截图 `artifacts/native-now-playing-20261225/now-playing-idol-{dark,light}.png`、`now-playing-lyrics-{dark,light}.png`。
- [x] **空播放态布局**：无当前曲时同样保留可伸缩的 `ScrollView` 舞台，空状态居中显示“从第一首播放”，底栏保持贴底；复测截图 `now-playing-empty-dark.png`。修复前曾出现舞台按内容收缩、底栏浮在页面中部的问题。
- [x] **点击底栏封面进入正在播放页**：有当前曲时底栏封面（含无封面占位）包在 `Button(id: bar_open_now, variant: barcover)` 中，`go(Page::NowPlaying)`；label 为“打开正在播放页：{当前曲名}”，无当前曲时不渲染。真实原生控件验收：Home → `ui activate player_bar.bar_open_now` → `state.page = NowPlaying`；Library（Enemy）重复通过。点击前实拍 `home-bar-before-click.png`。
- [x] **在本轮重构的舞台上复测既有控件**：`now_page.now_favorite` 使 `current_favorite` false→true（随后恢复）、`now_page.now_pause` → `playing=false`、`now_page.now_play` → `playing=true`；`now_page.now_open_album`、`now_page.now_seek` 等 target 均出现在 `ui inspect`。`ui inspect` 同时确认 `player_bar.bar_open_now` 及其含曲名的 label。
- [x] **原生构建/测试**：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **62 passed / 2 ignored live**（lua 49+1 ignored、backend 5、core 2、audio 3、domain 3；live_netease 另 1 ignored）；`bern check --target windows` → **19 components / 1 window**；`bern build --target windows --release` 通过。
- [~] **验证范围**：主验收窗口 1480×920（截图 1850×1150）；最小 1360×740 实拍 `now-playing-min-dark.png`，底栏贴底、左栏需要滚动，未宣称“全控件同屏”。歌词截图使用隔离测试目录中从演示 FLAC 复制出的 Enemy/Idol 文件 + 合成同名 `.lrc` 夹具（非实际歌词、未联网、未改演示源库）；未用真实账号/网易云歌词重跑本轮视觉，也未跑全量个人曲库与多 DPI 矩阵。
- [~] **当时未打新发行包**（后已随后续版本发布）：README（只改人类向特点）、AGENTS.md、本文件、docs/UI-UX-PLAN.md §8、docs/BETA-RELEASE.md 工作树备注已同步；ZIP 与 beta.3 二进制未重建。

## 2026-12-25 工作树 UI 改动（历史记录；后已随版本发布）

- [x] **浅色/深色主题 + 默认跟随系统（手动切换已持久化）**：`Appearance { System, Light, Dark }` 进入协议 Snapshot，`lilt set-appearance --appearance …` 命令写入 `state.json`；原生重启后实测 `appearance=Light` 仍在；`WindowSet(appearance: app.appearance, palette: app.palette)` 实时切换；亮/暗 accent 分别做 4.5:1 对比度校正；`Bern.toml` 主题默认 `system`。原生最终构建实测手动 Light/Dark 切换与截图；系统跟随的真实 Windows 设置变更**未实测**（避免更改用户系统主题）。
- [x] **设置页参考 Lazer**：设置总览改为两列带动态强调色图标块的大卡片 + “此刻的色调”专辑色 hero；外观子页改为标题=当前分区、说明 + 分组设置行（显示模式/当前强调色/字体）；设置页标题随当前分区变化。原生截图 `artifacts/native-ui-theme-20261225/`。
- [x] **主界面简化**：移除侧栏底部“本地优先/无账号·无遥测·原生播放”徽标；空库默认 hero 副标题改为“天琴 · 音乐播放器”。
- [x] **圆角补齐（可设项目）**：搜索分类、音乐库 tab、音乐库排序与外观显示模式的 Picker 全部用 `shape: capsule, style: chips`（独立胶囊）；不用 Bern 0.7.1 `style: segmented, shape: capsule`，因为实测暗色下选中项黑字叠白底不可读。
- [~] **搜索框圆角未做（明确限制）**：Bern 0.7.1 的 `TextInput` 无圆角属性，`style!` 也不支持 TextInput；WinUI 原生 TextBox 仍是默认小圆角、方框可见。用户选择**撤回仅 WinUI 原生视图、保持跨平台一致**；其它平台也仍用普通 TextInput。不要声称此框已圆角。
- [x] **音量弹层重做（由用户截图反馈触发）**：改为填满 Bern 240 DIP flyout 的横向卡（音量/百分比一行 + 横向滑条）；亮/暗均按真实原生控件打开并截图 `artifacts/native-ui-theme-20261225/volume-{light,dark}.png`。
- [~] **当时未打新发行包**（后已随后续版本发布）：README 已更新并引用新截图；旧 `docs/BETA-RELEASE.md` 是 beta.3 记录，未改写为 beta.4。Phase 1 后以 ADR 为准；最终打包/文档归档留待后续。
- [ ] **下一会话**：按用户最新要求实现自有网易云 Lua、上传 GitHub 并发布 win+Android+Linux 第一个全平台 beta1；本轮已暂停，不把未完成的插件/发布写成完成。已确认 Python 可访问网易云公开搜索/详情/歌词/播放 URL 接口（`music.163.com`、`*.music.126.net`）；仓库当前无跨平台 HTTPS 传输，Android/Linux 的 `host.http` 仍不可用。

## 0.3 2026-12-24 测试版 0.3.0-beta.3：网易云插件、受限网络与 Lazer 参考 UI

- [x] **Lazer 插件缓存核对**：找到本机 `%APPDATA%\dev.naominet\lazer_nextgen\lua_plugins\lazer.netease`（v1.3.8），核对其 `main.lua`/`ncm/*` 对 host 的依赖；记录在 [docs/PLUGINS-NETEASE.md](docs/PLUGINS-NETEASE.md)。
- [x] **授权边界**：该插件在市场为 closed-source / Private，**不复制进仓库、不放进 ZIP**；新增 `scripts/install-lazer-netease.ps1` 从本机 Lazer 导入源码文件，不碰 Lazer 的 Cookie/`lua_plugin_data`。
- [x] **受限网络 host**：`host.http` 在 Windows 使用 WinHTTP；仅 HTTPS、manifest host+port 白名单、DNS 全为公网 IP、禁自动重定向、响应 8 MiB/请求 2 MiB、头过滤防 CRLF；`download_media` 仅后端可用的 48 MiB 音频缓存入口。仍无 socket/WebSocket/timer/player/UI。
- [x] **crypto 子集**：补齐 AES-128/192/256 CBC/ECB + PKCS7（hex/base64 密文）、`rsa_modpow`（reverse/width/inputEncoding）；MD5/SHA/HMAC 等保留。KRC/AES 之外的 KRC/RSA 解密未做。
- [x] **预算校准**：每 Luau interrupt 计 1 单位（原 1000 会误杀网易云插件）；默认 250,000 单位 / 40s / 64 MiB 不变；无限循环仍超时重建。
- [x] **网易云接入**：搜索页新增“网易云搜索”与“网易云”tab；`search_online` 通过 `lazer.netease` 调 `search`，仅规范化元数据进 Snapshot；`play_online_track` 调 `stream(low)`、后端缓存 128 kbps 文件并交音频引擎，封面/歌词由插件取得。流 URL 不进入快照。
- [x] **账户入口**：设置新增“账户”页（Cookie 安全输入、登录/检查会话/退出）；`online_login` 只把 Cookie 发给插件自己的 storage，不写入快照/事件/日志。扫码/短信/密码/导出 Cookie 未接。
- [x] **Lazer 参考 UI 追加**：侧栏只留 `Sulafat` 字标（删除顶部图标+“天琴 · 本地音乐”）；设置→音频分组行；底栏音量竖向弹出小卡（`PopoverButton` + vertical Slider + 百分比；默认关闭）。首版被 Bern WinUI flyout 最小宽 240 DIP 撑成大灰方块，已用页面同色 presenter + 64×144 圆角卡修复，并实拍关闭/打开截图。
- [x] **自动化**：`cargo test --locked --offline ...` 60 通过（lua 48、backend 4、core 2、audio 3、domain 3；另 2 个 live 测试 ignored：HTTPS 权限 smoke、网易云插件 test）；`bern check --target windows`：19 components / 1 window；`bern build --release` 通过。live 插件测试通过真实网络验证 describe/search/lyrics/stream。
- [x] **整条 GUI 联网链路验证**：把应用 **和生成 CLI** 都复制到短 ASCII 路径后实测通过：启用 Lua→加载 `lazer.netease 1.3.8`→网易云搜索周杰伦 21 首→点《屋顶》→下载 `5257138.mp3`（5,105,833 字节）→播放进度前进、歌词/封面出现→原生截图。根因是长中文路径导致 Bern 控制 socket/CLI 发现失败；打包脚本的 smoke 已改为先复制 stage 到短临时目录。真实账号 Cookie 登录仍未测。
- [x] **打包 0.3.0-beta.3**：`scripts/build-windows-beta.ps1` 实跑通过（测试、19 components、release build、stage 短路径冒烟、ZIP、`.sha256`）；stage 内 README/docs 同步最终结果后重新生成 ZIP 与校验和，最终哈希以 `artifacts/release/Sulafat-0.3.0-beta.3-windows-x64.zip.sha256` 与当次交付回复为准。**闭源网易云插件不在包内**，只带 `tools/install-lazer-netease.ps1`。
- [x] **文档职责拆分**：根 `README.md` 只保留人类向的项目介绍、截图与项目级特点；原 README 的工程实现、本地能力与实测基线、测试版边界、构建/调试命令、发行产物信息、仓库结构与历史摘要迁入新建的根 [`AGENTS.md`](AGENTS.md)（§2–§9），并按 beta.3 现状纠正旧边界；`TODO.md` 保留任务/验证记录与对 AGENTS.md 的指引。**未重建发行包**：现有 `Sulafat-0.3.0-beta.3-windows-x64.zip` 内嵌的 README/docs 仍是拆分前版本。
- [x] **README 不写测试版环境**：纠正首版改写把测试版前提写成项目特点的问题——移除“启用 Lua 插件并导入本机 Lazer 中已安装的网易云音乐”整节、128 kbps 播放与 Cookie/账户页、测试版版本号、VC++ 发行包等当前 beta 的环境与发布细节；插件只以项目级方式介绍（Lua 插件扩展，接口范围见参考文档），README 回到项目定位、稳定特点与文档指针。这些测试版事实保留在 AGENTS.md §3.4/§4.2 与 `docs/BETA-RELEASE.md`；AGENTS.md §1/§9 已写明 README 不得写测试版特定环境、导入前提或 beta 专属细节的规则。
- [ ] **后续待办**：扫码/短信/密码登录与账号 UI、歌单/收藏写入、评论/排行榜/首页/一起听/电台/播放上报、封面缓存 LRU、在线队列持久化/切歌、SSRF DNS 固定与更多网络错误分支、旧设置子页统一成 Lazer 分组行、最小窗口/多缩放截图矩阵。

## 0.2 2026-12-24 测试版 0.3.0-beta.2：播放模式图标与圆角按钮

- [x] **播放模式状态进入快照**：协议新增 `PlaybackMode`，`Snapshot.play_mode` 由 `lilt-backend::cycle_mode` 与 `mode_label` 同步维护；GUI 不再靠固定图标表现模式。
- [x] **修复随机播放图标**：`Shuffle → shuffle`、`RepeatOne → repeat.1`、`RepeatAll → repeat`、`Sequence → list.bullet`；播放栏/正在播放页/设置→音频三处按 `play_mode` 条件渲染。默认模式 target 保留 `bar_mode`/`now_mode`/`settings_cycle_mode`，其他模式使用带后缀 target。
- [x] **按钮控件统一圆角**：`style!` 增加 `Button { corner: 10 }`、`IconButton { corner: 10 }` 基础规则；既有导航 11、卡片/设置 16、紧凑行 8、圆形播放 22 保留。
- [x] **UI/UX 规划**：新增 [docs/UI-UX-PLAN.md](docs/UI-UX-PLAN.md)，只依据已确认需求/现有实现记录颜色、圆角层级、字阶、布局、交互原则、P0/P1/P2 路线图与验收；**不根据深色界面推断使用时段/人群**。
- [x] **界面实测**：CLI 驱动四态切换，`ui inspect` target 与 `play_mode` 一一对应；截图确认 shuffle 交叉箭头、repeat.1、列表顺序图标与默认按钮圆角。图像在 `artifacts/native-beta-icon-20261224/`（主图 `bar-shuffle.png`、`settings-plugins-rounded-buttons.png`）。
- [x] **打包 0.3.0-beta.2**：脚本默认版本改为 beta.2 并加随机模式状态断言；实跑隔离冒烟通过并产出目录/ZIP/`.sha256`，截图 `artifacts/release/smoke-0.3.0-beta.2.png`。beta.1 记录归档为 `docs/BETA-RELEASE-0.3.0-beta.1.md`。

## 0.1 2026-12-24 测试版 0.3.0-beta.1：共享后端与 Lazer 风格 Lua 子集

### 已完成并实测

- [x] **Lazer Lua 参考核对**：读取官方站与 GitHub 源码，新增 [docs/LAZER-LUA-REFERENCE.md](docs/LAZER-LUA-REFERENCE.md)，记录清单、call 契约、沙箱/预算、provider 操作、错误码、host 能力与版本差异。明确“方言不同、只做离线子集”的表述红线。
- [x] **共享 Rust 后端**：新增 `lilt-backend` 持有曲库、队列、播放、收藏/歌单持久化、Lua 运行时等全局状态；`lilt-core` 只做 Bern 协议适配，不再含领域逻辑。
- [x] **Snapshot / Event 边界**：协议 `#[state] Snapshot` + `backend_revision`；`lilt-core` 在命令与 wake 后拉取不可变完整快照并产生 `BackendEvent::SnapshotPublished { revision }`（进程内有界日志 + `drain_events`）。GUI/CLI 仍用同一套协议命令并命中同一后端。
- [x] **Lua 清单/包（目录）**：`Manifest` 支持 Lazer 风格 id/name/version/apiVersion/type/provider/entry/description/author/capabilities/auth/permissions；校验并限额目录包（256 文件/8 MiB/2 MiB/200 字符）、路径与软链接；允许包内 Lua 模块与文本资源，忽略打包杂物；**不含 ZIP 安装器**。
- [x] **Lua 运行时**：入口只执行一次、`return { call = function(operation,args) ... end }`；每插件独立 Luau VM；危险全局置 nil；`require` 仅包内并缓存；默认 250,000 指令（每 interrupt 按 1000 近似计费）与 40s 墙钟；64 MiB 内存限制；超时惰性重建 VM 并保留 storage/log；数据边界拒绝函数/非法键/NaN/超深/超表。
- [x] **离线 host**：json/url/log/info/resource/storage/cookie/now/random_hex/sleep 与 crypto 的 md5/sha1/sha256/hmac/base64/xor/zlib；storage 按插件隔离持久化、未声明时读静默/写报错、1 MiB 上限；`host.http` 明确报不可用且不联网。
- [x] **后端接入**：设置→插件开关/重载加载示例或本地网关、`describe` 列表；运行时列表存于 backend，关闭清空；示例改为 Lazer 风格 gateway。
- [x] **自动化**：`cargo test --locked --offline` 共 53 通过（lua 41、backend 4、core 2、audio 3、domain 3）；`cargo fmt --all`；`bern check --target windows`（18 components/1 window）与 `bern build --target windows --release` 通过。
- [x] **原生实测**：短 ASCII `TEMP` 下启动新 `lilt.exe`，经生成 CLI 启用 Lua：示例与临时 storage 插件加载成功、`plugin_data/<id>/storage.json` 写成 `{"loaded":{"count":1}}`、`backend_revision` 随命令递增、关闭后清单清空。原窗口截图见 [artifacts/native-beta-lua-20261224/settings-plugins.png](artifacts/native-beta-lua-20261224/settings-plugins.png)。
- [x] **发行打包**：`scripts/build-windows-beta.ps1 -Version 0.3.0-beta.1` 实跑通过，产出 `artifacts/release/Sulafat-0.3.0-beta.1-windows-x64/`、同名 ZIP 与 `.sha256`、隔离冒烟截图；应用版本升至 `0.3.0`，`BUILD-INFO.appVersion` 从 `Bern.toml` 推导。
- [x] **文档**：README、ARCHITECTURE、本文件、新版 BETA-RELEASE 与 Lazer 参考均已补充结果、边界与验证命令；`0.2.0-beta.1` 验证记录归档为 `docs/BETA-RELEASE-0.2.0-beta.1.md`。

## 0. 2026-12-24 Windows x64 原生测试版 0.2.0-beta.1

### 已完成并实测

- [x] **git 基线**：`main` 分支；`7aa8667` 初始化；`.gitignore` 排除工具链、构建产物、演示数据、发行归档。
- [x] **旧预览隔离**：`desktop/` 与旧脚本/许可/演示数据 → `legacy-desktop/`；根 README/TODO 重写为原生主线。
- [x] **Sulafat 设计原生界面**：深墨底 + 动态强调色、V2 天琴座图标、左侧栏（首页/搜索/音乐库/正在播放/歌单/设置）、底部常驻播放栏、右侧可展开/收起队列抽屉；`bern check` 为 18 个组件、1 个窗口。
- [x] **首页**：推荐主推专辑（选曲目最多的本地专辑）、每日推荐 8 首（按当天日期散列稳定选择）、最近播放 6 首（持久化去重）、本地专辑卡片、重新扫描。
- [x] **搜索**：搜索框 + 歌曲/专辑/艺术家/来源分类 chips；全部/单类切换；中文/英文/拼音全拼与首字母；分页；来源显示本地曲库与 Lua 开/关状态。
- [x] **音乐库**：本地音乐 / 我喜欢 / 专辑 / 艺术家 四个 tab；排序选择器：加入时间、歌曲名、歌手名、收藏时间；专辑与艺术家卡片；分页 50。
- [x] **专辑详情**：大封面、标题、艺术家、年份（有则显示）、曲目数、总时长、格式与位深、按曲序曲目、播放专辑/播放全部、返回。
- [x] **艺术家详情**：头像式封面、歌曲数/专辑数、该艺术家的专辑卡片、歌曲列表、一键播放。
- [x] **歌单**：新建（UI 输入）、列表、详情、重命名、删除、播放、添加当前播放（去重）、移除、上移/下移曲序；持久化；真实 UI 流程创建并添加当前播放。
- [x] **播放队列抽屉**：底部栏右侧按钮展开/收起；当前项高亮、点击队列项播放、按歌曲名/歌手名排序、上移/下移、移除、不打断当前播放。
- [x] **正在播放**：大封面/占位、标题/艺术家/专辑、格式信息、**动态专辑强调色**、9 行歌词窗口 + 活动行高亮、喜欢/取消喜欢、查看专辑、完整播放控制、进度、音量。
- [x] **设置**：分类首页（外观/音频/插件/存储/关于）+ 子页与返回；外观显示当前强调色与来源；音频音量/模式；插件 Lua；存储文件夹扫描；关于版本与边界。
- [x] **动态专辑强调色**：Rust 解码封面（JPEG/PNG）→ 主色提取与 HSL 归一化（饱和度 0.45–0.82、亮度 0.54–0.70）→ `accent`/`on_accent` 语义色板 → `WindowSet(palette:)`；实测 4 张专辑产生不同强调色，无封面回退品牌 `#F0646C`。
- [x] **收藏与持久化**：`state.json` 保存收藏、收藏时间、加入时间、最近播放、歌单、音量；`lua.enabled` 保存 Lua 开关；`LILT_DATA_DIR` 可重定向。
- [x] **Lua 测试版（仅加载与展示）**：`lilt-lua` 接入引擎；`plugins/` 目录扫描、`manifest.json` 校验、Luau `describe` 调用、权限摘要、错误行、启用开关；`examples/plugins/sulafat-example` 示例；界面明示不提供音源/搜索/播放。
- [x] **AI 命令行与语义控件**：`bin/lilt.exe`、`skills/lilt/SKILL.md`；`ui inspect/activate/edit/submit/set-number/set-bool`、`window screenshot` 在真实窗口走通；协议命令以 `lilt` 命名空间调用。
- [x] **测试**：`cargo test` 14 个用例通过（domain 3、audio 3、lua 5、core 3：LRC 2 + 色板 1）；`bern check` 18 components/1 window；`cargo fmt`。
- [x] **真实数据验证**：16 首带封面 FLAC 全部缓存；1584 首 / 1038 张专辑全库首扫 14.5 s（冷）/4.4 s（热），封面缓存 1285 文件 / 466 MB；全库首页 Working Set 108.6 MB / Private 85.1 MB。
- [x] **原生发行脚本**：`scripts/build-windows-beta.ps1`（测试 → check → build → 组装 → 隔离冒烟：扫描/播放进度/暂停继续/Lua 开关与清单/截图 → ZIP + SHA-256）；处理了工作区中文长路径导致 Bern IPC 超长、`powershell` 5.1 stderr 误报、离线 Cargo 解析、安全警告弹窗等问题。
- [x] **文档**：根 `README.md`、`docs/BETA-RELEASE.md`、本文件、`docs/ARCHITECTURE.md`；发行包含 `使用说明.txt`、`BUILD-INFO.json`、`THIRD-PARTY-NOTICES.md`、`licenses/`、`examples/plugins/`。

### 本轮已确认的产品边界

- 本轮范围：本地版完整页面 + 动态专辑主题色；**在线歌词/封面补全与在线歌单下一轮**。
- Lua：只做开关 + 本地插件加载/校验/describe 展示，**不**接入在线搜索、歌词、音频或播放。
- 固定深色主题 + 动态强调色；无浅色主题；系统字体。
- 发行形式为免安装便携 ZIP（未签名，无 MSI）。

## 1. 下一优先事项

### A. 在线能力与插件

- [x] 外部 Lua 插件接入（`sulafat.netease` 独立仓库）：公开搜索、歌词、取流、按会员等级封顶的音质选择、Cookie 登录入口；受限 HTTPS `host.http`（Windows WinHTTP）、网络授权弹窗、插件商店、插件卸载、Lua 控制台。
- [~] **真实账号与联网回归**：真实 VIP/SVIP 音质提升与会员识别仅有离线单测（无真实凭据）；插件商店下载安装、检查更新、本地无歌词歌曲的在线歌词查找未做全量真实联网回归；写入类操作（歌单/收藏/评论/推荐/一起听等）未接 UI。
- [ ] 登录入口扩展：把插件已实现的扫码/短信/密码登录与退出/导出 Cookie 接到账户页。
- [ ] 本地歌曲自动补全封面与歌词（保守匹配、拒绝翻唱/钢琴版、本机缓存；关闭插件后隐藏匹配媒体）。
- [ ] 在线歌词/封面来源回退（如第三方源）的 Rust 原生 HTTP 客户端、限流/超时/重试/取消与缓存；保持「关掉插件 = 纯本地播放器」：中止在途请求、清空在线列表并断言零请求。
- [~] Lua 插件宿主超时/并发：单次 call 有预算/墙钟与 VM 重建，但 `scan_plugins` 仍在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`，无独立 worker/崩溃隔离。
- [~] 在线缓存 V1 治理已完成（FEAT-032：LRU/配额/租约/取消/恢复）；仍缺跨重启续播在队列中的在线曲目、V1.1 连续前缀 Range/ETag 续传与原生实机验证。

### B. 原生体验收口

- [x] 队列/歌单拖拽排序、队列与歌单分页（50 首）、删除歌单二次确认、全量歌词跟随与点击跳转、专辑/艺术家分页（30 张）、曲目行收藏与“加入播放队列/歌单”菜单。
- [ ] 歌单补充：从搜索/曲库多选加入、说明编辑；当前有“加入当前播放/曲目行加入歌单”。
- [ ] 搜索 `All` 页面只显示部分结果、无独立“查看全部”分页（各分类 tab 可看）。
- [ ] 队列虚拟化与“原始顺序/加入顺序”排序恢复；当前仅按歌曲名/歌手名排序，无清空队列按钮。
- [ ] 翻译合并歌词、逐字 YRC/TTML。
- [ ] 键盘快捷键（空格播放/暂停、Ctrl+K 搜索等）；键盘焦点与 UIA 审计；100%/125%/150% 多尺寸截图矩阵；窗口最小宽度与右侧队列同时打开时的极端布局测试。
- [ ] 我喜欢/最近播放/每日推荐的更多排序与推荐策略（当前每日推荐为日期散列，不含听歌偏好）；加入“最近加入”首页区块可选。
- [ ] 正在播放页/compact 布局的 Android 真机实拍与手感验收。

### C. 引擎、持久化与性能

- [ ] 曲库索引缓存（按 mtime/大小增量）——当前每次启动都重新解析标签；扫描取消与进度百分比。
- [x] 封面两级持久化缩略图（384/768px，2 个后台 Worker 有界调度、当前/相邻页优先、切页取消）与专辑聚类/分页；原图不再进入列表 UI。
- [~] 缩略图缓存清理策略（LRU）；启动/空闲/连续播放后的 Working Set 与 Private 曲线仍为单点读数，需设内存/包体门禁。
- [ ] 设置持久化补全：已保存收藏/加入与收藏时间/最近播放/歌单/音量/外观偏好/上次扫描文件夹/在线音质；播放模式、当前页/分页重启后不保留（按需增加）。
- [ ] 持久化回归单测（重启后收藏/歌单/最近播放/音量保留）。
- [ ] 播放格式矩阵（M4A/AAC/OGG/Opus 实听）、音频设备切换/独占/错误恢复；`seek` 边界与循环模式在结尾处的行为。
- [ ] 全库扫描时同时重建多份 `album_entries` 的性能优化；艺术家分组每页重建；缓存派生列表。

### D. 发行工程

- [x] 跨平台 CI（`.github/workflows/multiplatform-beta.yml`）：Windows x64 setup/zip、Linux x86_64/arm64 deb/flatpak/tar.gz、Android arm64 APK（v0.3.2 起 release 签名），最新 `v0.3.4-rc1` 19 资产已发布。
- [ ] MSI 安装器：当前用 Bern 原生 `setup.exe`（`installer = "exe"`）；MSI 此前在中文路径工作区因 makecab DDF 编码与 MSI 1631 失败，需在 ASCII 构建目录复查。
- [ ] 在另一台干净 Windows 机器与 Android 真机安装运行验证（当前仅开发机隔离数据目录+夹具库与 CI 构建）。
- [ ] Windows 代码签名与 SmartScreen；自动更新器（当前仅检查更新并显示提示）。
- [ ] 将页面/冒烟测试进一步自动化；若脚本或产品再改，重跑 `scripts\build-windows-beta.ps1` 并更新 `docs/BETA-RELEASE.md` 的校验和/大小/结果。

### E. 等待用户决定

- [ ] **外观 DPI 缩放**：Bern 0.7.1 无运行时 UI 缩放/字号缩放 API，系统 DPI 已自动跟随；是否接受仅“跟随系统”或改用分页/重载方案。
- [ ] **播放引擎**：当前为本机 Rust 引擎（Symphonia 解码 + rubato 重采样 + cpal 输出），在线插件解析后走同一引擎；是否更换。

## 2. 上下文重启后的第一件事

完整重启指引（阅读顺序、构建/调试环境、短 ASCII 路径与 TEMP 限制、live 测试、下一步）已集中到 [`AGENTS.md`](AGENTS.md) §6–§8。重启时先读 AGENTS.md、本文件与当前 `docs/BETA-RELEASE.md`；`README.md` 是人类向概览，不再承载工程细节。

- 工具链环境按 `AGENTS.md` §6.2 设置；当前测试基线为 **92 passed / 2 ignored**、`bern check` 双端 **31 components / 1 window**、release 构建通过（详见 `AGENTS.md` §7）。
- 应用 exe 与 CLI 都从短 ASCII 目录运行；不要删除 `.tools/`；旧 `legacy-desktop/` 已于 2026-12-27 移除，不要重新接回构建或交付。
- **重启 context 后的下一步**见 `AGENTS.md` §8 第 5 条：等待用户决定外观 DPI 与播放引擎方向；补 Android 真机验证；有真实账号时验收登录态、VIP/SVIP 音质与更多联网插件操作。下一步任务清单见本文件 §1。
