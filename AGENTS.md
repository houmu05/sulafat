# AGENTS.md — Sulafat / 天琴 AI 协作者指南

> 本文件面向 AI 协作者，保存**工程实现、本地能力与实测基线、当前边界、构建调试命令、测试口径与历史归档索引**。
> [`README.md`](README.md) 只保留给人类看的项目介绍与特点，不往里面写工程实现、测试边界或版本验证摘要。
> 任务清单、进度与验证记录写在 [`TODO.md`](TODO.md)；逐版验收记录写在 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md) 及其归档中。

## 0. 每轮更新记录与更改 ID 约定

- **每轮更新都必须在本文件顶部写一个 `## YYYY-MM-DD ...` 记录块，并在 `TODO.md` 同步。**
- 记录块必须分别列出**修复的问题**与**新增的功能**，每项带稳定更改 ID，格式固定：
  - 修复：`[FIX-NNN] 问题 → 修复内容（影响范围；验证口径）`
  - 新增功能：`[FEAT-NNN] 功能 → 实现内容（影响范围；验证口径）`
- `FIX-NNN` 与 `FEAT-NNN` 各自从 `001` 起全局递增、**不复用、不重排**；同一条更改只使用一个编号；验证口径必须如实区分“原生实测 / 仅单测与编译 / 未验证”，不得把未验证写成已完成。
- 历史轮次记录只追加，不改旧编号的含义。
- **UI/UX 变更标准流程**：任何 UI/UX 修改都必须**先生成渲染图/预览图给用户确认效果**，效果确定后再合并（提交/合入）；未确认前不得合并或视为定稿，只能保留在工作树草稿中并标注“待确认”。
- **提交前代码质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，其他任何更改在提交前都必须运行并全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录下使用 `.tools` 工具链，依赖 `lilt/deny.toml`）；任一项失败不得提交。这是代码质量保证。**上游告警例外**：仅由上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate` 等）可作为例外如实记录、不阻塞提交；本仓库自身代码的 warning/错误不可例外。

## 2026-12-27 发布 v0.4.1-alpha.5

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.5`，归档 `docs/BETA-RELEASE-0.4.1-alpha.4.md` 并刷新 `docs/BETA-RELEASE.md`）。

**修复**
- 无（本版汇总 `v0.4.1-alpha.4` 之后的 `FIX-029`–`FIX-032` 与 `FEAT-026`–`FEAT-032`，详见上方各轮记录与 `docs/BETA-RELEASE.md`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **151 passed / 4 ignored**、`cargo deny check`、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core` 通过；本次仅版本/文档变更，未重跑本地打包与原生界面/在线缓存实测，CI 产物待 tag 推送后构建）。

## 2026-12-27 在线流式缓存治理 V1（稳定键/Sidecar/配额/LRU/租约/取消/Spool）

**新增功能**
- [FEAT-032] Stream Cache Governance V1 → 新增 `lilt/lilt-backend/src/stream_cache.rs`（不引入 SQLite）：SHA-256 稳定 `RequestKey=Hash(provider+remote_id+requested_quality)`、`VariantKey=Hash(actual_quality+suffix)`（音质/后缀统一小写规范化），稳定数据路径 `<data>/streams/<provider>/<request-key>.<variant-key>.<suffix>` 与唯一 sidecar `<request-key>.<variant-key>.meta`（状态 `Writing/Complete/Invalid`，记录 key、provider/remote_id/音质/后缀、size、created_at/last_access、可选 etag/last_modified）；音频文件保留真实后缀，临时元数据 `<name>.meta.tmp.<nonce>` 通过 Windows `MoveFileExW(MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)`（失败回退 remove+rename）/Unix `rename` 原子替换，提交顺序为写数据 → `flush+sync_all` → `Running→Committing` CAS 仲裁（`DownloadControl` + `CancelToken`，取消后禁止提交，提交开始后取消不抢占）→ 写并同步临时 meta → 原子替换正式 meta；完整命中路径 A（免 resolve，仅 `Complete` 且 `actual_quality==requested_quality`、文件大小与 meta 一致，按最近访问选候选并先取得租约）与路径 B（resolve 后按 `(requested,actual,suffix)` 精确复用，降级缓存必须重新 resolve 才能命中）；配额默认桌面 512 MiB / Android 256 MiB、单曲按 48 MiB 预留账本 `Used+Reserved`、90% 触发 LRU 驱逐（按 `last_access` 旧到新）、100% 拒绝持久缓存，有效上限 `min(UserLimit, FreeSpace-Reserve)`，`Reserve=clamp(DiskTotal×2%,128MiB,512MiB)`，Windows `GetDiskFreeSpaceExW` / Unix+Android `statvfs` 查询且测试可注入，查询失败或空间不足退回会话 Spool；`CacheLease` RAII 覆盖当前下载 `.part` 与正在播放的完整缓存/Spool，`lilt-audio` 新增 `StreamGate::cancel()`/`StreamStatus.cancelled` 与 `AudioEvent::SourceReleased(PathBuf)`，后端仅在音频 worker 释放旧源后释放租约，`acquire_lease_for_path` 不等待恢复扫描以免阻塞本地播放；`last_access` 内存更新、最后租约释放时批量写回 meta；取消入口覆盖切歌/本地播放切换/清空队列末项/插件重载禁用卸载/Backend drop，取消不向等待缓冲或 gate 报告普通播放错误（`gate.cancel` 以 Interrupted 静默结束），且插件变更时停止正在读取增长文件的流；非持久化/配额不足/同键并发/响应 `Cache-Control: no-store` 或插件 `cachePolicy`/`cache_policy` 为 session/spool/no_store 时写入独立 `<data>/spool/<provider>/<nonce>.<suffix>`，租约全部释放后删除（该策略只表示不保留持久缓存，当前 `GrowingSource` 仍会写临时 spool，不承诺零落盘）；启动后台恢复扫描校验 JSON/文件大小、清理 `Writing`、损坏/孤儿/旧版 `<id>.<quality>.<actual>.<nonce>.<suffix>` 与 `.done`/`.meta.tmp.*`、清理整个 `spool/`，显式跳过 `streams/saf` 与媒体库/封面缓存；`docs/LAZER-LUA-REFERENCE.md` 补充 `stream` 可选 `cachePolicy` 字段（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`、`lilt/lilt-backend/Cargo.toml`（新增直接依赖 `sha2 0.10`，unix 目标新增 `libc 0.2`，均沿用既有 `Cargo.lock` 条目）、`lilt/Cargo.lock`（仅补 lilt-backend 的依赖边）、`lilt/crates/lilt-audio/src/lib.rs`、`docs/LAZER-LUA-REFERENCE.md`；验证口径：离线 `cargo test --locked --offline --workspace` **151 passed / 4 ignored**（audio 5、backend 85、core 4、domain 5、lua 52 + 2 ignored + 2 live ignored），`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny check`（`advisories ok, bans ok, licenses ok, sources ok`）、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core` 全通过；新增 `stream_cache` 单测覆盖 key 规范化、Windows 原子替换、完整命中音质匹配/降级精确匹配、恢复校验与孤儿/旧缓存清理且保留 `saf`、配额预留/LRU/租约保护、磁盘空间不足与探针失败回退 spool、取消/提交竞态与取消清理、Spool 与同键并发、`no-store` 拒绝提交、`cachePolicy` 解析、`last_access` 触达落盘、磁盘空间查询（Windows 实测读取当前卷）及 `legacy_done_cache_is_not_treated_as_valid_stream_cache`/`cancel_active_online_stream_cancels_token_and_gate`、audio `growing_source` 取消返回 Interrupted；**未在原生窗口或真实在线音源实测首播/缓存秒开/切歌取消/插件禁用/配额驱逐后的播放行为，未在 Windows/Linux 实测打开文件期间租约释放与删除时序及 Android 真机 `statvfs`/文件句柄行为，未真机验证带 `cachePolicy`/`no-store` 的真实响应，未重跑 `bern check` 与 release 打包（本轮未改 UI/协议；workspace 测试与 clippy 已编译 lilt-ui）**）。

**修复**
- [FIX-032] 旧在线流缓存无容量上限与清理、切歌不取消旧下载且可能继续提交 `.done`、按请求音质前缀匹配导致降级实际音质缓存冒充高音质请求、完整缓存播放期间可被清理，以及旧 `find_cached_online_stream_in` 忽略实际音质/大小与 nonce 导致无法复用且遗留文件永久堆积 → 替换为 `stream_cache` 治理：稳定键与 sidecar 校验、请求/实际音质双路径查找、配额预留与 LRU/租约保护、取消令牌+提交阶段仲裁+取消不报普通播放错误、启动恢复与旧目录清理；`online_play_audio_worker` 改用快速命中/精确命中/准备下载三路径，`apply_online_audio` 与 `load_track` 接入租约，`wake` 处理 `SourceReleased` 释放租约（影响范围：`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-backend/src/stream_cache.rs`、`lilt/crates/lilt-audio/src/lib.rs`；验证口径同上：151 passed / 4 ignored、fmt/clippy/deny/Android check 通过；**未做原生在线播放实机验证**）。

## 2026-12-27 本地每日专辑推荐引擎与播放队列短期意图/持久化（已确认，原生复核通过）

**新增功能**
- [FEAT-030] 本地行为驱动 + 确定性每日 8 张专辑推荐 → 新增 `lilt/lilt-backend/src/recommendation.rs`（独立 `recommendation.json` 原子持久化，不写 SQLite、不联网、不依赖账户）：专辑评分 `0.30R+0.25F+0.20D+0.15C+0.10E`（R 最近播放 7 天半衰期、F 收藏/专辑占比、D 30 天久未播放、C 完整播放占比、E 播放次数少/7 天内新导入加权），四类配额各 2 张（近期常听/重温经典/你的收藏/探索发现）且空额按候选类别轮转补位；用本地日期 + 持久化安装种子 + 无放回加权抽样生成，同日缓存固定不因播放/队列变化重算；曝光历史仅在实际构建首页时记录（同日去重、保留 30 天），按今天禁止重复/1–2 天 ×0.25/3–6 天 ×0.5/7–13 天 ×0.75/≥14 天 ×1.0 惩罚；无播放/收藏历史冷启动按确定性抽样并优先不同艺术家；`excluded_albums` 字段预留不喜欢/隐藏过滤；后端 `load_track` 记录每曲播放次数与最近播放时间、80% 进度或自然播完记录完成度；`build_home` 将四类写入 Snapshot 新字段 `recommend_recent/rediscover/favorite/explore`、`has_recommendations`/`has_rec_*`、`recommend_date`，移除旧“每日推荐 8 首歌曲”与 `play_daily` 命令；`lilt-ui` 首页按用户确认的卡片流参考改为四张封面拼图式推荐卡片（近期常听/重温经典/你的收藏/探索发现，顶部为两类推荐专辑封面网格、底部为类别标题/说明与两条专辑/推荐理由，移除 Hero UI 与 `recommended_album_card`，Hero 字段保留在协议/后端），新增命令 `play_recommendation_group(category)` 点击卡片播放该组推荐专辑并记录 `QueueOrigin::Recommendation`；HTML/CSS 预览 `vibe_images/sulafat-daily-album-recommendations-preview.png`（已确认）（影响范围：`lilt/lilt-backend/src/{lib.rs,recommendation.rs}`、`lilt/lilt-backend/Cargo.toml`（新增直接依赖 `chrono 0.4`，沿用既有锁定版本）、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-daily-album-recommendations-{mockup.html,preview.png}`、`artifacts/native-recommendations-20261227/home.png`；验证口径：独立干净工作树仅含本轮改动时离线 `cargo test --locked --offline --workspace` **126 passed / 3 ignored**（backend 63、domain 5、audio 3、core 4、lua 51 + 1 ignored、2 live ignored），当前工作树含并行未提交改动时 **133 passed / 4 ignored**；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny check`（`advisories ok, bans ok, licenses ok, sources ok`）、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core`、`bern check --target windows` 与 `--target android` 均 **49 components / 3 windows**、`bern build --target windows --release` 通过；短路径隔离实例 `C:\Users\houmu\svrec`（16 首/8 张专辑夹具）原生实测首页显示四张推荐卡片与真实封面、四类各 2 张、`has_recommendations` 与 `recommend_date=2026-12-27`，截图 `artifacts/native-recommendations-20261227/home.png`；原生 `ui activate --target home_page.rec_play_explore` 后队列载入 ORIGINS 与十一月的萧邦共 4 首并开始播放 `ORIGINS 01`；**未跨真实日期验证次日轮换（仅单测覆盖日期变化）、未在 Android 真机复核**）。
- [FEAT-031] 播放队列短期意图信号与本地队列跨会话持久化 → `lilt-domain` 新增 `QueueOrigin`（`UserAdded/AlbumPlayback/PlaylistPlayback/Recommendation/AutoQueue`）并让 `Queue` 与曲目同步维护来源（`replace_with_origin(s)`/`append_with_origin`/`origins()`）；后端在各播放入口标注来源（`play_album` 在首页播放 Hero 记为 `Recommendation`、歌单 `PlaylistPlayback`、单曲/搜索/最近/手动加入 `UserAdded`、在线缓存单曲 `AutoQueue`），队列替换/追加/排序/移动/拖拽/移除均保持来源对齐；`build_queue_signals` 生成短期队列上下文（当前播放专辑 100；`UserAdded` 90/`AlbumPlayback` 80/`PlaylistPlayback` 70/`Recommendation` 50/`AutoQueue` 25；队列内多曲专辑至少 75；同艺术家按 60/90 比例；按 `queue_touched_at` 2 天半衰期衰减、随机模式 ×0.5；队列已有专辑降低重复权重最高 75%），推荐生成时 `Score'=0.85×Score+0.15×Q`，队列变化**不**触发当日缓存重算（仅下次日生成/无刷新命令首版）；`Persist` 新增 `queue_tracks/queue_origins/queue_current/play_mode/queue_touched_at`，队列变化/切歌/模式切换写入 `state.json`，启动时恢复本地曲目队列、顺序、当前索引与播放模式（**不持久化临时推荐权重；在线缓存单曲沿用既有边界不跨重启持久化；重启不自动开播、不重复计入播放统计**）（影响范围：`lilt/crates/lilt-domain/src/lib.rs`、`lilt/lilt-backend/src/{lib.rs,recommendation.rs}`；验证口径：干净工作树/当前工作树测试、格式、clippy、deny、双端 `bern check`、Android check 与 Windows release 构建结果同 FEAT-030，另含 `queue_origin` 领域单测与 backend `queue_persistence_round_trips_and_old_state_defaults_to_empty`、`queue_signals_distinguish_origins_and_multi_track_albums`、`queue_snapshot_mirrors_local_tracks_and_restores_order_current_and_mode`；推荐模块 `queue_signal_scores_respect_origin_decay_shuffle_and_duplicate_penalty`、`queue_changes_do_not_regenerate_same_day_recommendations`；短路径隔离实例原生实测点击推荐卡片后 `state.json` 写入 4 条 `queue_tracks`、来源均为 `Recommendation`、`queue_current=1`、`play_mode=RepeatAll`、`queue_touched_at` 更新，强制关闭并重启后 `queue_count=4`、顺序与当前索引（ORIGINS 02）恢复、`play_mode=RepeatAll` 且 `has_current=false` 不自动开播；**未做真实鼠标拖拽/排序来源保持的交互实测**）。

**修复**
- 无（本轮为本地推荐与队列意图功能；原首页固定“曲目最多专辑”无轮换、每日推荐歌曲按 UTC 日期换批的问题随 FEAT-030 一并替换解决）。

## 2026-12-27 提交前质量门槛复核（fmt / clippy / cargo-deny 全绿）

**新增功能**
- 无（落实 AGENTS §0 提交前质量门槛：`lilt/deny.toml` 新增 `[advisories] ignore`，对 Bern 0.7.1 锁定依赖链中无法在当前版本修复的两条上游既有公告 `RUSTSEC-2026-0543`（chrono 0.4.46 unmaintained）与 `RUSTSEC-2026-0724`（zbus 5.19.0，修复需 zbus 6.x 而 Bern 0.7.1 要求 `^5`，且为 Linux 专属依赖）按公告 ID 精确忽略并写明原因，不影响其他公告拦截；影响范围：`lilt/deny.toml`、`AGENTS.md`、`TODO.md`；验证口径：在 `lilt/` 使用 `.tools` 工具链实跑 `cargo fmt --check`、`cargo fmt --all --check`、`cargo clippy -- -D warnings`、`cargo deny check` 全部通过（`advisories ok, bans ok, licenses ok, sources ok`））。

**修复**
- 无（质量门槛配置补全，未改动业务代码）。

## 2026-12-27 歌词三层视觉状态、居中平滑滚动与手动滚动暂停跟随（预览待确认）

**新增功能**
- [FEAT-029] 歌词三层视觉权重、居中平滑滚动与手动滚动暂停跟随 → 协议 `LyricLine` 新增 `distance`（0 当前、±1 上一句/下一句、其余 ≥2/≤-2）与命令 `set_lyrics_browsing(browsing)`/`follow_lyrics()`，`lilt-core` 转发；`lilt-backend` 的 `sync_lyrics_inner` 按活跃行计算 `distance`，手动滚动（`lyric_follow_paused`）或滚动结束 3 秒冷却期间继续更新当前行/层级/卡拉 OK 填充但不递增 `lyric_scroll_tick`，`wake` 到期自动恢复并递增滚动；`follow_lyrics`、切歌、点击歌词 seek 会重置暂停并重新居中，离开正在播放页也会清除暂停状态；`lilt-ui` 的 `lyric_line`/`_compact`/`_large` 保留透明内容 `Button`（无背景卡片），整行按层级以 `opacity` + `animate: smooth` 过渡（当前 1.0、上下句 0.75、其他 0.42），主歌词叠放 secondary 与 accent 两层 `Text` 用 `opacity` 平滑交叉过渡、当前行继续使用 `lit` 逐字填充，翻译保留 secondary；四个歌词 `ScrollView`（expanded/large/medium/compact）使用 `scroll_to: app.current_lyric_id`、`scroll_key: app.lyric_scroll_tick`、`anchor: 0.5` 并绑定 `browsing: draft.lyrics_browsing`，`now_page` 用 `Watch` 把 browsing 与 compact 歌词视图切换同步给后端；新增 backend 单测 `lyric_tiers_and_manual_scroll_follow_pause_resume`；静态预览图 `vibe_images/sulafat-now-playing-lyrics-states-preview.png`（源 `vibe_images/sulafat-now-playing-lyrics-states-mockup.html`，HTML/CSS 静态渲染，**界面改动待用户确认，未提交/未合并**）（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`lilt/deny.toml`、`vibe_images/sulafat-now-playing-lyrics-states-{mockup.html,preview.png}`；验证口径：离线 `cargo test --locked --offline --workspace` 当前工作树 **127 passed / 4 ignored**（backend 62、audio 5、core 4、domain 4、lua 52 + 2 ignored + 2 live ignored；含同工作区并发未提交的在线边下边播/Linux HTTPS/每日推荐改动）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo check -p lilt-ui`、`bern check --target windows` 与 `--target android` 均 **50 components / 3 windows**、`bern build --target windows --release` 通过；`cargo deny check` 全通过（`advisories ok, bans ok, licenses ok, sources ok`；`lilt/deny.toml` 新增 `[advisories] ignore` 精确忽略并注明原因：`RUSTSEC-2026-0543` chrono 0.4.46 unmaintained（无修复版本）、`RUSTSEC-2026-0724` zbus 5.19.0（修复需 zbus 6.x，而 Bern 0.7.1 要求 `^5`），二者均由 Bern 0.7.1 锁定依赖链引入）；**未在原生窗口/Android 真机实测滚动动画、手动滚动暂停与 3 秒恢复、居中位置及预览图确认**——本机已有运行中的 Sulafat 实例占用单实例互斥锁，未做隔离实例原生截图）。

**修复**
- 无（本轮为歌词视觉状态与滚动跟随新增功能；旧歌词所有行视觉权重相同、当前行未固定居中与手动滚动后仍被自动滚动打断的问题随 FEAT-029 一并解决）。

## 2026-12-27 补充提交前代码质量门槛约定

**新增功能**
- 无（文档约定更新：§0 与 §1 新增“提交前代码质量门槛”，除 UI 方面 `lilt-ui` 界面/样式更改外，其他更改提交前必须全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`；影响范围：`AGENTS.md`；验证口径：文档变更，未改动代码）。

**修复**
- 无。

## 2026-12-27 在线播放边下边播（10 秒预缓冲/完整缓存秒开）与 Linux HTTPS 传输（工作树草稿）

**新增功能**
- [FEAT-027] 在线播放边下边播（Lazer 式 10 秒预缓冲） → `lilt-lua` 新增流式响应回调 `ResponseSink` 与公开 `download_media_stream`（Windows WinHTTP / Android `HttpURLConnection` / Linux rustls 统一按块回调，保留白名单/DNS 公网校验/禁重定向/请求头过滤/48 MiB 响应上限）；`lilt-audio` 新增 `StreamGate` 与 `GrowingSource` 及 `AudioHandle::load_stream`（对 Symphonia 暴露不可 seek 的增长文件，按下载进度阻塞读取；音频线程在 `load`/`seek`/`stop`/退出时通过 `interrupt` 中断阻塞读取并返回 `AudioError::Interrupted`，不当作播放错误上报；M4A 若 `moov` 位于 `mdat` 之后在探测失败时等待完整缓存后再按普通文件重试）；`lilt-backend` 的 `online_play_audio_worker` 先按 `(provider, remote_id, 请求音质)` 扫描 `<data>/streams/<provider>/<id>.<quality>.<actual>.<nonce>.<suffix>` 的 `.done` 完整缓存，命中即不联网秒开，未命中则解析取流后在后台线程下载，按搜索时长与插件 `size` 或 `bitRate` 估算约 10 秒字节数（未知回退 256 KiB，最小 64 KiB）预缓冲达标后才发 `PlayAudio` 并在后台继续下载到完成（写 `.done` 标记）；`apply_online_audio`/`load_track` 通过 `stream_gates` 把 `StreamGate` 传给 `load_stream`；旧版无 `.done`/无音质后缀的流缓存不复用（会重新下载）；下载失败清理未完成文件并经 `gate.fail` 报错；新增单测 `lilt-lua::http::tests::linux_body_readers_decode_chunked_and_length_limited_bodies`、`lilt-audio::tests::growing_source_waits_for_more_bytes_then_reports_eof_or_failure`、`lilt-backend::tests::online_start_buffer_targets_ten_seconds_with_fallbacks_and_clamps`/`cached_online_stream_requires_matching_quality_and_done_marker`（影响范围：`lilt/crates/lilt-lua/src/{http.rs,runtime.rs,lib.rs}`、`lilt/crates/lilt-audio/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：Windows 离线测试/`cargo clippy --locked --offline --workspace -- -D warnings`/`cargo fmt --all --check` 通过；**未在原生桌面应用内实测首播 10 秒预缓冲、播放中不卡顿、完整缓存命中秒开、seek 到未下载位置与失败回退，待用户在 Windows/Linux 实机测试**）。
- [FEAT-028] Linux HTTPS 传输与流式响应 → `lilt-lua` 新增 `cfg(target_os = "linux")` 的 `rustls 0.23`（`ring`/`std`/`tls12`/`logging`；`Cargo.lock` 新增 `rustls`/`ring`/`rustls-webpki`/`rustls-pki-types`/`untrusted`）传输：从系统 CA bundle（`/etc/ssl/certs/ca-certificates.crt` 等）加载根证书、`TcpStream` 直连、只协商 HTTP/1.1 且不跟随重定向、支持 `Content-Length` 与 `Transfer-Encoding: chunked`、响应行/头 64 KiB 与无上限体按调用方 48 MiB 截断、默认 `User-Agent: Sulafat/0.3` 与 `Accept-Encoding: identity`；`host.info().features` 在 Linux 也声明 `http`；`deny.toml` 许可白名单新增 `ISC`（`ring`/`untrusted`/`rustls-webpki`）；`app_https_get`（检查更新）、`download_media` 与 `download_media_stream` 在 Linux 均可工作；新增 ignored live 测试 `lilt-lua::http::tests::live_https_stream_sink_smoke`（影响范围：`lilt/crates/lilt-lua/{Cargo.toml,src/http.rs,src/host.rs,src/runtime_tests.rs,src/crypto.rs}`、`lilt/deny.toml`、`lilt/Cargo.lock`；验证口径：WSL Debian + rustc 1.100.1 实测 `cargo test --locked -p lilt-lua --lib` **52 passed / 2 ignored**、`cargo clippy --locked -p lilt-lua --lib -- -D warnings` 通过、live `live_https_permission_smoke` 与 `live_https_stream_sink_smoke` 通过、`live_bilibili` **1 passed**（search 5 首、standard/exhigh 取流、专辑曲目与二次搜索）；Windows `cargo check --locked --offline --target aarch64-linux-android -p lilt-lua` 通过；**未在 Linux 桌面应用内构建/运行实测；Linux 传输为直连 TCP + 系统 CA，不支持 `HTTPS_PROXY`/系统 HTTP 代理设置**）。

**修复**
- [FIX-031] Linux 请求重复发送 `User-Agent` 导致 Bilibili 搜索返回空结果 → Linux `send` 改为仅在插件请求头未提供 `User-Agent`（大小写不敏感）时追加默认 `Sulafat/0.3`，插件自带的 UA/Referer 保持唯一（Bilibili live 测试从搜索 0 首恢复为 5 首并通过；影响范围：`lilt/crates/lilt-lua/src/http.rs`；验证口径：WSL `cargo test --locked -p lilt-lua --test live_bilibili -- --ignored --nocapture` **1 passed**；Windows/Android 传输不受影响）。

## 2026-12-27 修复 Android 音频输出断开误报与 SAF 下载、打开“我喜欢”重试在线同步（工作树草稿）

**新增功能**
- [FEAT-026] 打开“我喜欢”按需重试在线喜欢同步并补齐 Android 在线能力声明 → `lilt-backend` 新增 `Backend.favorites_sync_last` 与 `maybe_start_online_favorites_sync()`，在进入 `Page::Library`（当前为 `LibraryTab::Favorites`）或 `set_library_tab(LibraryTab::Favorites)` 且启用 Lua 时按 15 秒节流重新触发 `start_online_favorites_sync()`，避免登录或启动时一次同步失败后列表长期为空；`lilt-lua` 的 `host.info().features` 在 Android 也声明 `http`（与现有 Android JNI `HttpURLConnection` 传输一致），并同步更新 `runtime_tests` 的 features 断言（影响范围：`lilt/lilt-backend/src/lib.rs`、`lilt/crates/lilt-lua/src/host.rs`、`lilt/crates/lilt-lua/src/runtime_tests.rs`；验证口径：离线 `cargo test --locked --offline --workspace` 当前工作树 **115 passed / 3 ignored**（backend 50、audio 5、core 4、domain 4、lua 52 + 1 ignored、2 live ignored；含同工作区并发未提交的流式在线播放/Linux rustls 改动，本轮改动单独验证时为 111 passed / 3 ignored）、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-audio -p lilt-lua` 通过；**未在 Android 真机验证插件联网、登录与在线喜欢显示**）。

**修复**
- [FIX-029] SAF 媒体库下载报「当前媒体库使用系统文件夹授权（SAF），暂不支持直接下载到媒体库目录」 → `download_current` 移除 `download_unsupported` 早退：本地文件夹继续写入 `Sulafat Downloads/`，SAF `content://` tree 改为先下载到 `<data>/downloads/stage-<pid>-<nonce>/`，再调用 `bern::platform::export_path(&staged, tree_uri)` 写入授权目录（由 Bern Android `exportPath` 创建文档并处理重名编号），结果 URI 作为下载结果路径并写入 `local_online_links`，反馈显示 `folder_label` 解码后的相对路径；新增 `DownloadTarget` 与测试 `download_target_uses_document_tree_export_for_saf_libraries`（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线测试、`cargo clippy`、Android `cargo check` 通过；**未在 Android 真机实测 SAF 导出写入与只读目录失败分支，未确认下载后自动重扫描能立即列出文件**）。
- [FIX-030] Android 本地播放频繁出现「播放失败：The requested device is no longer available. For example, it has been unplugged.」 → 根因是 cpal/AAudio 在应用切后台、音频路由变化或输出设备断开时通过流错误回调报告 `StreamError::DeviceNotAvailable`，原实现直接作为致命 `AudioEvent::Error` 上报并清空当前播放；`lilt-audio` 改为错误回调发送 `StreamError`，worker 识别 `DeviceNotAvailable` 后丢弃旧输出流、每 250ms 重建默认输出流，并按 `base_ms + rendered_frames` 计算的位置重新打开当前播放（兼容 `load_stream` 流式播放的 `StreamGate`）且保留暂停状态，恢复期间不再产生「播放失败」；非设备不可用错误仍按原路径上报；新增 `stream_error_is_recoverable` 单测，并修复同文件并发流式改动引入的 `io_other_error`、`too_many_arguments`、`redundant_closure` clippy 告警（影响范围：`lilt/crates/lilt-audio/src/lib.rs`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线测试当前工作树 **115 passed / 3 ignored**（含同工作区并发改动；本轮改动单独验证 111 passed / 3 ignored）、Android `cargo check` 通过；**未在 Android 真机复现 AAudio 断路/后台切换后的自动恢复**）。

## 2026-12-27 发布 v0.4.1-alpha.4

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.4`，归档 `docs/BETA-RELEASE-0.4.1-alpha.3.md` 并刷新 `docs/BETA-RELEASE.md`）。

**修复**
- 无（本版汇总 `v0.4.1-alpha.3` 之后的 `FIX-020`–`FIX-028` 与 `FEAT-016`–`FEAT-025`，详见上方各轮记录与 `docs/BETA-RELEASE.md`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**、`cargo deny check` 与 `cargo audit` 通过；本次仅版本/文档变更，未重跑本地打包与原生界面实测，CI 产物待 tag 推送后构建）。

## 2026-12-27 清理 clippy 警告并接入 cargo-deny 检查

**新增功能**
- [FEAT-025] 接入 `cargo deny` 依赖审计配置 → 新增 `lilt/deny.toml`（许可白名单 `0BSD`、`Apache-2.0`、`Apache-2.0 WITH LLVM-exception`、`BSD-2-Clause`、`BSD-3-Clause`、`GPL-3.0-or-later`、`MIT`、`MPL-2.0`、`Unicode-3.0`、`Unlicense`、`Zlib`，`confidence-threshold = 0.9`）；`.tools/cargo` 安装 `cargo-deny 0.22.3`；无 `deny.toml` 时默认 licenses 策略会拒绝全部依赖（仅 `advisories`/`bans`/`sources` 通过），补配置后 `cargo deny check` 结果为 `advisories ok, bans ok, licenses ok, sources ok`（仅依赖重复版本 `duplicate` warning）（影响范围：`lilt/deny.toml`；验证口径：`cargo deny check` 退出码 0；**未接入 CI**）；`.tools/cargo` 另安装 `cargo-audit 0.23.0` 并执行 `cargo audit`（RustSec 2026 数据库 1691 条 advisory）：**0 个 vulnerability**，9 条 `unmaintained` warning（`chrono 0.4.46`、`paste 1.0.15`、`ttf-parser 0.25.1`、`zbus_names 3.0.0/4.3.5`、`zvariant 4.2.0/5.15.1`、`zvariant_derive 4.2.0/5.15.1`，均显示无可用修复升级），退出码 0。

**修复**
- [FIX-028] `cargo clippy --workspace -- -D warnings` 存在 45 处 lint 失败 → `lilt/crates/lilt-audio/src/lib.rs` 修复 `unnecessary_unwrap`（`if self.resampler.is_none()` 改 `if let Some(resampler) = self.resampler.as_mut()`）与 `collapsible_if`（合并为 let-chain）；`lilt/lilt-backend/src/lib.rs` 经 `cargo clippy --fix` 自动修复 39 处（`collapsible_if`、`needless_borrow`、`map_entry`、`redundant_closure`、`manual_is_multiple_of`、`useless_conversion`、`chunks_exact`、`manual_clamp` 等），手工修复 5 处（`lookup_online_lyric_worker` 加 `#[allow(clippy::too_many_arguments)]`、`repeat_n` 替代 `same_item_push`、去掉 `format_data` 多余括号、`added_at` 排序改 `sort_by_key`+`Reverse`、色彩饱和度改 `clamp(0.45, 0.82)`）；`cargo fmt --all` 重新格式化（影响范围：`lilt/crates/lilt-audio/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 通过，离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**；无新增单测，未做原生窗口实测）。

## 2026-12-27 账户登录平台选择与长链接二维码修复（预览待确认）

**新增功能**
- [FEAT-024] 多插件登录平台选择 → 协议新增 `AccountGatewayRow`（`id/name/provider/qr_supported/cookie_supported/selected`）、`Snapshot.account_gateways`/`show_account_gateway_picker` 与命令 `select_online_gateway(id)`，`lilt-core` 转发；`lilt-backend` `Persist` 新增 `account_gateway: Option<String>` 持久化选择，新增 `any_gateway_declares_auth`/`gateway_display_name`/`gateway_supports_auth_at`/`gateway_login_capable`/`account_gateway_candidates`/`account_gateway_index`/`account_gateway_supports`，`refresh_online_provider_name` 重建网关行并把 `online_provider`/`online_qr_supported`/`online_cookie_supported` 切换为所选平台能力（无选择时仍按 cookie→qr→任意 provider 回退兼容单插件）；`online_login`/`start_qr_login_internal`/`refresh_online_session`/`online_logout`/`favorite_gateways` 统一按所选平台限定能力，切换时取消二维码、清空可见账号与在线喜欢缓存、刷新会话，若当前在设置→账户且新平台支持扫码则自动重新生成二维码；网关候选与显示名完全由已启用插件的 manifest `provider` 与 `describe.providers[]`（name/auth）动态生成，不包含任何平台 ID/名称硬编码，`gateway_login_capable` 接受任意已声明的登录方式（排除仅 `exportCookie`），未来新增 Lua 插件会自动出现在选择列表；`lilt-ui` 在多个可登录网关时于设置→账户插入「登录平台」行（`settings_account_gateway_row`，使用 `ForEach + Flow` 自动排列并换行任意数量的胶囊按钮 `account_gateway_on`/`account_gateway`，新增 `Button.plat`/`plat_on` 样式）；新增 backend 单测 `account_gateway_selection_persists_and_scopes_login_capabilities`（cookie/qr/sms 三个模拟网关）；原生预览图 `vibe_images/sulafat-account-gateway-preview.png`（**界面改动待用户确认**，未提交/未合并）（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-account-gateway-preview.png`；验证口径：离线 `cargo test --locked --offline --workspace` **109 passed / 3 ignored**（backend 47，含新增网关选择单测与 3 网关泛化断言）、`cargo fmt --all --check`、`bern check --target windows` **50 components / 3 windows**、`bern build --target windows --release` 通过（构建前需清理 PATH 引号以免 `vcvarsall.bat` 报错）；短路径隔离实例 `C:\\Users\\houmu\\sv8` 装入 `sulafat.bilibili`+`sulafat.netease` 并原生实测（`Flow` 泛化前的同位置胶囊构建）：账户页显示「登录平台」两个胶囊，默认选中哔哩哔哩；原生点击 `settings_page.account_gateway[sulafat.netease]` 后 `online_provider=网易云音乐`、`state.json` 的 `account_gateway=sulafat.netease`、二维码自动刷新；再点击 `settings_page.account_gateway[sulafat.bilibili]` 切回哔哩哔哩；`Flow` 泛化后已完成 `cargo check`/`bern check`/release build，但本机安装版 Sulafat 实例（`%LOCALAPPDATA%\\Programs\\Lilt\\lilt.exe`）运行中占用单实例互斥锁，未再次启动隔离实例复测多平台换行；**未做真实账号登录后的会话/退出/喜欢同步联调，未在 Android 设备复核**）。

**修复**
- [FIX-027] 哔哩哔哩等长扫码 URL 报「登录链接过长，无法生成二维码」 → `lilt/lilt-backend/src/lib.rs` 内置 QR 编码器由固定 Version 5-L（最多 106 字节）扩展为按文本长度自动选择 Version 1–10（Level L，最多 271 字节）：补齐 RS 分块表与多块数据/纠错码交织、V7+ Version Info（BCH `0x1F25` 两处写入）及多对齐图形坐标表（V7 `[6,22,38]` 等）；保留 mask 0 与格式信息；`qr_generate_matrix` 对 NetEase 42 字节 URL 选 V3（29×29，PNG 296px），对 139 字节 Bilibili `scan-web` URL 选 V7（45×45，PNG 424px）；同步更新单测 `qr_image_generator_builds_versioned_png_and_login_requires_lua`（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：单测通过，并使用 Python `qrcode`（EC L / mask 0 / 强制 8-bit byte 模式）比对 V3 与 V7 矩阵 FNV-1a 哈希一致（`0x8ca839c7f0c78023` / `0x68472078d7af33f5`），隔离实例账户页已成功显示 Bilibili 二维码（`qr_state=waiting`、`qr_has_image=true`，预览图见上）；**未用手机实际扫码并确认登录**）。

## 2026-12-27 移动端 compact 界面适配（预览待确认）

**新增功能**
- [FEAT-023] 移动端（compact）界面适配改版 → `lilt/lilt-ui/src/lib.rs` 仅调整手机竖屏/窄窗口路径：底部 `mini_bar` 改为圆角卡片（`Stack.mobmini` + `trackbtn` 内容按钮），`tab_bar` 改为悬浮圆角 Dock（`Stack.mobdock`、`Button.tab`/`tab_on` 重定义），选中 tab 为「图标 + 文字」accent 胶囊、未选中 tab 仅保留图标（全部 `tab_*`/`tab_*_on` id 与动作不变）；compact 搜索页改为全宽 `TextInput` + 下一行 `search_button`（`width: fill`）/`clear_search` + 分类 `SearchTab` 胶囊（`Adaptive(id: search_bar_row)`），无结果且处于「全部」时显示居中空态卡片；compact 音乐库分类由 `Picker(library_tabs)` 改为 `Flow` 胶囊按钮 `lib_tab_tracks/favorites/albums/artists`（含 `_on` 高亮变体，页面眉题改为「音乐库」）；compact 歌单新建与歌单详情重命名改为输入框与按钮纵向堆叠（`Adaptive(id: playlist_compose_row)` / `playlist_rename_row`，`new_playlist_input`/`create_playlist`/`playlist_rename_input`/`playlist_rename` id 不变）；compact 正在播放页拆出 `now_actions_compact`（音质 `Menu(now_quality_picker)`、下载 `now_download`、查看专辑 `now_open_album`）与 `now_controls_compact`（`now_seek`、`now_mode*`、`now_prev`、`now_pause`/`now_play`、`now_next`、`now_queue`、`now_volume` Popover），顶栏放折叠 `now_collapse`、`now_info_toggle` 与 `now_show_lyrics`/`now_show_cover`（新增会话字段 `LiltDraft.now_lyrics_view`，在封面与逐行歌词+译文视图间切换），底部常驻迷你曲目行（封面 42、标题/艺术家、`now_favorite`/`now_unfavorite`）与进度/播放控制，解决此前控件夹在信息与 320px 固定歌词框之间、控制区随滚动移出的问题；参考用户提供的移动端设计图重做了卡片、胶囊、间距与层级，但**未照搬**不存在的搜索历史、头像、设置搜索/网络代理/听歌统计等模块，也未改动桌面 expanded/large/medium 路径与后端协议。新增静态预览 `vibe_images/sulafat-android-mobile-refresh-preview.png`（源 `sulafat-android-mobile-refresh-mockup.html`，展示音乐库/搜索/歌单/正在播放封面与歌词五屏，HTML 静态渲染，**非 Android 真机或模拟器截图**）；**按 AGENTS §0 UI/UX 流程，本界面改动标注「待确认」，仅保留在工作树，未提交/未合并**（影响范围：`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-android-mobile-refresh-mockup.html`、`vibe_images/sulafat-android-mobile-refresh-preview.png`；验证口径：`cargo fmt -p lilt-ui --check`、`cargo check --locked --offline -p lilt-ui`、`bern check --target windows` 与 `--target android` 均 **50 components / 3 windows**；离线 `cargo test --locked --offline --workspace` 当前工作树 **109 passed / 3 ignored**（其中 backend 47 含同工作区并发未提交的账户网关改动，本 UI 轮未新增单测；若不含该并发改动为 108 passed / 3 ignored）；**未在 Android 真机/模拟器或 Windows 原生窗口实测**，仅完成 Android/WinUI 两端 DSL 静态校验与宿主 `cargo check`，预览图为 HTML 示意图）。

**修复**
- [FIX-026] 移动端紧凑布局在窄屏下拥挤/控件错位 → 搜索页原「输入框 + 搜索 + 清除」同一行在 360dp 宽度被挤压且长状态文案占顶部、结果空态重复多张卡片，改为全宽输入 + 独立操作行 + 分类胶囊 + 单一居中空态卡片；歌单页新建/重命名输入框与按钮同排导致窄屏文字截断，改为 `Adaptive` 在 compact 纵向堆叠并全宽主按钮；音乐库分类 `Picker` 下拉不如触控胶囊直接，改为 Flow 胶囊；正在播放 compact 将播放控件从长滚动内容中拆出为底部常驻区并使用圆角迷你条/悬浮 Tab Dock（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：同 FEAT-023——`cargo fmt -p lilt-ui --check`、`cargo check --locked --offline -p lilt-ui`、双端 `bern check` **50 components / 3 windows**、离线测试当前工作树 **109 passed / 3 ignored**；**未做 Android 真机/模拟器实测与 Windows 原生窗口回归**，界面改动待用户确认预览图后合并）。

## 2026-12-27 新增哔哩哔哩 Lua 插件（sulafat.bilibili）

**新增功能**
- [FEAT-022] 哔哩哔哩 Lua 网关 → 在独立插件仓库 `../sulafat-plugins/plugins/sulafat.bilibili/` 新增 `sulafat.bilibili`（v0.1.0，`provider=bilibili`）：`manifest.json` 声明 9 项网络白名单（`api.bilibili.com`、`passport.bilibili.com`、`www.bilibili.com`、`*.hdslb.com`、`*.bilivideo.com`、`*.bilivideo.cn` 及 `*.bilivideo.{com,cn}:8082` 媒体端口、`lrclib.net`）与 `storage: true`；`entry.lua` + `bili/{util,errors,ids,store,http,wbi,pager,models,auth,catalog,stream,lyrics}.lua` 实现操作表（`describe/session/loginCookie/qrKey/qrUrl/qrCheck/logout/search/song/album/albumSongs/stream/lyrics/playlists/playlistSongs/favorites/setFavorite/addToPlaylist/createPlaylist/artist/artistSongs/artistAlbums/homeFeed/albums/charts/recommendations/radio/comments` 及 snake_case 别名）；参考 `Yuelioi/bpi-rs` 的公开端点/参数与已安装 Lazer 社区插件 `community.bilibili.music` 的调用结构，适配 Sulafat Luau host 子集（仅 `host.http`/`host.crypto`/`host.storage_*`/`host.cookie_*`/`host.json_*`/`host.url_*`/`host.now`；不使用 `host.add_setting`/`host.http_json`/Lazer 页面 API）。要点：WBI 签名（md5、salt 30 分钟内存 + 6 小时 storage、失败刷新重试）；`buvid3/4` 设备态持久化；匿名响应 `Set-Cookie` 不再并入登录 Cookie 并清理无 `SESSDATA` 的脏 `session_cookie`；`/x/player/playurl` DASH 音轨按档位选择（`standard→30216`、`higher→30232`、`exhigh→30280`、`lossless/hires→30251/dash.flac`，缺失回退最接近 AAC），只保留白名单 CDN（优先 443 URL）、带 `Referer`/`User-Agent` 头与真实 `quality`/`bitRate`，180s 缓存并在 15s 重试内轮换 `backupUrl`；歌词先取站内字幕拼 LRC，LRCLIB 兜底（无结果 `code=70`）；QR 登录补 `from=main_web` 并返回裸 URL；收藏夹默认夹读取上限 120 行/次。同步新增可选联网测试 `lilt/crates/lilt-lua/tests/live_bilibili.rs`（`LILT_BILIBILI_PLUGIN=<插件目录> cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`），更新插件仓库 `README.md`/`AGENTS.md`，并把插件复制到本机安装插件目录 `%LOCALAPPDATA%\Lilt\plugins\sulafat.bilibili`（影响范围：`../sulafat-plugins/plugins/sulafat.bilibili/`、`../sulafat-plugins/README.md`、`../sulafat-plugins/AGENTS.md`、`lilt/crates/lilt-lua/tests/live_bilibili.rs`、本机已安装插件目录；验证口径：live 测试 **1 passed**——公开 `describe`（provider=哔哩哔哩、auth=qr/cookie）、`qrKey` 返回 32 字符 key 且 `qrUrl` 指向 `account.bilibili.com`、无效 `loginCookie` 返回 `code=40, httpStatus=401`、公开 `search`（“音乐”5 首；“周杰伦 晴天”3 首）、`stream` standard/exhigh 返回 HTTPS CDN 且 `download_media` 下载 `standard` 1,305,890 字节（`ftyp` m4a 头）、歌曲查询 `lyrics` 1 候选 2045 字节 LRC（LRCLIB；匿名无字幕的合集视频返回 `code=70`）；离线 `cargo test --locked --offline --workspace` **108 passed / 3 ignored**（新增 live_bilibili 1 ignored）、`cargo fmt --all --check` 通过；**未验证**：真实账号扫码/Cookie 登录与登录态字幕、收藏/歌单写入（`favorites`/`setFavorite`/`playlists` 等未联调）、原生应用内重新加载插件/网络授权/搜索播放与歌词界面；插件文件已复制到本机安装插件目录但未启动应用复核）。

**修复**
- 无（本轮为新增插件）。

## 2026-12-27 新增移动端 compact 布局静态预览图

**新增功能**
- 无（仅生成移动端静态设计预览图，非功能变更）。

**修复**
- 无（补充 `vibe_images/sulafat-android-compact-preview.png` 与源文件 `vibe_images/sulafat-android-compact-mockup.html`，覆盖最新 compact 布局的音乐库顶部分类 Picker、迷你播放条、底部五 Tab 与正在播放 compact 页面；HTML 静态渲染，非 Android 真机/模拟器截图）。

## 2026-12-27 修复艺术家重复项与无边框播放页顶部黑条

**新增功能**
- 无（本轮为两项问题修复）。

**修复**
- [FIX-021] 相同艺术家的不同标签写法被拆成多个艺术家卡片（如 `Avicii Martin Garrix Simon Aldred` 与 `Avicii,Martin Garrix,Simon Aldred`、`Bao The Whale Overspace` 与 `Bao The Whale,Overspace`） → `lilt/lilt-backend/src/lib.rs` 的 `artist_entries` 改为按 `artist_group_key`（NFKC/小写/空白归一 + 按逗号、斜杠、`&`、分号、括号、`·`、`×`、连字符等分隔并去除 `feat/ft/and/the/with` 后排序去重的词集合）分组；`artist_display_name` 优先选出现次数最多的写法，平局优先带分隔符写法再按字典序；`build_artist_detail` 的歌曲过滤与专辑卡片过滤改用同一 `artist_group_key`（含 track artist 与 album_artist 匹配）；新增 backend 单测 `same_artist_tag_variants_merge_into_one_entry_and_detail`（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **108 passed / 2 ignored**（backend 46）、`cargo fmt --all --check` 通过；**未在真实曲库界面下复测具体重复艺术家页面**）。
- [FIX-022] 无边框窗口播放页顶部出现一条实色黑条、无法沉浸 → `lilt/lilt-ui/src/lib.rs` 移除 `shell_adaptive` 中播放页外层的 `window_titlebar` 条，将 `now_page` 改为接收 `borderless` 参数并在 `now_stage` 背景层之上的内容列顶部放入透明 `window_titlebar`（`WindowDragArea` + 右上角窗口控制），播放页背景使用全幅 `now_stage` 透出、内容整体下移 56px 避免遮挡返回按钮；修复初次尝试把浮层放在外层 Stack 默认居中对齐导致按钮错位到右侧中部的问题；同步更新 `shell_adaptive`/`medium_shell`/`mobile_shell` 的 `now_page` 调用（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：离线测试 **108 passed / 2 ignored**、`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、`bern build --target windows --release` 通过；隔离实例用 3 首 WAV 夹具播放并实拍 `vibe_images/sulafat-now-playing-immersive-preview.png`，确认右上角按钮位置正确、背景全幅、返回按钮在下方可点；**夹具无封面，未用真实带封面曲目复核模糊背景透出效果**）。
- [FIX-023] 无边框窗口控制按钮在播放页/内容区常驻深色方形底，不够透明 → `lilt/lilt-ui/src/lib.rs` 的 `IconButton.winctl` 去掉固定 `background`/`border`/`hover`/`pressed`，只保留 `foreground`（随明暗主题）+ `corner: 17`，改用 Bern plain/subtle 按钮渲染：静止透明、悬停显示半透明圆形高亮、图标跟随主题颜色（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实拍播放页与外观页确认按钮无底色、悬停出现圆形浅色高亮；**未用真实带封面曲目复核彩色背景上的对比度**）。
- [FIX-024] 播放页返回按钮仍是深色实心圆底 → `IconButton.now_back` 同样去掉 `background`/`border`/`hover`/`pressed`，只保留主题前景色与 `corner: 22`，使用 plain/subtle 透明样式（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例与播放页同轮实拍确认返回按钮透明、仅悬停出现高亮）。
- [FIX-025] 播放页“音质”下拉框为带矩形边框的默认 DropDownButton，与“下载”胶囊风格不一致 → `now_actions`/`now_actions_stacked` 将 `Picker` 换为 `Menu(id: now_quality_picker, label: tr!(\"{quality} ▾\"), style: icon, shape: capsule, height: 34/32, placement: above)`，保留五个音质 `MenuItem`（`now_quality_standard/higher/exhigh/lossless/hires`）及选中 `checked` 标记；触发按钮使用 Bern subtle 透明胶囊样式：静止透明、悬停淡色高亮、文字与箭头跟随主题（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实拍 `vibe_images/sulafat-now-playing-immersive-preview.png` 确认音质显示为“极高 ▾”透明胶囊、无矩形边框；**未打开菜单逐项点击复核、未用真实在线曲目验证下载按钮启用态**）。

## 2026-12-27 放大侧栏品牌，并将“我喜欢 / 专辑 / 艺术家”移到左侧主菜单

**新增功能**
- [FEAT-021] 侧栏主导航补充音乐库分类入口 → `lilt/lilt-ui/src/lib.rs` 将侧栏品牌 “Sulafat” 字号放大到 `30`；expanded `sidebar` 与 medium `nav_rail` 新增一级入口“我喜欢”（`heart`）、“专辑”（`square.grid.2x2`）、“艺术家”（`person.crop.circle`），均通过 `set_library_tab(LibraryTab::…)` 直达；“音乐库”改为固定进入 `LibraryTab::Tracks`，各入口按当前 `page`/`library_tab` 独立高亮（专辑/艺术家详情页分别保持对应入口选中）；桌面 expanded/medium 音乐库页移除二级分类 `Picker`（`library_controls_row`），音乐库页标题跟随 `app.library_tab` 显示“本地音乐 / 我喜欢 / 专辑 / 艺术家”；移动端 compact 音乐库页保留顶部分类 `Picker`（仅 `window.compact` 显示），避免移动端无法访问这三类；原生预览图 `vibe_images/sulafat-sidebar-library-nav-preview.png`（**界面改动待用户确认**，未提交/合并）（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **107 passed / 2 ignored**、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **48 components / 3 windows**、`bern build --target windows --release` 通过；隔离实例原生实测点击 `sidebar.nav_favorites` 后 `page=Library`、`library_tab=Favorites`，高亮“我喜欢”、页面标题显示“我喜欢”、桌面的二级分类 Picker 已消失；**未在 Android 真机/模拟器复核 compact 保留的 Picker**）。

**修复**
- 无（本轮为侧栏与音乐库导航布局调整）。

## 2026-12-27 无边框窗口改为自绘集成顶栏（保留原侧栏）

**新增功能**
- [FEAT-020] 无边框窗口自绘集成顶栏与窗口控制 → `lilt/lilt-ui/src/lib.rs` 的 `main_borderless` 由 `chrome: unified` 改为 `chrome: borderless`，新增 `borderless_shell`/`shell_frame`/`shell_adaptive`/`window_titlebar`：在 expanded/medium 主内容列顶部插入 `WindowDragArea` 包裹的 56px 集成条，仅右侧放简洁线框窗口控制（`borderless_minimize`、`borderless_maximize`/`borderless_restore`、`borderless_close`，`IconButton.winctl` 扁平样式、无圆形按钮背景），`sidebar`/`nav_rail` 及侧栏品牌保持原样不变（按用户反馈不改侧栏）；`lilt/lilt-protocol/src/lib.rs` 新增 `Snapshot.window_maximized` 与命令 `window_minimize()`/`window_toggle_maximize()`/`window_close_main()`；`lilt/lilt-backend/src/lib.rs` 新增 Windows 原生窗口控制 `native_window`（`FindWindowW("BernWindow")` + `ShowWindow`/`IsZoomed`，非 Windows 为 no-op），窗口监视器签名加入最大化状态以同步图标；`borderless_window_supported` 改为仅 Windows；`lilt-core` 转发新命令；原生预览图 `vibe_images/sulafat-borderless-integrated-preview.png`（**界面改动待用户确认**，未提交/合并）（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **107 passed / 2 ignored**（backend 45）、`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、`bern build --target windows --release` 通过；短路径隔离实例原生实测：无边框模式显示自绘集成顶栏且侧栏品牌/导航与标准模式一致；`window_toggle_maximize` → `size=Maximized`、`window_maximized=true`、按钮变为 `borderless_restore`，再次调用 → `Normal/false`；`window_minimize` → `visibility=Minimized`，`window activate` 恢复 `Visible`；自定义关闭 `window_close_main` → 首次待选择时打开 `exit_prompt`；**未用真实鼠标拖动 `WindowDragArea` 或边缘缩放（CLI 命令验证）**）。

**修复**
- 无（本轮为无边框窗口视觉与窗口控制改版）。

## 2026-12-27 新增“退出时最小化”（首次退出询问、设置可改、系统托盘）

**新增功能**
- [FEAT-019] 退出时最小化到系统托盘 → `lilt/lilt-protocol/src/lib.rs` 新增 `Snapshot.exit_minimize`/`exit_choice_pending`/`tray_supported` 与命令 `set_exit_minimize(enabled)`、`cancel_exit_prompt()`；`lilt/lilt-backend/src/lib.rs` 的 `Persist` 新增 `exit_minimize: Option<bool>`（`None`=首次退出待询问、`Some(true)`=最小化到托盘、`Some(false)`=直接退出，重启保留），新增 `start_window_watcher`（120ms 轮询 `bern::window::is_open` 检测 `main`/`main_borderless`/`exit_prompt` 状态变化并唤醒引擎，因为 Bern 0.7.1 没有窗口关闭回调）、`sync_exit_prompt` 与 260ms 延迟退出逻辑：首次待选择时主窗口被关闭后打开 `exit_prompt` 询问窗口；选“最小化到系统托盘”关闭询问窗口、保持进程驻留托盘，选“直接退出”先让快照隐藏托盘图标再关闭询问窗口触发退出，取消/关闭询问回到主窗口并保留待询问状态；`lilt/lilt-core/src/lib.rs` 转发新命令；`lilt/lilt-ui/src/lib.rs` `WindowSet` 新增 `StatusItem(shown: exit_choice_pending || exit_minimize)`（应用图标托盘项）、第三个窗口 `exit_prompt`（`role: utility, resizable: none, 480×340`）与 `exit_prompt_page`（最小化到系统托盘 / 直接退出 / 取消），设置→外观新增“退出时最小化”开关行 `minimize_on_exit_toggle`（Android 通过 `tray_supported=false` 隐藏）；原生预览图 `vibe_images/sulafat-exit-minimize-preview.png`（首次退出询问窗）与 `vibe_images/sulafat-window-options-preview.png`（外观设置两项开关 + 统一标题栏实拍）（**界面改动待用户确认**，未提交/合并）（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **107 passed / 2 ignored**（backend 45，新增 `exit_minimize_choice_defaults_pending_and_round_trips_persist`）、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **44 components / 3 windows**、`bern build --target windows --release` 通过；短路径隔离实例原生实测：首次启动 `exit_choice_pending=true`，关闭主窗口后仅出现 `exit_prompt` 且进程存活；“取消”后主窗口 `main#2` 恢复；“最小化到系统托盘”后 `exit_minimize=true`、窗口列表为空、进程存活且 `state.json` 写入 `exit_minimize: true`；“直接退出”后进程退出并持久化 `false`；重启后已保存的“最小化”直接生效且关闭窗口保持托盘驻留；同时原生复核 FEAT-018：`set-borderless-window --enabled true` 切到 `main_borderless` 并实拍统一标题栏，托盘恢复误开 `main` 时被窗口监视器自动换回 `main_borderless`，`--enabled false` 后关闭窗口直接退出；**未验证真实鼠标点击系统托盘图标/右键菜单（用 CLI `window open/close` 模拟）与提示窗右上角关闭按钮路径**）。

**修复**
- 无（本轮为退出时最小化功能）。

## 2026-12-27 新增无边框窗口开关（应用内统一标题栏 / 系统原生边框切换）

**新增功能**
- [FEAT-018] 设置 → 外观新增“开启无边框窗口 / 关闭后使用系统原生窗口边框和标题栏”开关 → `lilt/lilt-protocol/src/lib.rs` 新增 `Snapshot.borderless_window`/`borderless_window_supported` 与命令 `set_borderless_window(enabled)`；`lilt/lilt-backend/src/lib.rs` 的 `Persist` 新增 `borderless_window`（默认 `false`，重启保留），`set_borderless_window` 更新状态/持久化并调用 `sync_window_mode`：在 Bern 声明的一对窗口 `main`（标准 `chrome`）与 `main_borderless`（`chrome: unified`，XAML Islands 上自动移除系统标题栏/边框，提供应用内统一标题栏、拖拽区与原生样式的最小化/最大化/关闭按钮）之间按 `bern::window::{open,close,is_open}` 开/关窗口，带 120ms 后台补唤醒重试与错误窗口收尾；`lilt/lilt-core/src/lib.rs` 转发新命令；`lilt/lilt-ui/src/lib.rs` 把原窗口内容抽为 `app_shell` 供两个 `Window` 共用，并在设置→外观“显示”卡片显示新开关行（`borderless_window_toggle`，Android 通过 `borderless_window_supported=false` 隐藏）；UI 预览图 `vibe_images/sulafat-borderless-window-preview.png`（**界面改动待用户确认**，未提交/合并）（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **106 passed / 2 ignored**（backend 44，新增 `borderless_window_defaults_off_and_round_trips_persist`）、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **43 components / 2 windows**、`bern build --target windows --release` 通过；**未做原生运行验证**——本机已有运行中的 `lilt.exe` 占用单实例互斥锁，未终止该进程，窗口切换、标题栏实际外观、窗口位置/焦点与设置重启持久化需关闭现有实例后实测；切换窗口会重建窗口，重置未提交的会话草稿（如搜索框/队列抽屉开关））。

**修复**
- 无（本轮为无边框窗口功能）。

## 2026-12-27 修复二维码登录 Reed-Solomon 纠错码计算错误

**新增功能**
- 无（本轮为二维码编码修复）。

**修复**
- [FIX-020] 登录二维码无法被扫码器识别 → `lilt/lilt-backend/src/lib.rs` 的 `qr_generate_matrix` 在计算 Version 5-L 的 Reed-Solomon 纠错码时，生成多项式系数索引方向写反（用 `generator[i+1]` 与 `generator[ECC_CODEWORDS]`，应为 `generator[ecc_len-1-i]` 与 `generator[0]`），导致数据码字正确但 26 字节纠错码全错、二维码 RS 校验子非零被标准扫码器直接拒识（截图 URL 数据区可正常解出 `https://music.163.com/login?codekey=...`，但 26 个校验子 25 个非零）；抽出 `qr_reed_solomon(data, ecc_len)` 并按标准 LFSR 修复（`factor = byte ^ ecc[0]`，`ecc[i] = ecc[i+1] ^ generator[ecc_len-1-i] * factor`，末位 `generator[0] * factor`），新增标准向量回归断言（`[0x10,0x20,0x30,0x44,0x55]` → `193565508542eacc07b780b0432caaadaef848f5548fb1ceb6f8`）（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **105 passed / 2 ignored**、`cargo fmt --all --check` 通过，独立 Python 校验修复后码字 26 个 RS 校验子全零；**未在原生应用内重新生成二维码并用手机扫码实测**）。

## 2026-12-27 Android SAF 媒体库选择（移除所有文件访问权限）

**新增功能**
- [FEAT-017] Android 通过系统文件夹选择器（SAF）选择媒体库、无需 `MANAGE_EXTERNAL_STORAGE` → `lilt/Bern.toml` 移除 `android.all_files_access = true`（清单不再声明所有文件访问）；协议移除 `grant_storage` 命令与 `Snapshot.storage_allowed`，新增 `scan_document(folder: MediaSource)` 与 `Snapshot.folder_label`（SAF tree/document URI 解码后的短标签）；`lilt-ui` 的 `LiltDraft` 增加 `picked_folder: MediaSource`，Android 设置→存储改为“当前文件夹（SAF 已授权）+ 选择媒体库文件夹（`pick_folder`，`pick: draft.picked_folder, files: "folder"`，系统 `OpenDocumentTree` 回调自动 `takePersistableUriPermission`）+ 重新扫描当前曲库（`rescan_folder_android`）”，移除“共享存储权限/前往授权”块，桌面端仍保留路径输入；`lilt-backend` 新增 `is_saf_url`/`folder_label`、`scan_saf_folder`（`bern::files::walk` 递归 SAF 树、保留隐藏目录过滤与 `.lrc` 同名解析、`bern::files::open` + lofty `Probe::new` 读标签/封面/内嵌歌词）、`materialize_document`（播放 SAF 音频前流式复制到 `<data>/streams/saf/` 缓存，供现有 `AudioHandle::load` 本地路径解码）、`download_current` 对 SAF 媒体库返回 `download_unsupported`、Android 旧版保存的 `/storage/...` `library_folder` 在初始化时清除并提示重新选择、Android `default_music_folder()` 返回空（启动未选文件夹显示提示）；新增 backend 单测 `folder_label_decodes_saf_tree_and_document_uris`/`saf_scan_walks_tree_and_reads_sidecar_lrc`/`saf_document_materializes_once_into_private_cache`；UI 预览图 `vibe_images/sulafat-android-saf-storage-preview.png`（**界面改动待用户确认**，未提交/合并）（影响范围：`lilt/Bern.toml`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：离线 `cargo test --workspace` **105 passed / 2 ignored**（backend 43、core 4、domain 4、lua 51 + 1 ignored、live_netease 1 ignored、audio 3）、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **42 components / 1 window**、`cargo check --locked --offline --target aarch64-linux-android -p lilt-core` 通过、生成的 `target/bern/android/project/app/src/main/AndroidManifest.xml` 无 `MANAGE_EXTERNAL_STORAGE`、`bern build --target windows --release` 通过；**未在 Android 真机/模拟器验证 SAF 选择器、授权持久化、walk 扫描与播放缓存**，Android `[[app.opens]]` 的 `content:` URI 仍未接入，SAF 媒体库内下载目录写入暂不支持）。

**修复**
- 无（本轮为 Android SAF 媒体库功能与权限清理）。

## 2026-12-27 系统“打开方式”文件关联与 Repo Wiki/文档基线更新

**新增功能**
- [FEAT-016] 系统“打开方式”/外部音频文件直接播放 → `lilt/Bern.toml` 新增 `[[app.opens]]`（`.flac`/`.mp3`/`.wav`/`.ogg`/`.oga`/`.m4a`/`.aac`，右键菜单“用 Sulafat 打开”/“Open with Sulafat”）；`lilt-core::LiltEngine::wake` 通过 `bern::files::take_opened()` + `bern::files::file_path()` 取系统传入的本地文件并调用 `lilt-backend::Backend::open_files`；后端扫描标签加入曲库与会话 `opened_tracks`（后台重扫后保留）、替换播放队列、进入正在播放页并播放，非受支持/不存在的文件返回 `unsupported_file` 反馈；新增 `lilt-core` 单测 `opened_file_urls_become_local_paths` 与 backend 单测 `opened_external_file_joins_library_queue_and_survives_rescan`（影响范围：`lilt/Bern.toml`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **102 passed / 2 ignored**（backend 40、core 4、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、audio 3、protocol 0）、`cargo fmt --all --check`、`bern check --target windows` 与 `--target android` 均 **42 components / 1 window**、`bern build --target windows --release` 通过；**未做原生安装/“打开方式”点击实测**——本机已安装的 0.4.1-alpha.2 实例未含该声明且持有单实例互斥锁，需用新版本 `setup.exe` 重装后验证；Android 只处理 `file:` URL，`content:` URI 未接入）。

**修复**
- [FIX-019] Repo Wiki 生成计划与 AGENTS 部分基线滞后/不准确 → 重写 `.qoder/repowiki/wiki_plan.yaml`（移除已删除的 `legacy-desktop/`、`spikes/`、`scripts/package-windows-test.ps1` 引用，更新为当前 42 组件与 102 测试基线，补充 Windows `setup.exe` 安装器 `%LOCALAPPDATA%\Programs\Lilt`/卸载项/`[[app.opens]]` 文件关联、clean-room `sulafat.netease` 外部插件与会员判定基线及知识卡边界），同步修正 `AGENTS.md` §2/§3.1/§3.2/§3.4/§5/§6.3/§7/§9 中组件数、插件网关/登录/会员判定、外部文件关联边界与 Wiki 重新生成提示（影响范围：`.qoder/repowiki/wiki_plan.yaml`、`AGENTS.md`、`TODO.md`；验证口径：与 `lilt/Bern.toml`、源码及测试输出核对；**Repo Wiki 页面本身尚未在 Qoder 知识中心重新生成**，`list_wiki` 当前返回 `wiki_not_generated`）。

## 2026-12-27 发布 v0.4.1-alpha.3（在线歌词富文本解析、黑胶 VIP 会员判定）

**新增功能**
- 无新增（本版为 FIX-017、FIX-018 的发布准备与验证归档）。

**修复**
- 版本与文档基线同步到 `v0.4.1-alpha.3`：`lilt/Bern.toml` 应用版本、`scripts/build-windows-beta.ps1` 默认标签、`.github/workflows/multiplatform-beta.yml` 默认版本与说明；`docs/BETA-RELEASE.md` 更新为 alpha.3 验收记录，上一版归档到 `docs/BETA-RELEASE-0.4.1-alpha.2.md`；AGENTS §2/§5/§6.1/§6.3/§7/§8/§9 与 TODO 状态同步（影响范围：版本、发布脚本、CI 配置与文档；验证口径：`cargo fmt -p lilt-backend --check`、离线 `cargo test --locked --offline --workspace` **100 passed / 2 ignored**、`bern check --target windows` **42 components / 1 window**、`bern build --target windows --release` 通过；在短 Windows `TEMP`（`C:\Users\houmu\s3`，Git Bash 默认 `TEMP=/tmp` 不可用）且本机无运行中 Sulafat 实例时，`pwsh -File scripts/build-windows-beta.ps1 -Version 0.4.1-alpha.3` 本地打包与隔离冒烟通过（`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=115412 bytes`，ZIP 7,058,357 bytes / SHA-256 `49097221058d28e753ef871c0807abcee2acb301046d5fc5491a0886808000e1`）；已推送 tag `v0.4.1-alpha.3`（提交 `faadb69`）触发 CI run **52074509809**，结果待 CI 完成）。

## 2026-12-27 修复黑胶 VIP 账号被误判为免费导致无损下载降为 192 kbps MP3

**新增功能**
- 无（本轮为插件会员判定修复）。

**修复**
- [FIX-018] `sulafat.netease` 会员判定未识别 `profile.vipType = 110`（黑胶 VIP），把已开通会员的账号误判为 `free`，`stream()` 将「无损」封顶为 `higher` 并返回 192 kbps MP3 → 插件 `sulafat-plugins/plugins/sulafat.netease/ncm/model.lua` 的 `M.membership` 增加 `vipType == 110 → vip`（保留 `11 → vip`），并按参考仓库 `SPlayer-Dev/ncm-api-rs` 的 `vip_info_v2` 在 `account.fetch_user` 中请求 `/api/music-vip-membership/client/vip/info`，新增 `M.membership_info` 依据 `expireTime/now` 精确判定有效 `redplus(vipCode=300)` → SVIP、`associator/musicPackage` → VIP，失败回退 `vipType`；同步到本机已安装插件 `<data>/plugins/sulafat.netease/ncm/{model,account}.lua`，插件 `manifest.json` 版本升至 `0.2.1`；插件仓库 `AGENTS.md`、`docs/PLUGINS-NETEASE.md` 会员规则同步（影响范围：外部插件仓库 `sulafat-plugins`、本机已安装插件与文档；验证口径：本机真实黑胶 VIP 账号联网探针 `session.membership=vip`、`stream("3396321010","lossless")` 返回 `quality=lossless / suffix=flac / bitRate=1774392`，`vip_info_v2` 返回有效 `associator`（未来到期）与已过期 `redplus`；**未在应用内点击下载并复查文件属性，需重新加载插件或重启应用后才生效**）。

## 2026-12-27 在线歌词富文本 JSON 行解析修复

**新增功能**
- 无（本轮为在线歌词解析修复）。

**修复**
- [FIX-017] 网易云新版 `/api/song/lyric/v1` 返回的富文本 JSON 歌词行（`{"c":[{"tx":"作词: "},{"tx":"ariiol","li":"...","or":"..."}]}`）被当作普通歌词原样显示 → `lilt-backend/src/lib.rs` 的 `parse_online_lyrics` 新增 `parse_rich_lyric_line` 预处理：识别 `{"c":[{"tx":...}]}` 行并拼接全部 `tx` 文本（丢弃 `li`/`or`），无时间戳时进入纯文本回退并与其他普通歌词行按顺序保留；行内带 `t` 毫秒时间戳时通过 `format_lrc_timestamp` 还原为 `[mm:ss.mmm]` 时间轴行。修复位于后端解析层，覆盖 `sulafat.netease`、`lazer.netease` 等所有经 `parse_online_lyrics_value` 读取 `lrc`/`wordByWord` 的插件，无需改插件（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`cargo fmt -p lilt-backend --check`（工作区另有一个未跟踪的 `lua` 探针文件，已排除在检查外）、离线 `cargo test --workspace` **100 passed / 2 ignored**（backend 39 passed，新增富文本行+普通歌词与 `t` 时间戳单测）；**未联网重拉该曲目做原生界面复核**）。

## 2026-12-27 发布 v0.4.1-alpha.2（正在播放页、Android 紧凑布局、系统媒体控件）

**新增功能**
- 无新增（本版为 FEAT-014、FEAT-015 与 FIX-014、FIX-015 的发布准备与验证归档）。

**修复**
- [FIX-016] 打包脚本隔离冒烟在本机 PowerShell 下失败 → `scripts/build-windows-beta.ps1` 把冒烟夹具 `data`/`library` 从工作区长路径移到短临时目录（避免 117–155 字节路径触发 100 字节限制）；用 `Remove-Item Env:BERN_IPC_DIR` 真正删除变量（避免 PowerShell 7 的 `SetEnvironmentVariable(..., $null)` 留下空字符串导致控制 socket 建到工作目录）；将 `[Console]::OutputEncoding`/`$OutputEncoding` 设为 UTF-8 以正确解析 CLI 的 UTF-8 JSON（影响范围：打包脚本；验证口径：`pwsh -File scripts/build-windows-beta.ps1 -Version 0.4.1-alpha.2` 全流程通过，隔离冒烟 `scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:02; paused=True; resumed=True; lua=已加载 · API v1; screenshot=115404 bytes`，生成 ZIP 7,056,647 bytes / SHA-256 `ad2ca664bb092b7426778a79d21937a4bf1cc28e31eac4f0d1d149821093caaf`）。
- 版本与文档基线同步到 `v0.4.1-alpha.2`：`lilt/Bern.toml` 应用版本、`scripts/build-windows-beta.ps1` 默认标签、`.github/workflows/multiplatform-beta.yml` 默认版本与说明；`docs/BETA-RELEASE.md` 更新为 alpha.2 验收记录，上一版归档到 `docs/BETA-RELEASE-0.4.1-alpha.md`；AGENTS §2/§5/§6.1/§6.3/§7/§8 与 TODO 状态同步（影响范围：版本、发布脚本、CI 配置与文档；验证口径：`cargo fmt --all --check`、离线 `cargo test --workspace` **100 passed / 2 ignored**、`cargo check -p lilt-ui`、`cargo check --target aarch64-linux-android -p lilt-core`、双端 `bern check` **42 components / 1 window**、`bern build --target windows --release` 通过；本地打包与隔离冒烟通过（ZIP 7,056,647 bytes，SHA-256 `ad2ca664bb092b7426778a79d21937a4bf1cc28e31eac4f0d1d149821093caaf`）；已推送 tag `v0.4.1-alpha.2`（提交 `a106785`）触发 CI run **52069478075**，结果待 CI 完成）。

## 2026-12-27 接入 Lyricify Fusion（SMTC）与 Android 系统媒体控件

**新增功能**
- [FEAT-015] 系统媒体控件 / SMTC / Android MediaSession → `lilt-core::LiltEngine` 接入 Bern 0.7.1 内置 `bern::now_playing`：每次快照刷新同步标题、歌手、专辑、封面字节（`MediaSource::open` + 按 URL 缓存）、时长、进度、播放状态与喜欢到系统 Now Playing（Windows SMTC、Linux MPRIS、Android MediaSession + MediaStyle 通知 + 媒体前台服务 + 音频焦点）；Windows 播放中每秒刷新 SMTC 时间轴，供 Lyricify Fusion 等 SMTC 歌词客户端同步；`wake()` 消费 `bern::now_playing::take_commands()` 并把 Play/Pause/Toggle/Next/Previous/Seek（秒→‰）/Like 映射到后端命令；新增 `parse_duration_seconds`/`seek_permille` 单测（影响范围：`lilt-core/src/lib.rs`；验证口径：Windows 原生隔离实例实测 SMTC 会话出现 `lilt.exe | title=A Like Supreme | artist=SAMURAI | status=Playing | thumb=True`，时间轴从 2.3s 推进到 5.5s；系统侧 pause/play/seek 60s/next 回控后 Sulafat CLI 状态一致；Lyricify Fusion 读取同一 SMTC 通道（本机已安装，未驱动其 UI 截图）；Android `cargo check --target aarch64-linux-android -p lilt-core` 通过，清单仍含 `FOREGROUND_SERVICE_MEDIA_PLAYBACK` 与 `BernPlaybackService`；**未在 Android 真机/模拟器实测通知、锁屏与耳机键**；`cargo fmt --all --check`、离线 `cargo test --workspace` **100 passed / 2 ignored**、双端 `bern check` **42 components / 1 window**、`bern build --target windows --release` 通过；已确认，纳入 v0.4.1-alpha.2）。

**修复**
- 无（本轮为系统媒体控件接入）。

## 2026-12-27 正在播放页对齐预览与 Android 紧凑布局修复（已确认，纳入 v0.4.1-alpha.2）

**新增功能**
- [FEAT-014] 宽屏正在播放页 `large` 档位 → `lilt/Bern.toml` 新增 `[layouts] expanded_below = 1800`，`now_layout` 新增 `Layout(size: large)`，按预览图比例约 1.4× 放大（540 封面、50/60 标题、46/64 歌词、27/40 译文、38 行距）；所有既有 `window.expanded` 判断改为 `(window.expanded || window.large)`，避免 large 档位误入紧凑分支（影响范围：`lilt/Bern.toml`、`lilt-ui/src/lib.rs`；验证口径：Windows 原生隔离实例 2582×1437 实拍 `artifacts/native-now-playing-20261227/now-playing-large-dark.png`，`bern check` 双端 **42 components / 1 window**，离线测试 **99 passed / 2 ignored**；**未做 Android 真机复测；已确认，纳入 v0.4.1-alpha.2**）。

**修复**
- [FIX-014] 桌面正在播放页与 `vibe_images/sulafat-now-playing-lyrics-wordfill-preview*.png` 明显不一致（保留侧栏、封面 300、歌词栏拉满全宽、字号/行距偏小、底栏/歌词来源被截断、底幕遮罩偏亮） → `Page::NowPlaying` 在 expanded/medium 全幅渲染（隐藏侧栏/nav rail，保留队列面板与圆角返回按钮 `now_collapse_*`）；`now_page` 按预览构图重排（封面 400、标题 36/44、单行动作、歌词栏 640、歌词统一 34/48、译文 20/30、行距 28、来源随歌词滚动、隐藏滚动条、遮罩 0.82）；medium/compact 同步比例，compact 使用 260 封面、28/36 标题、26/36 歌词、16/24 译文；`now_actions` 改为按 `window.compact || window.medium` 选择堆叠/单行（避免 400 宽容器被 Adaptive 误判为 compact）（影响范围：`lilt-ui/src/lib.rs`；验证口径：Windows 原生隔离实例深色 1850×1150 实拍 `artifacts/native-now-playing-20261227/now-playing-expanded-dark.png`（封面/标题/歌词起点 48.6% 与预览一致、逐词高亮正常），`cargo fmt --all --check`、离线 `cargo test --workspace` **99 passed / 2 ignored**、`cargo check -p lilt-ui`、双端 `bern check` **42 components / 1 window**、`bern build --target windows --release` 通过；**Android 仅 `bern check --target android` 编译校验，未真机截图；已确认，纳入 v0.4.1-alpha.2**）。
- [FIX-015] Android 0.4.1 紧凑布局：搜索页“在线搜索结果”标题/“在线来源”/状态挤在同一行导致红字竖排重叠与顶部状态挤压；播放页窄屏返回按钮为普通文字、封面偏小且歌词字号偏大 → 搜索页顶部与在线结果标题在 `window.compact` 下改为纵向堆叠（标题+来源徽标一行、状态另起一行）；播放页 compact 改圆形返回按钮、260 封面与紧凑字号（影响范围：`lilt-ui/src/lib.rs`；验证口径：`bern check --target android` 通过（compose-android **42 components / 1 window**）、`cargo check -p lilt-ui` 通过；**未在 Android 真机/模拟器复测截图**；已确认，纳入 v0.4.1-alpha.2）。
- 规则补充：`AGENTS.md` §1 新增“路径长度硬约束（约 100 字节）”，记录本轮隔离实例因 `.tools/tmp/...` 过长导致启动即退出的问题（已改在短路径 `%LOCALAPPDATA%\Temp\sv` 验证）。

## 2026-12-27 清理 CI 编译警告

**新增功能**
- 无（本轮为编译警告清理）。

**修复**
- [FIX-013] CI（Linux/Android 非 Windows、非测试构建）报 5 个编译警告 → 清理死代码与冗余：`lilt-lua/src/host.rs` 的 `features()` 在非 Windows 目标上 `mut` 无效，加 `#[cfg_attr(not(windows), allow(unused_mut))]`；`lilt-audio/src/lib.rs` 删除从未构造的 `AudioCommand::SetVolume` 变体及两处 match 分支（`set_volume()` 直接写 `Shared::volume_bits`），删除从未读取的 `Playback.input_rate` 字段，将仅单测使用的 `ring_rate` 字段与 `rate()` 标为 `#[cfg(test)]`；`lilt-backend/src/lib.rs` 去掉多余的 `mut matches`（影响范围：`lilt-lua`/`lilt-audio`/`lilt-backend`；验证口径：核对 CI run `52058161515` 的 linux-arm64/linux-x86_64/android 日志确认仅有这 5 个警告，本地 `cargo fmt --all --check` 通过，离线 `cargo test --workspace` **99 passed / 2 ignored**，`cargo check --target aarch64-linux-android -p lilt-audio -p lilt-lua -p lilt-backend` 无警告通过；**未推送触发新 CI 复验**）。

## 2026-12-27 Lua 插件二维码登录与登录方式声明化

**新增功能**
- [FEAT-013] Lua 插件二维码登录 → 协议新增 `Snapshot.qr_state/qr_status/qr_has_image/qr_image/online_qr_supported/online_cookie_supported` 与 `start_qr_login()`/`cancel_qr_login()`；后端通过通用插件契约 `qrKey`/`qrUrl`/`qrCheck` 生成二维码（内置 Version 5-L QR 编码器 + 现有 `png` 写出到 `data_dir/qr/login_qr_<gen>.png`，快照只暴露 `MediaSource`），后台约 2 秒轮询并把 `801/802/803/800/8821` 映射为等待扫码/已扫码待确认/登录成功/过期状态；登录成功自动刷新会话并同步在线喜欢，刷新/退出/关闭 Lua 时递增代际取消旧轮询；进入“设置 → 账户”且未登录时自动生成。界面新增“二维码登录”主卡片（预览图 `vibe_images/sulafat-qr-login-preview.png`），Cookie 登录保留为下方备用卡片，且两者按插件 `describe.providers[].auth` 声明显示（`qr`/`cookie`）。**平台侧登录选择改为按插件能力声明，不再硬编码 NetEase 网关优先**：移除 `netease_runtime_index()`，改用 `gateway_supports_auth(method)`/`account_gateway_index()`（影响范围：`lilt-protocol`/`lilt-backend`/`lilt-core`/`lilt-ui`；验证口径：离线测试 **99 passed / 2 ignored**、`cargo fmt --all --check`、`cargo check -p lilt-ui`、双端 `bern check` 均 **35 components / 1 window**、`bern build --target windows --release` 通过；**未做真实插件扫码联网登录、二维码扫码识别与原生截图验证**；已随 `v0.4.1-alpha` 提交 `1b2763e` 打 tag 并触发 CI run `52058161515`，结果待 CI 完成）。

**修复**
- 无（本轮为二维码登录功能与登录方式接口化）。

## 2026-12-27 我喜欢合并页、红心同步、逐词歌词与列表/底栏交互

**新增功能**
- [FEAT-009] 本地与在线“我喜欢”同步 → 协议/后端新增 `Persist.online_favorites` 与 `local_online_links`、后台任务 `FavoriteSet`/`FavoritesSync`；在线曲目红心通过插件 `setFavorite` 写入账号喜欢并维护本地镜像，本地曲目红心保留本地收藏并在 Lua 启用时按下载链接或“歌名+歌手+时长”匹配同步在线喜欢；启用 Lua/登录后后台拉取插件 `favorites` 合并回本地（下载产生的本地↔在线映射一并记录）。离线单测覆盖 YRC/翻译解析、合并去重与来源详情（影响范围：`lilt-protocol`/`lilt-backend`/`lilt-core`；验证口径：离线测试 **97 passed / 2 ignored**、双端 `bern check` 与 Windows release 构建通过；**未做真实账号联网收藏/拉取与原生点击验证**）。
- [FEAT-010] “我喜欢”页合并本地与在线歌曲 → `TrackRow` 新增 `source`/`source_label`/`source_detail`；后端按显式链接与匹配规则去重合并（本地优先、在线用镜像元数据），状态栏显示 `共 N 首 · 本地 x · 在线 y · 已合并 z 首`；来源列只显示单个汇总标签（`本地`/`在线`/`双源`），点击或右键“来源详情”打开 `favorite_source_modal` 查看具体本地/在线来源。UI 预渲染确认后实现（影响范围：`lilt-backend`/`lilt-ui`/`lilt-protocol`；验证口径：同 FEAT-009，**未做原生截图验证**）。
- [FEAT-011] 歌词逐词高亮与双语翻译 → 解析器支持在线 `wordByWord`（YRC）与 `translation`、本地增强 LRC `<mm:ss.xx>` 词级时间及同时间戳双语行；`LyricLine` 新增 `translation`/`lit`/`lit_path`/`lit_clock`/`lit_since`，由 Bern `Text(lit:, lit_path:, lit_clock:, lit_since:)` 在 Windows 合成器逐字推进，暂停/seek/切行由后端重设时钟锚点；UI 当前行 34px 粗体、其余 28px、译文 17px（影响范围：`lilt-backend`/`lilt-protocol`/`lilt-ui`；验证口径：单测覆盖 YRC 与标量字符路径，`cargo check -p lilt-ui`、双端 `bern check` 与 release 构建通过；**未真实联网验证插件返回与原生逐帧效果**）。

**修复**
- [FIX-012] 音乐库顶部拥挤、表格换行/来源标签占用与底栏职责过多 → 顶部改为三行（标题+播放当前列表+重新扫描 / 内容分类 Tabs / 状态统计 + 排序方式下拉框）；媒体表格式单行省略、列宽与间距统一（专辑 150px、来源 62px）；列表行支持单击/双击播放（Bern `DoubleTap` 互斥）、右键 `ContextMenu`、当前行强调色竖线与低透明度底色、收藏按钮 hover 反馈；底部播放器左侧封面+歌曲信息整块可点击进入正在播放页，悬停仅显示低透明度底色（无提示文字），中栏只保留上一首/播放/下一首/进度，右侧保留音量与播放队列入口（影响范围：`lilt-ui`；验证口径：`cargo fmt --all --check`、离线测试 **97 passed / 2 ignored**、`bern check` Windows/Android 均 **35 components / 1 window**、`bern build --target windows --release` 通过；**未做原生交互/截图验证**）。

## 2026-12-27 正在播放页改版、在线下载与播放页音质切换

**新增功能**
- [FEAT-006] 正在播放页歌曲信息弹层 → 新增 `Snapshot.current_source`/`current_quality`/`current_online`，`now_actions` 增加 `info.circle` 按钮（session `now_info_open`）打开 `now_song_info_modal`，展示歌曲/艺术家/专辑/时长/来源/音质/格式；默认关闭并保留大封面。仅 `cargo check -p lilt-ui`、`bern check --target windows/--target android` 与 `bern build --target windows --release` 通过，**未做原生截图/点击验证**。
- [FEAT-007] 播放页下载当前在线歌曲 → 协议新增 `download_current()` 与 `Snapshot.download_note`/`download_busy`；后端 `download_current` 仅允许启用 Lua 且当前为在线曲目时执行，后台按所选音质解析并写入「当前曲库文件夹/Sulafat Downloads/<歌手> - <歌名>.<后缀>」（重名追加序号），完成后更新提示并后台重扫曲库；UI `now_download` 按钮在 `lua_enabled && current_online && !download_busy` 时启用。离线单测覆盖启用条件与文件名清理/去重；**未做真实联网下载验证**。
- [FEAT-008] 播放页在线音质切换 → 播放页 `now_quality_picker`（菜单胶囊 Picker）绑定 `online_quality`；后端 `set_online_quality` 在偏好变化且当前为在线曲目时后台按新音质重载当前曲并恢复原播放进度/暂停状态（`OnlinePlayAudio.playing`/`resume_ms`）。离线测试与双端 `bern check` 通过；**真实 VIP/SVIP 音质与切换未联网实测**。

**修复**
- [FIX-011] 正在播放页底部重复控制栏、歌词落在下半部分 → `Page::NowPlaying` 时不渲染 `player_bar`；compact 正在播放且有当前曲时隐藏底部 `tab_bar` 并增加返回按钮；expanded/medium 改为左右双栏（左 300px 封面、操作/控制，右歌词上移对齐顶部），compact 缩小封面为 200px；`now_controls` 增加 `now_volume` 音量 Popover 保留原底栏音量入口（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`cargo fmt --all --check`、`cargo test` **94 passed / 2 ignored**、`cargo check -p lilt-ui`、`bern check --target windows` 与 `--target android` 均 **34 components / 1 window**、`bern build --target windows --release` 通过；**未做原生截图复核**，本机已有安装版实例占用单实例互斥锁）。
- 构建环境备注：本轮 `bern build --target windows --release` 曾因进程 `PATH` 中存在带引号的 `C:\Program Files\dotnet"` 条目导致 `vcvarsall.bat` 报“此时不应有 \Windows。”；清理 `PATH` 中的引号后构建通过（无需改代码）。

## 2026-12-27 工作区整理、同步远程与过时状态清理

**新增功能**
- 无（本轮为工作区清理与文档状态刷新）。

**修复**
- [FIX-009] 工作区遗留探针、旧打包入口与过期构建残留 → 删除 `spikes/`（含约 4.3 GB 未跟踪 `target/`）、`lilt-build/`、`package-test.cmd`、`scripts/package-windows-test.ps1` 与空 `artifacts/release/`；`legacy-desktop/` 已由用户移除出工作区，同步删除其 48 个跟踪文件、`.gitignore` 规则与文档引用（影响范围：仓库文件、脚本入口与文档；验证口径：`git status` 确认 73 个跟踪文件删除，`scripts/`、`.github/`、`lilt/` 无残留引用；仅文件整理，未运行构建/测试）。
- [FIX-010] 文档当前状态滞后（仍写 0.3.1 / 0.3.0-beta.3、“未打新包”、九行歌词窗口与旧演示库路径等） → 将 AGENTS §2/§4.2/§5/§6/§7/§8/§9、TODO 顶部与历史轮次标注、README 刷新到 `v0.3.4-rc1` 时点（发布与测试基线、构建入口、发行产物、文档索引、平台/歌词/队列/许可证文案）；旧轮次记录只补充“已随后续版本发布”的状态说明，不改动历史更改 ID 含义（影响范围：AGENTS.md、TODO.md、README.md、docs/ARCHITECTURE.md；验证口径：文字与 `lilt/Bern.toml`、`docs/BETA-RELEASE.md` 及 git tag 核对，仅文档修改，未运行构建/测试）。
- 远程同步：`git pull --ff-only origin main` 快进 2 个提交（`b54f0f8` README 鸣谢、`115bb1e` UI-UX-PLAN 修订）。

## 2026-12-26 插件卸载、队列分页/内存修复、专辑聚类与分页、缩略图调度、导出错误日志

**新增功能**
- [FEAT-001] Lua 插件卸载 → 设置 → Lua 插件卡片新增 `plugin_uninstall` 按钮与确认 Alert（`plugin_uninstall_cancel/confirm`）；协议命令 `uninstall_plugin(id)`；后端删除插件目录与 `plugin_data/<id>`、清理 `disabled_plugins`/`plugin_network_grants`、重扫插件并刷新商店行，`Snapshot.plugin_note` 显示结果。原生实测：隔离实例经真实控件卸载 `lazer.netease`，目录与 `plugin_data` 均被移除，列表/提示刷新正确。
- [FEAT-002] 导出错误日志 → 设置 → 关于新增 `about_export_log`；协议命令 `export_error_log(current)` 写入 `data_dir/logs/sulafat-diagnostic-<unix>.log`，内容含版本、平台、曲库/队列/插件/播放/存储摘要与插件日志尾部，自动脱敏 Cookie/Token/Authorization/MUSIC_U/CSRF、URL、账号与个人路径。原生实测导出成功，日志检查无用户名/路径/URL/凭据泄漏；离线单测覆盖脱敏器。
- [FEAT-003] 音乐库专辑/艺术家分页 → 每页 30 张卡片，新增 `lib_albums_prev/next`、`lib_artists_prev/next`，`next_page/previous_page` 支持卡片页；状态栏显示“共 N 张 · 第 x / y 页”。原生实测：1060 张专辑 36 页，第二页可翻且内容切换正确。
- [FEAT-004] “此刻的色调”迁入外观偏好 → 从设置总览移除 hero 卡片，放入设置 → 外观子页顶部（封面、当前专辑、随封面换色说明）。原生截图确认：总览不再显示，外观页显示。
- [FEAT-005] 封面两级持久化缩略图与有界调度 → 后台 2 个解码 Worker 生成 `covers/thumbs/384/<hash>.png`（列表 384px，适配 150% DPI 卡片）与 `covers/thumbs/768/<hash>.png`（详情/正在播放 768px）；列表页只调度 384 档，详情/当前曲才调度 768 档；当前页优先级 0、相邻页优先级 1，切页 `retain` 取消非当前/相邻任务，按 `hash@side` 去重，原图不再进入列表 UI。原生实测：1584 首曲库专辑页 30 张封面全部加载、内存约 96–120 MB（修复前 60 张原图解码约 2 GB 卡死）；扫描 2 秒（缩略图按需后台生成）。

**修复**
- [FIX-001] 曲库默认排序不是 A-Z → 默认 `SortKey::Title`；新增 `sort_rank`，字母（含拼音）在前、数字/符号开头次之、未知项置后；歌名/歌手/队列排序、专辑/艺术家卡片排序统一应用。离线单测覆盖。
- [FIX-002] 打开大播放队列导致 528–700 MB 内存/卡死 → 根因为队列抽屉一次性创建 3000+ 原生控件；队列面板与 compact 底部抽屉改为每页 50 首分页（`queue_page_label`/`queue_has_prev/next`、`queue_previous_page`/`queue_next_page`、`reorder_queue_page`），播放切歌自动定位当前页。原生实测：1584 首队列打开内存私有约 108 MB（此前 664 MB），挂载控件 140 个（此前 3206），翻页位置正确。
- [FIX-003] 同一专辑因曲目歌手不同被拆成多张 → 专辑聚类改为按专辑名分组后按 `album_artist` 一致、共享封面 hash、或歌手署名共享有效姓名 token 合并（`AlbumCluster`/`artist_tokens`），同名但无关联的不同艺术家专辑仍分开；`resolve_album` 优先按当前曲目定位所属聚类。原生实测：曲库专辑数 1305 → 1060，“愛 Love U (feat. 雨衣)”合并为 1 张 2 首（显示“群星”）。
- [FIX-004] 专辑页加载卡顿、空白与内存暴涨 → 列表只加载 384px 持久化缩略图、详情/正在播放只用 768px 缩略图，封面解码移出扫描线程并限制为 2 个后台 Worker（内存峰值有界），按当前页/相邻页优先级调度并取消过期任务；`set_palette_for_cover` 也改用 768px 缩略图。原生实测见 FEAT-005。
- [FIX-005] 专辑/艺术家页点击翻页无效 → `current_page_count`/`show_current_page` 按当前页类型计算总页数并重建视图（此前 `next_page/previous_page` 只看 `filtered`）。
- [FIX-006] 专辑卡片图片请求重复与不可见区域预解码 → 同封面 hash 的去重队列、切页保留集合、仅当前+相邻页调度；测试口径：原生隔离实例实测首屏加载 122 个缩略图文件（约两页两级），未见 60 张同时解码。
- [FIX-007] 缩略图过小导致列表封面模糊 → 列表缩略图 160→384px、详情/正在播放 320→768px（匹配 150% DPI 的 190dp 卡片），并按需分档生成（列表页只生成 384，进入详情/播放当前曲才生成 768）；原生实测真实曲库专辑网格封面清晰、页面内存约 96–120 MB。
- [FIX-008] 同一专辑仍被拆成多张 → 专辑聚类改为：专辑标题相同且不是“曲名=专辑名”的单曲（且非“未知专辑”）时按专辑标题归并；单曲/未知专辑按 album_artist、全部封面 hash 集合、歌手 token 与紧凑歌手名相似匹配，并用多命中合并避免桥接失败；原生实测真实曲库专辑数 1060 → 1043，剩余同名分组仅“未知专辑 / Alone / 不负韶光 / 囚笼”（均为曲名=专辑名的独立单曲或未知项）；单元测试更新并新增多曲 OST 合并用例。

**本轮验证基线**：`cargo fmt --all --check` 通过；离线测试 **92 passed / 2 ignored**（backend 32、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`bern build --target windows --release` 通过；隔离实例原生实测（结果见各条）；新构建已复制到本机安装目录 `%LOCALAPPDATA%\\Programs\\Lilt` 并运行，真实曲库 1584 首启动后私有内存约 87 MB、默认排序 `Title`、专辑 1043 张 / 35 页。**Android 端仅编译校验，未真机验证；已随 v0.3.4-rc1 发布（见下）。**

**发布（2026-12-26）**：`v0.3.4-rc1` tag（提交 `720dfa4`）已推送，CI run **51906148680** 全部成功，GitHub Release「Sulafat 0.3.4-rc1 (multi-platform beta)」prerelease 19 资产已发布（Windows x64 setup/zip、Linux x86_64/arm64 deb/flatpak/tar.gz、Android arm64 APK 及 `.sha256`/`SHA256SUMS.txt`）；验收记录见 `docs/BETA-RELEASE.md`，上一份 beta.2 记录归档到 `docs/BETA-RELEASE-0.3.2-beta.2.md`。

**未完成/待用户决定（不在本轮更改计数内）**
- 外观 DPI 缩放：Bern 0.7.1 没有运行时 UI 缩放/字号缩放 API，系统 DPI 已由 Windows PerMonitorV2 与 Android density 自动跟随；需用户决定是否接受仅“跟随系统”或采用分页/重载方案。
- 播放引擎报告已于对话中给出（本机 Symphonia 解码 + rubato 重采样 + cpal 输出；在线插件解析后经同一引擎播放），等待用户决定是否更换。

## 1. 硬约束与文档职责

- **唯一正式主线是 `lilt/`**：Rust 引擎 + Bern 0.7.1 生成的原生界面（WinUI 3 / XAML Islands），交付为不携带 Node.js、Chromium 或 WebView 的原生单二进制应用。
- 禁止用 Electron、Tauri/WebView2、PWA、Node 本地服务或 HTML 前端壳替代原生主线；旧 Node + Edge/Chrome 预览（原 `legacy-desktop/`）已于 2026-12-27 移除，**不要重新接回构建或交付**。
- `.tools/` 是未入库的本工作区工具链（Rust / Cargo registry / Bern CLI / 短临时目录），是本地构建依赖，**不要删除**。
- **路径长度硬约束（约 100 字节）**：启动/调试/打包原生应用时，**不要**把可执行文件、生成的 CLI、`LILT_DATA_DIR`、夹具库或 `TEMP`/`TMP` 放在 `C:\Users\houmu\Documents\deepseek-harness\Player\.tools\tmp\...` 这类长路径下。Bern IPC 套接字位于 `%TEMP%\bern-<16hex>\`，加上 exe/CLI 路径超过约 100 字节会导致实例启动后立即退出（exit 0、无控制通道）、`os error 10013` 或 CLI 报 `no running engine was found`；这不是应用崩溃。运行原生应用时统一把 stage、夹具和 `TEMP`/`TMP` 放到短 ASCII 目录（例如 `%LOCALAPPDATA%\Temp\sv`），启动后用随包 `bin\lilt.exe state` 确认实例存活。
- **提交前质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，其他更改提交前必须通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录使用 `.tools` 工具链），全部通过才能提交；仅上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate`）可作例外并如实记录，本仓库代码自身的 warning/错误不可例外。
- **不要夸大能力**：Lua 支持只是 Lazer Lua API v1 的一个子集；Luau（mlua）不等价于 Lazer 使用的 Lua 5.3，不能称为“完整 Lazer 兼容”。只有经过真实原生构建、控件/UIA 操作或实测指标的项才可标 `[x]`；没做或没验证的写 `[~]`/`[ ]`，假设不得写成事实。
- **平台只保留通用接口，具体平台实现交给 Lua 插件**：登录（含二维码/Cookie）、收藏、歌词、取流、搜索等能力由插件 `describe` 声明与通用 operation 驱动；平台侧不得硬编码某个音乐平台的协议、URL 或网关优先级。新增能力先扩展通用接口与插件声明，再由各平台 Lua 插件实现。
- **闭源插件 `lazer.netease`（License: Private）不得复制进仓库或打进发行 ZIP**；仓库只提供从用户本机 Lazer 副本导入的脚本。
- **文档分工**：
  - `README.md`：人类向，只写**项目级、相对稳定**的定位与特点（可含界面截图）。不写当前测试版的特定环境与前提（例如“从本机 Lazer 已安装副本导入网易云插件”、Cookie 登录/账户页、128 kbps 缓存等）、某个 beta 才有的界面细节、版本验证摘要、工程实现、测试边界、发行产物或构建命令；这些内容写在 `AGENTS.md`、`TODO.md` 或 `docs/BETA-RELEASE.md`。不要把当前测试版的环境与功能范围扩大成整个项目的介绍。
  - `AGENTS.md`（本文件）：AI 向的工程事实、能力/边界、构建测试基线与重启指引。
  - `TODO.md`：AI 向的任务列表（`[x]` 已实测、`[~]` 部分实现或缺验证、`[ ]` 未做）与验证记录。
  - `docs/BETA-RELEASE.md`：当前版本的详细验收记录、截图与限制；历史版本在各归档 `docs/BETA-RELEASE-<version>.md`。
  - 工程细节发生变化时先更新本文件与 `TODO.md`，不要把工程内容写回 `README.md`。

> **2026-12-25 工作树记录（当时未打新包；以下改动已随后续版本发布）**：ADR-001（Backend Daemon）已接受，见 [`docs/ADR-001-DAEMON.md`](docs/ADR-001-DAEMON.md)。**Phase 1 已核对**：唯一可变业务状态、AudioHandle 生命周期与后台音频事件都在 `lilt-backend`；`lilt-ui` 依赖树只有 `bern` 与 `lilt-protocol`，没有 `lilt-audio`；Command/Snapshot 在 `lilt-protocol`，`lilt-core::LiltEngine` 只做适配与事件修订。当前仓库**没有 SQLite**，按用户决定已移除“确认 SQLite 单写者”项，持久化仍是 Backend 独占写入的 `state.json`。Phase 2–5 尚未开始。
>
> 同期完成、当时未打新包的 UI 改动（已随后续版本发布）：浅色/深色外观（默认跟随系统、可在设置手动切换并持久化 `appearance`）、暖白与深墨两套样式、把专辑强调色用于侧栏选中/设置图标块、Lazer 风格两列设置总览与分组外观页、移除主界面侧栏“本地优先”徽标、搜索/音乐库分类与排序 Picker 的胶囊圆角、圆角切换为高对比 capsule chips（避免 Bern 0.7.1 segmented 暗色下选中文字消失）。**搜索框 `TextInput` 仍是 Bern/WinUI 原生默认小圆角**：Bern 0.7.1 没有它的圆角属性，用户明确选择不引入仅 WinUI 的原生视图、保持跨平台回退一致；不要声称搜索框已圆角。新截图证据在 `artifacts/native-ui-theme-20261225/`。
>
> 同期还完成**正在播放页重构与底栏封面入口**（2026-12-25）：舞台以当前封面的模糊色彩铺底，左右双栏为 400 px 大封面/信息/控制与 600 px 无卡片九行歌词；空态与底栏贴底问题已修复，亮/暗与最小窗口已实拍；底栏当前曲目封面 `bar_open_now` 可进入正在播放页。证据在 `artifacts/native-now-playing-20261225/`，设计决定与验收见 [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md) §8。**当时未打新发行包，已随后续版本发布**。
>
> 项目许可证（2026-12-25，同日由 GPL-3.0-only 改为 or-later）：Sulafat / 天琴的原创代码与文档采用 **GPL-3.0-or-later**（SPDX 标识；“either version 3 of the License, or (at your option) any later version”）。根 `LICENSE` 是 GNU GPL v3 官方全文（only/or-later 共用同一文本，未改动）；Cargo workspace 与 7 个自有包、README、发行脚本/包元数据已同步。第三方组件许可保持不变（见 §3.7）。**该许可声明已随 v0.3.2-beta.1 及后续版本发布**；v0.3.1 及更早的发行 ZIP 仍是改动前的产物。
>
> **2026-12-25 Android 启动崩溃修复（已发布 beta.6）**：`0.3.0-beta.5` 的 ARM64 APK 缺少 `libc++_shared.so`，用户启动即 `UnsatisfiedLinkError: dlopen failed: library "libc++_shared.so" not found`（needed by `libbern_app.so`）。`lilt/Bern.toml` 的 `[targets.android]` 已启用 `cxx_runtime = true`（Bern 才会把 NDK STL 复制进 `jniLibs`），Android CI job 增加对 `libbern_app.so` 的 DT_NEEDED 闭包检查。`v0.3.0-beta.6`（run 51743443966，19 资产）已发布，APK 现含 `lib/arm64-v8a/libc++_shared.so`（9,485,032 B）；详见 §6.1a 与 `TODO.md` 顶部。**未在真机重新安装验证。**
>
> **2026-12-25 Android 竖屏 UI 与共享存储去硬编码（已随 v0.3.1 发布）**：`Bern.toml` 新增 `[layouts] compact_below = 900`，`root_shell` 改为 `Adaptive`——compact（手机竖/横屏）走 `mobile_shell`（页面区 + `mini_bar` 迷你播放条 + `tab_bar` 五 tab 底栏 + `queue_sheet` 原生 `BottomSheet` 队列），home/library/album/playlist/now/settings 各页新增 compact 变体（`window.compact` / `Adaptive`），expanded/Windows 路径的控件 id 与动作保持不变（新增 `now_queue`、`tab_*`、`mini_*`）。存储侧：`data_dir()` 支持 Android `external_files_dir()/lilt`（`LILT_DATA_DIR` 仍优先）、Android 默认音乐文件夹 `/storage/emulated/0/Music`、上次扫描文件夹持久化到 `Persist.library_folder`、设置文案改用新快照字段 `data_dir`/`platform_label`/`storage_android`/`storage_allowed`；`[targets.android]` 启用 `all_files_access = true`，新增 `grant_storage` 命令与设置→存储的“前往授权”入口（非 Android 为安全空操作）。当前基线：测试 **64 passed / 2 ignored**（backend 7），`bern check` windows 与 android 均为 **23 components / 1 window**。**compact 布局只通过编译校验，无真机/模拟器实拍**；APK 与 Windows release 本轮未重跑。详见 §3.5/§3.6 与 `TODO.md` 顶部。
>
> **2026-12-25 v0.3.1 发布与关于页检查更新**：`lilt/Bern.toml` 应用版本升为 `0.3.1`；首页底部面板与设置→关于页的描述段（“单二进制 Rust 引擎…”“Rust 引擎负责曲库…”“测试版边界…”）按用户要求移除，只保留平台与版本行。关于页新增**检查更新**：命令 `check_update(current)` 后台线程经 `lilt-lua::app_https_get`（复用 WinHTTP 策略层，白名单 `api.github.com`；非 Windows 报传输不可用）拉 GitHub releases 列表（既有发布均为 prerelease，故不用 `/releases/latest`），跳过 draft 按版本序取最新，结果写快照 `update_note`；无自动下载安装。tag `v0.3.1` 指向 `7c0e037`（含竖屏改动），CI run 51766582416 与重指后 run 51768771281 均 success，release「Sulafat 0.3.1 (multi-platform beta)」19 资产已发布。**检查更新（`678ea61`）按用户决定随 v0.3.2 发布，不在 v0.3.1 包里**；`docs/BETA-RELEASE.md` 已改写为 0.3.1 验收记录，beta.3 归档到 `docs/BETA-RELEASE-0.3.0-beta.3.md`。**检查更新的真实请求未在应用内端到端实测；Android 真机竖屏仍未复验**。当前基线：测试 **66 passed / 2 ignored**，`bern check` 双端 **23 components / 1 window**。详见 §3.5/§3.6、§6.1a 与 `TODO.md` 顶部两节。

>
> **2026-12-25 网易云 Lua 插件迁至独立仓库 + 在线音质选择（已随后续版本发布）**：`sulafat.netease`（v0.2.0）多模块实现（`entry.lua` + `ncm/{config,store,model,wire,account,catalog,discover,social}.lua`）现在位于独立仓库 `sulafat-plugins/plugins/sulafat.netease/`（GitHub `https://github.com/houmu05/sulafat-plugins`，本机工作区同级目录 `../sulafat-plugins`），**不再随 Sulafat 分发**：`lilt/lilt-backend/src/builtin_plugins/`、`BUILTIN_NETEASE_FILES` 与 `install_builtin_plugins()` 已移除，用户需手动复制插件文件夹到插件目录。协议实现为公开 eapi/weapi/web 端点的 clean-room 版本，**不含 `lazer.netease` 闭源代码，也未读取 Lazer 的 `lua_plugin_data`**；后端优先选 `sulafat.netease`（若已安装），本机 `lazer.netease` 导入脚本仍保留作后备。插件侧新增 `qualities`（`standard`/`higher`/`exhigh`/`lossless`/`hires`，默认 `exhigh`）与 `stream(id, quality)`：按账号会员等级封顶（未登录/普通→`higher`，VIP→`lossless`，SVIP→`hires`），高请求自动向下逐级回退，`freeTrialInfo` 试用片段返回错误码 70。应用侧新增 `OnlineQuality` 协议枚举、`Snapshot.online_quality`、`set_online_quality` 命令、`Persist.online_quality` 持久化与设置→音频的 `online_quality_picker` 胶囊 Picker；`play_online_track` 按所选音质请求并按返回的 `quality` 写缓冲/状态文案。**实测**：离线测试 **70 passed / 2 ignored**（backend 12、lua 50 等），`bern check` Windows 与 Android 均 **24 components / 1 window**；针对独立仓库路径的 live smoke（公开搜索/歌词/取流）通过；同一份插件文件移出前还验证过 weapi 无效 Cookie→错误 40、QR web unikey/check、匿名账号音质封顶（low→standard、high/lossless/hires→higher mp3）。**未验证**：真实 VIP/SVIP 账号的音质提升与会员识别（无真实凭据，仅离线单测），除搜索/歌词/取流/会话/Cookie 校验/QR web 以外的目录/歌单/收藏/推荐/评论/一起听/上报等操作未做真实联网联调；新增音质 Picker 只通过 `bern check` 与 `cargo check -p lilt-ui`，未做 Windows 原生实拍/点击验收，也未重建发行包。详见 §3.4、§3.5 与 `TODO.md` 顶部。

> **2026-12-25 Lua 插件设置增强（已随后续版本发布）**：设置总览卡片与分组标题改为“Lua 插件”（保留 `SettingsSection::Plugins` 与 `settings_plugins_btn`）；每个插件行新增 `plugin_toggle` 开关——协议 `PluginRow.enabled` + 命令 `set_plugin_enabled(id, enabled)` + `Persist.disabled_plugins`（禁用后仍列出/校验清单但不创建 VM，保留文件与隔离存储；切换后重扫并清空在线结果）。新增 **Lua 控制台**：`PluginRuntime::eval_console(source)` 在插件自己的 Luau VM 中执行代码（临时安装 `print` 捕获输出、同预算/40s 墙钟、恢复全局、超时丢弃 VM 下次重建），协议 `run_lua_console(code)` + `Snapshot.lua_console_output`；设置→Lua 插件页提供多行 `lua_console_input`、`lua_console_run` 与输出面板（`kind: multiline`）。另新增**首次网络访问授权**：`Persist.plugin_network_grants` 按插件保存 `true`/`false`，扫描加载时若声明了 `permissions.network` 且尚无记录，则给运行时清空网络白名单（`host.http`/`download_media` 全部拒绝）并在快照排队 `plugin_consent_*`；根窗口的 `plugin_consent_modal` 弹出 Lazer 风格权限框（插件名称/meta、域名白名单、允许网络访问开关 `plugin_consent_allow`、本地存储说明、关闭按钮 `plugin_consent_close`），`set_plugin_consent_allow` 暂存开关、`confirm_plugin_consent` 持久化选择并继续下一个待确认插件；允许后重扫恢复 manifest 白名单（仍按精确 host+port 校验），拒绝则持续离线。**重新授权入口（2026-12-25 工作树）**：`PluginRow` 新增 `network` / `network_allowed`，后端缓存原始 manifest 网络信息 `plugin_network_info`；插件卡片在 `network` 时显示 `plugin_network_btn_manage`（已允许→“网络权限”）或 `plugin_network_btn_regrant`（未授权→“重新授权”），命令 `open_plugin_consent(id)` 重新填充弹窗并以已保存选择初始化开关。**实测**：`cargo test` **70 passed / 2 ignored**（backend 12、lua 50），`bern check` Windows/Android 均 24 components / 1 window，`cargo check -p lilt-ui` 通过；**未做 Windows 原生点击/实拍验收，未重建发行包**。

> **2026-12-25 响应式布局、曲目交互、歌词跟随与文案清理（已发布 `v0.3.2-beta.2`）**：`lilt/Bern.toml` 设置 `compact_below = 900`、`medium_below = 1360`，桌面窗口 `min_width: 900`、`min_height: 640`；`root_shell` 新增 `Layout(size: medium)` → `medium_shell`（80 px 图标导航栏 `nav_rail` + 页面 + `player_bar` + 队列仍用 `queue_sheet`），expanded 自 1360 dp 起沿用侧栏布局。布局修复：`library_page`/`album_detail_page` 表头与 `track_row`/`online_track_row`/`playlist_track_row` 按 `window.expanded` 切换固定列/窄屏两行并去掉 300 宽硬编码；`mini_bar` 去掉上一首并改为弹性标题按钮；设置总览 `Grid(min_width: 280)`，账户/共享存储权限/插件目录/插件总开关/授权更新行在 compact 堆叠，`plugin_consent_modal` 收窄到 420 且允许联网行改为纵向；正在播放 expanded 改为左侧 280 可滚动信息列 + 右侧弹性歌词区，新增 medium 单列布局；`player_bar` 左右各 200 宽、中间弹性列（进度条随窗口变长）。交互：曲目行当前曲显示 `speaker.wave.2` + accent 标题，增加收藏按钮和 `ellipsis` 菜单（加入播放队列、加入歌单…，歌单选择用根级 `add_to_playlist_modal` + `Snapshot.playlist_add_tick` 自动关闭）；后端新增 `add_to_queue`、`add_track_to_playlist`、`reorder_queue(from,to)`、`reorder_playlist(id,from,to)`；歌单删除改为 `Alert` 二次确认（`delete_playlist_cancel/confirm`）；搜索框、音乐文件夹输入与 Lua 控制台去掉 `submit: clear`；顺序播放图标改 `line.3.horizontal`，与队列 `list.bullet` 区分；队列/歌单改为 `Reorderable(move_buttons: false)` 拖拽排序并移除行内上移/下移按钮；歌词改为返回全量歌词（`LyricLine.progress` 为千分比位置，`Snapshot.current_lyric_id`/`lyric_scroll_tick` 驱动 `ScrollView(scroll_to:, scroll_key:)` 跟随当前行，点击歌词行调用 `seek(progress)`）。视觉/文案：《歌单》图标块填入 `music.note.list`，移除首页底部空“原生测试版”卡片；中文眉题改为中文（眉题不再混入 SEARCH/LIBRARY/PLAYLISTS/SETTINGS/QUEUE/ALBUM PALETTE），账户/搜索/存储/插件页与后端状态文案移除“Lua 网关”“LILT_DATA_DIR”“128 kbps”等开发者用语。**实测**：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **72 passed / 2 ignored**（backend 13、lua 50、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`bern build --target windows --release` 通过（产物在 `lilt/target/bern/windows/Lilt/lilt.exe`，EXIT=0）。tag `v0.3.2-beta.2`（提交 `6f2cf73`）已推送，CI run **51792379697** 全部成功，GitHub Release「Sulafat 0.3.2-beta.2 (multi-platform beta)」19 资产已发布；`docs/BETA-RELEASE.md` 已改写为 beta.2 验收记录，beta.1 归档到 `docs/BETA-RELEASE-0.3.2-beta.1.md`。**未验证**：未做 Windows/Android 原生点击、实拍或真机竖屏复核；隔离 GUI 冒烟本轮在当前会话未启动成功（无状态输出），因此新队列/歌单/拖拽/歌词跟随与窄屏布局仅通过编译/单测/`bern check` 验证，420 授权弹窗也仍需实机确认。详见 `TODO.md` 顶部。

> **2026-12-25 插件商店、更新检查网络修复、Android 返回与控制台改版（已随后续版本发布）**：
> - **网络/检查更新**：`lilt-lua` 的 `app_https_get`（应用自身固定访问 `api.github.com`/`raw.githubusercontent.com`）跳过 DNS 公网预检，修复 fake-IP 代理（Clash/Mihomo/sing-box 的 198.18.0.0/15）下“target resolves to a non-public address”；插件 `host.http` 预检放行 198.18.0.0/15 fake-IP 段，回环/私网/链路本地等仍拒绝。新增 Android HTTPS 传输：`lilt-lua` 对 `target_os = "android"` 增加 `jni = "0.21"` + `ndk-context = "0.1"`，经 `ndk_context::android_context()` 的 JavaVM 在后台线程调 `java.net.HttpURLConnection`（同一 URL/白名单/禁重定向/头与体限制策略），Windows WinHTTP 不变，Linux 仍返回不可用。`update_note_for` 在“当前版本只有数值核心（0.3.2）而最新 tag 是同核心 beta（v0.3.2-beta.2）”时如实报告“最新发行版为 …”，并把传输错误映射为中文提示。
> - **插件商店**：协议新增 `StorePluginRow`、`Snapshot.plugin_store`/`has_plugin_store`/`plugin_store_status`/`plugin_store_busy`、命令 `refresh_plugin_store()` 与 `install_store_plugin(id)`。后端后台拉 GitHub `git/trees/main?recursive=1` 列表并按目录读 `raw.githubusercontent.com/.../manifest.json` 生成商店行；安装时下载到 `data_dir/store_tmp`，经 `PluginSource::load_dir` 校验（路径/扩展名/2 MiB 单文件/8 MiB 总量/清单 ID 一致）后备份并原子替换到 `plugins/<id>`，随后重扫并复用既有网络授权框。UI 设置→Lua 插件新增“插件商店”区（`plugin_store_header`、`plugin_store_refresh`、`plugin_store_install`、`plugin_store_reinstall`）。本地单测覆盖 tree 解析、危险路径/可执行文件拒绝、更新文案与日志格式化；**未做真实联网下载安装验收**（当前沙箱访问 GitHub 返回 403）。
> - **Android 返回上一页**：后端新增 `page_history: Vec<Page>`（上限 32）与 `Snapshot.can_go_back`；`go`/打开专辑/艺术家/歌单/设置分组/搜索等经 `navigate()` 入栈，`back()` 先退出设置子页到总览，再弹出上一页（无栈时 Album/Artist→Library、PlaylistDetail→Playlists、其余→Home），Home 空栈时 `can_go_back=false`。根 Stack 加入 `Shortcut(key: "escape")`：Android 系统 Back/双侧滑返回按优先级先关网络授权弹窗、加歌单弹窗、队列抽屉，再执行 `app.back()`；首页空栈时不注册快捷键，交给系统退出应用。
> - **窄屏 UI 修复**：行内 `Switch` 全部加 `label_hidden: true`（Bern Android 的 `BernSwitch` 在 `labelHidden=false` 时会渲染全宽“标签+开关”行，导致“插件总开关”被挤成逐字竖排，插件开关与授权弹窗同样受影响）；设置→存储 compact 的“扫描这个文件夹/重新扫描当前曲库”改为纵向 `width: fill` 按钮消除截断；设置→音频的在线音质说明去掉“网易云”，改为“实际音质取决于音源与账号会员等级…”。
> - **在线来源与音质标签去硬编码**：后端扫描插件时从 `describe.providers[]` 缓存显示名称与 `qualities.labels`（`ProviderDescribe`），`Snapshot.online_provider` 暴露当前来源显示名；在线播放/歌词/状态文案与音频缓存目录（`streams/<provider>`）按当前来源生成，账户页平台名与 Cookie 文案改为来源/插件通用表述，设置→音频说明不再列举特定会员档位。（工作树已验证：backend 20 passed，`cargo check -p lilt-ui`、`bern check --target windows`、`cargo fmt --all --check` 通过。）
> - **Lua 开发者控制台改版**（结构参考 Lazer 控制台；颜色复用 `panel`/`note` 主题表面，随软件浅色/深色外观设置切换，**不是固定深色终端**）：标题/说明；`ConsoleTab` 胶囊标签（控制台/插件日志，`set_lua_console_tab`）；工具栏 `lua_console_help`（执行 `/help`）、`lua_console_refresh_logs`（日志页显示）、`lua_console_copy`（`bern::platform::copy_text`）、`lua_console_clear`；200 高可滚动输出区 `Stack(variant: note, height: 200)` + `Text(style: code, selectable: true)`；底部单行 `lua_console_input`（回车提交）+ 圆形 `paperplane` 发送按钮 `lua_console_run`。后端新增 `Snapshot.lua_console_tab`/`lua_console_logs`/`lua_console_note` 与 `/help`、`/clear`、`/logs` 指令，`run_lua_console` 每次执行后顺带收集 `host.log` 到插件日志（保留尾部 12,000 字符）。
> - **本地无歌词歌曲的在线歌词查找**：`load_current` 在本地曲目没有内嵌/同名 `.lrc` 歌词且 Lua 开启时，选择一个同时声明 `search` + `lyrics` 能力且网络白名单非空的已启用网关，在工作线程中用 `PluginRuntime::source()` 重建隔离运行时（同一有效网络白名单与 `plugin_data/<id>` 存储），按“歌名 歌手”（无匹配时退回歌名）搜索、按标题匹配度+歌手/专辑/时长打分选最佳结果，再调 `lyrics` 解析 LRC（含无时间戳纯文本回退）；结果经通道与 `lyric_lookup_generation` 校验当前曲目后写入现有歌词字段并内存缓存 `lyric_cache`，来源/说明使用插件的来源显示名（`provider_display_name`）而非硬编码平台名。查询期间 `lyric_note` 显示“正在查找在线歌词…”，失败/无匹配显示对应用户文案；在线曲目的封面与歌词由在线播放 worker 在音频就绪后异步抓取并写入 `online_track_cache`。**未真实联网验证**（沙箱无法访问在线插件网络）。
> - **正在播放页去重进度条**：`player_bar` 在 `Page::NowPlaying` 时不再渲染底栏进度行（`bar_seek`），只保留舞台 `now_controls` 的 `now_seek`；其他页面底栏不变，compact 外壳在正在播放页本就隐藏 `mini_bar`。`cargo check -p lilt-ui`、`bern check --target windows`、`bern build --target windows --release` 通过；因本机已有 Sulafat 实例占用单实例互斥锁，隔离实例未启动，**未做原生截图复核**。
> - **引擎响应性与状态安全修复**：在线搜索、在线播放（流解析+最多 48 MB 音频下载）、登录、会话查询、退出登录全部改到后台线程，经 `online_*_generation` 校验与 `online_task_rx`/`wake` 回收；在线播放音频就绪后，同一 worker 继续抓取封面与歌词，经 `online_track_cache` 供单曲循环/重播恢复。`save_persist` 改为 `state.json.tmp` 写后 rename，`load_persist` 解析失败先备份 `state.json.corrupt-*`；`sort_queue`/`move_queue_at`/`reorder_queue` 按原下标追踪当前项；删除当前播放项保留暂停状态、删末尾项停止播放；`seek` 成功后才写进度；专辑按（专辑名，艺术家）分组，`open_album`/`play_album` 使用复合专辑 ID；`add_current_to_playlist` 拒绝在线歌曲；`publish_snapshot` 仅在 `Snapshot` 变化时递增 revision，`LiltEngine` 改用 `publish_if_changed`。（backend 25 passed、core 2 passed，`cargo fmt --all --check` / `cargo check -p lilt-ui` / `bern check --target windows` 通过；未做真实联网与原生实拍。）
> - **验证**：`cargo fmt --all`；离线测试 **80 passed / 2 ignored**（backend 20、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过；`cargo check --locked --offline --target aarch64-linux-android -p lilt-lua`（NDK clang）通过；`bern build --target windows --release` 通过。**未验证**：Android 真机/模拟器的 JNI HTTPS、系统返回手势、竖屏实拍，插件商店真实联网安装，检查更新真实请求，本地无歌词歌曲的在线歌词真实联网查找，以及本轮控制台/商店/设置页的 Windows/Android 实拍均未做；本会话隔离 GUI 冒烟未能连上实例；未重建发行包。详见 `TODO.md` 顶部。

## 2. 当前版本基线（v0.4.1-alpha.5，2026-12-27）

- 当前发行标签：`v0.4.1-alpha.5`（`lilt/Bern.toml` 应用版本 `0.4.1-alpha.5`；验收记录见 `docs/BETA-RELEASE.md`，上一版记录归档 `docs/BETA-RELEASE-0.4.1-alpha.4.md`，更早为 `docs/BETA-RELEASE-0.4.1-alpha.3.md`、`docs/BETA-RELEASE-0.4.1-alpha.2.md`、`docs/BETA-RELEASE-0.4.1-alpha.md`）；上一版本序列为 `v0.4.1-alpha.4`、`v0.4.1-alpha.3`、`v0.4.1-alpha.2`、`v0.4.1-alpha`、`v0.3.4-rc1`、`v0.3.3`、`v0.3.2-beta.2`、`v0.3.2-beta.1`、`v0.3.1`、`v0.3.0-beta.6`。平台：Windows x64、Linux x86_64/arm64、Android arm64；工具链：rustc 1.100.1 / cargo 1.100.1 / Bern 0.7.1。
- 当前能力摘要：本地曲库扫描与两级缩略图、专辑聚类/分页、队列分页与拖拽排序、全量歌词跟随、系统“打开方式”/外部文件直接播放（`[[app.opens]]` + `take_opened()`）、Android SAF 媒体库文件夹选择（系统文件夹选择器授权，无所有文件访问权限；扫描/播放缓存/下载导出 `bern::platform::export_path` 未真机验证）、音频输出流断开自动重建（FIX-030）、Lua 插件管理（启用开关、卸载、网络授权、商店、控制台）、外部 `sulafat.netease` 插件（搜索/歌词/取流/音质选择/二维码与 Cookie 登录）、在线播放边下边播与完整缓存秒开（FEAT-027）、Linux HTTPS 传输（rustls，FEAT-028）、歌词三层视觉状态（FEAT-029）、确定性每日专辑推荐与队列持久化（FEAT-030/031）、在线流式缓存治理 V1（FEAT-032）、导出错误日志、检查更新；细节见顶部 2026-12-26/27 记录与 `docs/BETA-RELEASE.md`。
- **文档状态提示**：`docs/ARCHITECTURE.md` §6.3/§6.4 是 `0.3.0-beta.1` 时点的记录；§4.2 的 beta.3 表与 §4.3 的 beta.1 表为历史基线。当前能力、测试与发布边界以本文件顶部记录、`TODO.md` 与 `docs/BETA-RELEASE.md` 为准。
- **发行包**：由 `.github/workflows/multiplatform-beta.yml` 构建并发布到 GitHub Releases；本地 `artifacts/release/` 仅作临时暂存（未入库，可随时清理，详见 §6.3）。

## 3. 架构与工程实现

### 3.1 工作区与主要组件

```text
播放器/
├─ README.md                  人类向：项目介绍与特点
├─ AGENTS.md                  AI 向：工程实现、边界、构建测试基线（本文件）
├─ TODO.md                    AI 向：任务清单与验证记录
├─ LICENSE                    GPL-3.0-or-later 官方 GPLv3 全文
├─ scripts/build-windows-beta.ps1   原生测试版构建/冒烟/打包脚本
├─ lilt/                      唯一正式主线（Rust + Bern）
│  ├─ Bern.toml               应用元数据、默认系统主题、IPC 通道、图标与资源
│  ├─ assets/sulafat.png      Sulafat 图标（V2 dark 1024 源图）
│  ├─ lilt-protocol/          页面、曲目、专辑、艺术家、歌单、队列、歌词、色板状态与命令契约
│  ├─ lilt-backend/           共享权威后端：扫描、封面/歌词/色板、搜索、收藏、歌单、队列、音频控制、Lua 运行时
│  ├─ lilt-core/              Bern 协议适配层：缓存 Snapshot、发布 BackendEvent、转发命令
│  ├─ lilt-ui/                Sulafat 设计的 Bern 原生界面（42 个组件 / 1 个窗口）
│  └─ crates/                 lilt-domain / lilt-audio / lilt-lua（Lazer 风格运行时）
├─ examples/plugins/          Lua 插件示例（manifest.json + entry.lua）与接入边界说明
├─ docs/                      架构、逐版验证、Lua 参考、UI 规划、网易云插件文档
├─ artifacts/                 实测截图与生成的发行归档（release 未入库）
├─ licenses/                  Bern 与 Fluent 图标许可
└─ .github/workflows/         多平台 CI 构建与发布
```

> 旧 Node.js + Edge/Chrome 预览目录 `legacy-desktop/` 已于 2026-12-27 移除，不再属于工作区。

### 3.2 共享后端、Snapshot 与事件

- 新增纯库 `lilt-backend` 持有曲库/队列/播放/歌单/Lua 运行时等全部可变状态；`lilt-core` 只做 Bern 协议适配，不再拥有领域状态。
- `lilt-protocol` 的状态类型为 `#[state] Snapshot`，含 `backend_revision: i64`；适配层在命令或 `wake` 后拉取新快照并生成 `BackendEvent::SnapshotPublished { revision }`（进程内有界日志 + `drain_events`）。GUI 由 Bern 原生绑定读取该快照；生成的 CLI 走同一套协议命令。
- **两个 revision 不要混淆**：CLI `state` 外层 `revision` 是 Bern 自身快照发布计数；`values.backend_revision` 是共享后端的权威修订号。首次 `wake` 会初始化持久化、音频 worker 与扫描计划，初始 `backend_revision` 可比 Bern 外层高一位。
- 前后端仍在同一原生进程内，不是独立 HTTP/WebSocket 服务；事件目前是进程内日志，不是可订阅网络流。
- **系统“打开方式”/外部文件（FEAT-016）**：`lilt/Bern.toml` 的 `[[app.opens]]` 声明 `.flac/.mp3/.wav/.ogg/.oga/.m4a/.aac`；Windows 由 `setup.exe` 写入 `OpenWithProgids`/`Capabilities\FileAssociations` 与右键菜单，Linux/macOS/Android 由 Bern 生成对应声明。引擎在 `LiltEngine::wake()` 调 `bern::files::take_opened()` 取 URL，经 `bern::files::file_path()` 转为本地路径后调 `Backend::open_files`：只接受 `AUDIO_EXTENSIONS` 中存在的文件，`scan_one` 解析后加入曲库与仅会话保留的 `opened_tracks`（`apply_scan` 合并恢复外部曲目），替换播放队列并从第 0 首播放、跳转正在播放页；`file:` 之外的 URL（如 Android `content:`）会被忽略。
- 分层理由与 beta.1 时点的细节见 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) §6；该文档后续状态以本文件为准。

### 3.3 Lua 插件运行时（Lazer 风格子集）

- **清单/包**：Lazer schema 1 风格字段（`apiVersion=1`、`id`/`provider` 校验、gateway 必填 provider 等）；**目录加载**，校验目录包文件类型/数量（256 文件）/大小（8 MiB 总量、2 MiB 单文件）/路径（200 字符）/软链接，允许包内 Lua 模块与文本资源，忽略打包杂物。**不含 ZIP 安装器**。
- **运行时**：入口只执行一次，返回 `{ call = function(operation, args) ... end }`；每个插件独立 Luau VM；移除文件/环境/动态加载/`print` 等危险全局；包内 `require` 并缓存；默认 250,000 预算单位 + 40s 墙钟 + 64 MiB 内存，超时后惰性重建 VM 并保留 storage/log；数据边界拒绝函数、非法键、NaN、超深嵌套与超表。**预算单位是每回调 interrupt 计 1**（beta.1 曾按每 interrupt 计 1000，误伤真实网易云插件后已校准）。
- **离线 host**：`json/url/log/info/resource/storage/cookie/now/random_hex/sleep` 与 `crypto`（md5、sha1、sha256、hmac、AES-128/192/256 CBC+ECB + PKCS7、`rsa_modpow`、base64、xor、zlib）。
- **受限网络 host（beta.3）**：Windows 上 `host.http` 使用 WinHTTP，仅 `https://`，按 manifest `permissions.network` 匹配 host+port 白名单；DNS 预检要求解析出的全部 A/AAAA 为公网 IP；禁用自动重定向；请求体上限 2 MiB、响应体上限 8 MiB；过滤头并拒绝 CRLF 注入；单次 40s 预算 + 30s 接收超时。WinHTTP 仍按系统 DNS 解析连接，未做自定义解析器固定。`download_media` 是仅后端可用的受限下载入口（同一 HTTPS 策略，音频缓存上限 48 MiB）；Lua 插件自身只能经 `host.http` 发请求。
- **仍未实现**：ZIP 安装器、socket/WebSocket/timer/player/UI/data 授权、`host.add_setting`、KRC 相关解密；`search/lyrics/stream` 之外的写入类 provider 操作未接 UI。
- 参考取证与差距见 [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。

### 3.4 网易云音乐插件接入（外部网关 + Lazer 后备）

- **外部 clean-room 网关（不随 Sulafat 分发）**：`sulafat.netease`（id `sulafat.netease`，provider `netease`，v0.2.1）移至独立仓库 `sulafat-plugins/plugins/sulafat.netease/`，由 `entry.lua` 与 `ncm/{config,store,model,wire,account,catalog,discover,social}.lua` 组成。Sulafat 仓库已删除 `lilt/lilt-backend/src/builtin_plugins/`、`BUILTIN_NETEASE_FILES` 与 `install_builtin_plugins()`，不再内嵌/自动安装任何插件；用户把插件文件夹复制到 `%LOCALAPPDATA%\Lilt\plugins\sulafat.netease`（或 `LILT_DATA_DIR/plugins/...`）后，在设置→Lua 插件启用总开关、重载并打开单插件开关。它只按 `ncm-api-rs` 等公开参考实现 NetEase 的 eapi/weapi/web 加密与端点（AES-CBC/ECB、textbook RSA、md5 digest，设备 Cookie 仅在 eapi 请求注入），**未复制 `lazer.netease` 闭源代码，也未读取/复制 Lazer 的 `lua_plugin_data`**。平台侧不再硬编码网易云网关优先：登录方式与能力按插件 `describe.providers[].auth` 声明，经 `gateway_supports_auth`/`account_gateway_index` 选择提供能力/登录方式的网关（FEAT-013）。
- **Lazer 后备**：`lazer.netease` 1.3.8 为 `closed-source` / `license: Private`，不得入库或进发行 ZIP。`scripts/install-lazer-netease.ps1` 只把允许的 Lua/JSON/Markdown/文本文件复制到 `%LOCALAPPDATA%\Lilt\plugins\lazer.netease`，跳过 `.network-enabled` 与 `lua_plugin_data` 凭据；已有同名目录先备份。它是可选的用户本机导入方式；默认情况下 Sulafat 不自带任何在线插件。
- **清单/能力**：`manifest.json` 的 `permissions.network` 为 4 个白名单主机（`music.163.com`、`interface.music.163.com`、`clientlog.music.163.com`、`*.music.126.net`）；声明 14 项 capabilities（search/browseAlbums/playlists/editPlaylists/favorites/lyrics/scrobble/recommendations/savedAlbums/comments/listenTogether/radio/charts/homeFeed）与 auth（qr/sms/password/cookie/exportCookie）。操作表同时接受 camelCase 与 snake_case 别名；`entry.lua` 把网关错误码映射为 `{ error = { code?, httpStatus?, reason } }`（401/403/301/302/44 等→code 40 + HTTP 401；-460/406/429→HTTP 429），非网关 Lua 错误继续抛出。
- **已实现的插件操作**：账户 `session/loginCookie/loginPassword/loginCaptcha/sendCaptcha/qrKey/qrUrl/qrCheck/logout/exportCookie`；目录 `search/song/album/albums/savedAlbums/albumSongs/artist/artistSongs/artistAlbums/playlists/playlist/playlistSongs/createPlaylist/addToPlaylist/removeFromPlaylist/favorites/setFavorite`；播放 `stream/lyrics/playStats/scrobble`；发现/社交 `recommendations/homeFeed/charts/radio/comments/setCommentLiked/listenTogether/playActivity`；`settingsChanged`/`playerEvent` 为安全桩。**实际联网只验证了** `search`、`lyrics`、`stream`、`session`（匿名/无效 Cookie）、`loginCookie` 拒绝态、`qrKey/qrUrl/qrCheck`（web）；其余操作仅有离线模型/映射单测或编译验证，未做真实账号联调。
- **音质选择与会员封顶**：`describe()` 暴露 `qualities = { levels: [standard, higher, exhigh, lossless, hires], labels, default: "exhigh", caps: { free: "higher", vip: "lossless", svip: "hires" } }`。`stream(id, quality)` 支持别名（`low/128`→standard、`medium/192`→higher、`high/320`→exhigh、`flac/lossless/999`→lossless、`hires/hi-res/sky`→hires），先用 `/api/w/nuser/account/get`（weapi）读取会员等级并由 `vip_info_v2`（`/api/music-vip-membership/client/vip/info`）按 `expireTime > now` 精确判定：`model.membership` 增加 `vipType=110`（黑胶 VIP）兜底，`model.membership_info` 对有效 `redplus(vipCode=300)` → SVIP、有效 `associator/musicPackage` → VIP、全部过期 → free，请求失败回退 `vipType`；再把请求封顶到对应 cap，并按 cap→低逐级调用 `/api/song/enhance/player/url/v1`（`level` + `encodeType=flac`）回退；`freeTrialInfo` 视为不可用返回错误码 70；返回 `url/suffix/transcoded/headers/contentType/bitRate/size/quality/membership`，http 链接升级为 https（插件 v0.2.1，见 FIX-018）。
- **应用侧音质选择**：协议新增 `OnlineQuality`（Standard/Higher/Exhigh/Lossless/Hires）→ `Snapshot.online_quality` + `set_online_quality(quality)`；`Persist.online_quality` 以 `standard/higher/exhigh/lossless/hires` 持久化，默认 `Exhigh`；`lilt-core` 委托齐全；设置→音频新增 `settings_quality_row` 与 `online_quality_picker`（expanded 左右行、compact 堆叠）。`play_online_track` 用所选 key 调 `stream`，并按返回的 `quality` 生成 `current_meta`/`online_status`（如“极高 320 kbps 本地缓存”）；`online_status`/缓存文件后缀使用实际返回的音质，下载仍限制 48 MiB，签名 URL/请求头/Cookie 不进入 Snapshot/事件/队列。
- 搜索/播放/账户/清理边界（保持）：搜索页“网易云搜索”按钮与“网易云”结果 tab；只把规范化后的标题/歌手/专辑/时长/来源写入 `Snapshot.online_tracks`；点在线结果→`play_online_track`→插件 `stream`→受限下载缓存到 `<data>/streams/netease/`→Rust 音频引擎；在线封面缓存 `<data>/covers/online_<id>.jpg` 并走色板提取；在线歌词取候选 `lrc` 交 `parse_lrc`，来源标“网易云音乐 · Lua 插件”。设置→账户页提供“二维码登录”主卡片（`start_qr_login`/`cancel_qr_login`，后台约 2 秒轮询插件 `qrKey`/`qrUrl`/`qrCheck`，状态映射 801/802/803/800/8821，登录成功自动刷新会话）与 Cookie 备用卡片（检查会话、退出登录，`TextInput(kind: secure)` 提交后清空）；登录方式与入口按插件 `describe.providers[].auth` 声明显示。`online_login` 只把 Cookie 转发给插件 `loginCookie`/隔离 storage，不进入 Snapshot/事件/日志；`loginPassword/loginCaptcha/sendCaptcha/exportCookie` 已在插件内实现但**未接界面**。关闭 Lua、重载插件或切回本地搜索会清空在线结果；关闭 Lua 卸载运行时（含 Cookie 内存态）并清空在线结果，磁盘插件 storage 保留。

### 3.5 界面实现要点

- 播放模式：协议 `PlaybackMode` 写入 `Snapshot.play_mode`；`Shuffle → shuffle`、`RepeatOne → repeat.1`、`RepeatAll → repeat`、`Sequence → list.bullet`，播放栏/正在播放页/设置→音频三处按状态渲染；默认模式 target 保留 `bar_mode`/`now_mode`/`settings_cycle_mode`，其他模式带后缀（如 `bar_mode_shuffle`），自动化别缓存旧 target。
- 圆角：`Button`/`IconButton` 基础 10，导航 11、卡片/设置 16、紧凑行 8、圆形播放 22。
- Lazer 参考落地：侧栏只保留 `Sulafat` 字标（无顶部图标、“天琴 · 本地音乐”副标题）；设置→音频为分组设置行（音量/在线音质/播放模式/音频输出；在线音质 Picker 见 §3.4）；底栏音量为默认关闭的 `PopoverButton`，在 240 DIP flyout presenter 内使用填满可用宽度的横向音量卡（音量和百分比一行、下方横向滑条）。**2026-12-25 调整**：此前 64×144 竖向小卡在浅色主题里露出大片空白方框，不好看，已废弃并实测亮/暗截图 `artifacts/native-ui-theme-20261225/volume-{light,dark}.png`。Bern 0.7.1 的 flyout 有 240 DIP 最小宽度，升级 Bern 或改页面背景色后需重验这个适配。
- 动态强调色：Rust 解码当前封面（JPEG/PNG）→ 提取主色并 HSL 归一化（饱和度 0.45–0.82、亮度 0.54–0.70）→ `accent`/`on_accent` 语义色板 → `WindowSet(palette:)`；无封面回退品牌 `#F0646C`。主按钮、暂停按钮、进度条、开关、歌词活动行、当前队列项随之变化。
- **正在播放页（2026-12-25 重构）**：`lilt-ui/src/lib.rs` 的 `now_page` 仅在 `Page::NowPlaying` 时占据侧栏右侧、底栏上方的主内容视口，根 `Stack(variant: now_stage)` 不受 28 px 页面内边距约束。有封面时用同一缓存封面 `Image(source: app.cover, fit: cover, blur: 72)` 铺满舞台，再叠 `Canvas` 的 `surface.canvas` 0.72 阅读遮罩与 `accent` 0.07 薄染。舞台内 `ScrollView(axis: vertical, indicators: hidden)` 包 `Row(padding: 40, gap: 56)`：左列 400 宽（400×400 / corner 22 封面、36 bold/44 行高的标题、歌手/专辑、plain 心形与专辑图标、原有播放控件和进度、`current_meta` caption），右列 600 宽并 `padding_y: 72`（无面板、无页眉；活动歌词 30 bold/40 行高 `accent`，其余 24/33 行高 secondary，末尾歌词来源 caption，外层 gap 18）。无当前曲的分支**也必须保留 `ScrollView`** 才能让根 Stack 撑满、底栏贴底，空态用 `padding_y: 180` 居中。原来的 `now_favorite`/`now_unfavorite`/`now_open_album`/`now_prev`/`now_pause`/`now_play`/`now_next`/`now_mode*`/`now_seek` id 与动作保留（CLI 实际 target 前缀为 `now_page.`）。
- **底栏封面入口**：`player_bar` 在 `has_current` 时把封面（无封面时用 `thumb_ph` 占位）包进 `Button(id: bar_open_now, variant: barcover)`，`padding: 2`、`corner: 12`，悬停/按下改变底色；label 是 `打开正在播放页：{title}`，动作 `app.go(Page::NowPlaying)`。没有当前曲时不渲染此按钮（占位不可点）。实际 `ui inspect` target 为 `player_bar.bar_open_now`。`Button.barcover` 的底色与 `Stack.bar` 明暗色保持一致，后续改底栏底色时要同步更新。
- **关于页（2026-12-25 精简 + 检查更新）**：关于页删除两段产品/边界描述，保留“关于 Sulafat / 天琴”标题、`版本 {window.app_version}` 与 `{platform} · 原生测试版` 行；新增 `about_check_update` 按钮（动作 `app.check_update(window.app_version)`）与 `app.update_note` 结果行。后端 `check_update` 用后台线程 GET `api.github.com/repos/houmu05/sulafat/releases?per_page=15`（列表端点：既有发布全是 prerelease，`/releases/latest` 会 404），`pick_latest_release` 跳过 draft、按 `compare_release_versions`（数值核心 + 预发布后缀）取最新，`wake` 排空结果写 `update_note`。网络走 `lilt-lua` 新增的 `app_https_get`（pub 包装，同一 HTTPS-only/白名单/DNS 公网预检/禁重定向策略；**仅 Windows 有 WinHTTP 传输**，Android/Linux 返回“host.http is unavailable”摘要进 `update_note`）。首页底部面板同样移除“单二进制…”描述行。
- **Lua 插件设置**：设置总览的插件卡片与 `SettingsSection::Plugins` 标签改为“Lua 插件”；页内按 Lazer 插件管理参考重排：标题“插件管理”+ `Snapshot.plugin_count`（“N 个插件已安装”）、提示条、插件目录/重载卡片、插件卡片（40×40 图标块、名称、`id · Lua · vX`、权限、失败/禁用状态、右侧开关）与页尾控制台；保留总开关 `lua_toggle`，每行 `Switch(id: plugin_toggle, checked: plugin.enabled)` 调 `set_plugin_enabled(plugin.id, plugin.enabled)`；禁用插件保留清单/文件/隔离存储但不加载运行时。页尾新增“Lua 控制台”面板：`TextInput(kind: multiline, id: lua_console_input)`、`lua_console_run` 与 `Text(app.lua_console_output)`，后端在第一个已启用插件 VM 中执行并捕获 `print`/返回值；图标用 WinUI 图标集内已有的 `keyboard`（`terminal` 不在集合，`bern check` 会报错）。**首次网络授权（2026-12-25 工作树）**：`Persist.plugin_network_grants: HashMap<String,bool>` 记录每插件选择；`scan_plugins` 对声明网络且无记录的启用插件清空运行时 manifest 的 `permissions.network`（保持离线可加载），并在快照放入 `plugin_consent_*`；`Modal(width: 540)` 组件 `plugin_consent_modal`（根 Stack 内，`if app.plugin_consent_pending`）显示插件名/meta、`plugin_consent_hosts` 白名单、`plugin_consent_allow` 开关、本地存储说明与 `plugin_consent_close`；`set_plugin_consent_allow` 暂存、`confirm_plugin_consent` 持久化并重扫下一个。允许后恢复白名单，拒绝后持续拒绝全部网络。插件卡片在声明网络时显示网络权限按钮：`plugin_network_btn_manage`（已允许）或 `plugin_network_btn_regrant`（未授权/已拒绝，`PluginRow.network=false/true` 与 `network_allowed` 驱动），点击调用 `open_plugin_consent(id)` 重新打开授权框（后端 `plugin_network_info` 保存原始白名单/存储/meta）。
- 页面功能清单以 [`README.md`](README.md) 为准；界面规划与路线图见 [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)。
- **Android 竖屏（compact）外壳**：`[layouts] compact_below = 900`，宽度 <900（手机竖/横屏）走 `mobile_shell` 而不是侧栏：页面滚动区（NowPlaying 全幅，其余页 18 padding）+ `mini_bar`（`mini_open_now`/`mini_open_library`/`mini_prev`/`mini_play`/`mini_pause`/`mini_next`/`mini_queue`）+ `tab_bar` 五 tab（`tab_home/search/library/playlist/settings` 及 `_on` 变体；library tab 覆盖专辑/艺术家，playlist tab 覆盖歌单详情）+ `queue_sheet`（`BottomSheet(detents: large, drag_indicator:)`，复用队列抽屉的 `queue_sort_*`/`queue_play_row`/`queue_up`/`queue_down`/`queue_remove` id——不同组件同 id 是 Bern 认可的）。各页 compact 变体：`home_hero` 118 封面两列、`track_row`/`online_track_row`/`playlist_track_row` compact 收成两行并隐藏艺术家/专辑列、`library_header`/`library_controls_row` 分类与排序分行、`album_hero` 132 封面窄栏、`playlist_hero_row` 操作按钮 `Flow`、`now_layout` 单列 280 封面 + 新增 `now_queue` 入口、设置页 `appearance_mode_row`/`settings_volume_row`/`settings_mode_row`/`storage_scan_row` 堆叠；Android 设置→存储（FEAT-017）改为 SAF 媒体库选择（`pick_folder` 文件夹选择器按钮 + `rescan_folder_android`），已无“共享存储权限/前往授权”块。**DSL 坑（已核实）**：`width: fill` 仅 Button 支持（Column/Row 报错）、`ScrollView` 没有 `height`（用 `Stack(height:)` 包）、元素语法是 `{ children } => action`（动作在子节点之后）、同一控件在 `Adaptive` 两个分支可复用 id 但普通 `if` 分支内不可、`pick:` 必须绑定 `MediaSource` 会话草稿字段（不能是 `String`）。Windows `min_width = 1360` 恒走 expanded；**compact 目前只有 `bern check` 编译校验，无真机实拍**。
- **compact 移动端适配（2026-12-27 FEAT-023，待确认）**：`mini_bar` 改为圆角卡片 `Stack.mobmini`，`tab_bar` 改为悬浮 Dock `Stack.mobdock`（选中 tab 为图标+文字 accent 胶囊，未选中仅图标）；歌曲库顶部分类改用 `Flow` 胶囊按钮 `lib_tab_tracks/favorites/albums/artists`（+`_on`），搜索页 `Adaptive(id: search_bar_row)` 在 compact 为全宽输入+搜索/清除行+结果分类胶囊+居中空态，歌单新建/重命名 `Adaptive(id: playlist_compose_row/playlist_rename_row)` 在 compact 纵向堆叠；正在播放 compact 拆为顶栏（`now_collapse`、`now_info_toggle`、`now_show_lyrics`/`now_show_cover`，会话字段 `LiltDraft.now_lyrics_view` 切换封面/歌词视图）+ 中间滚动内容（`now_actions_compact`）+ 底部常驻迷你曲目/进度/控制（`now_controls_compact`，保留 `now_*` 原始 id）；桌面 expanded/large/medium 与协议不变，预览图 `vibe_images/sulafat-android-mobile-refresh-preview.png`，**仍无 Android 真机/模拟器实拍**。

### 3.6 数据目录与环境变量

- 数据目录：桌面为 `%LOCALAPPDATA%\Lilt`，包含 `state.json`、`covers/`（含 `online_*.jpg`）、`streams/netease/`、`plugins/`、`plugin_data/<id>/storage.json`、`lua.enabled`。可用 `LILT_DATA_DIR` 重定向整个数据目录；`LILT_LIBRARY_DIR` 用于开发/测试覆盖默认音乐文件夹。
- **Android 数据与扫描**：`data_dir()` 解析优先级为 `LILT_DATA_DIR` → Android `bern::platform::external_files_dir()/lilt` → `%LOCALAPPDATA%\Lilt` → XDG → `.lilt-data`（OnceLock 缓存）。Android 媒体库通过系统文件夹选择器（SAF `content://.../tree/...`）选择，无需 `all_files_access`/`MANAGE_EXTERNAL_STORAGE`：`LiltDraft.picked_folder: MediaSource` 经 `Button(pick:, files: "folder")` 由 `OpenDocumentTree` 返回并自动 `takePersistableUriPermission`（失败回退只读），动作 `scan_document(folder: MediaSource)` 进入 `begin_scan`；tree/document URI 持久化在 `state.json` 的 `library_folder`（旧版保存的 `/storage/...` 路径在 Android 初始化时清除），`rescan`/空参数 `scan` 回退到它，`Snapshot.folder_label` 显示解码短标签（如 `Music`）。SAF 扫描在后台线程用 `bern::files::walk`（隐藏文件夹跳过，保留音频扩展名与 `.lrc`），`bern::files::open` 得到 `Read+Seek` 交给 lofty `Probe::new`，同名 LRC 从树内对应文档读取；播放时 `materialize_document` 把文档流式复制到 `<data>/streams/saf/<hash>.<ext>` 再交给 `AudioHandle::load`（首次播放有复制等待）；SAF 媒体库下载暂不支持（`download_unsupported`）。设置→存储与首页文案不再写死 “Windows”，改用快照 `platform_label`（如 `Android arm64`）与运行时 `data_dir`。
- `state.json` 保存收藏、收藏时间、加入时间、最近播放（去重）、用户歌单、音量与外观偏好（`appearance`: system/light/dark）与上次扫描文件夹（`library_folder`）；`lua.enabled` 保存 Lua 开关。播放模式、当前页/分页目前重启后不保留。**当前没有 SQLite**。
- Lua `storage` 按插件隔离、1 MiB 上限；插件未声明对应 permission 时读静默、写报错。

### 3.7 许可证

- **项目许可**：除 `licenses/` 与其它另有声明的第三方材料外，Sulafat / 天琴的原创代码与文档采用 **GPL-3.0-or-later**（“either version 3 of the License, or (at your option) any later version”；2026-12-25 由用户决定从 GPL-3.0-only 改为允许后续版本）。根 [`LICENSE`](LICENSE) 是 GNU General Public License v3 官方全文（GPLv3，29 June 2007；35,149 字节；only/or-later 共用同一文本）。SPDX 统一写 `GPL-3.0-or-later`，不要写成 `GPL-3.0`、`GPL-3.0+` 或 `GPL-3.0-only`。
- **SPDX / Cargo 元数据**：`lilt/Cargo.toml` 的 `[workspace.package]` 设 `license = "GPL-3.0-or-later"`，7 个自有成员包（`lilt-protocol`、`lilt-backend`、`lilt-core`、`lilt-ui`、`lilt-domain`、`lilt-audio`、`lilt-lua`）用 `license.workspace = true` 继承并保持 `publish = false`。Bern 0.7.1 的 `Bern.toml` schema 没有 `license` 字段，不要往 `[app]` 里塞未知键；许可证由根 `LICENSE`、Cargo 元数据和发行包元数据承载。
- **第三方保持原许可**：`licenses/Bern-LICENSE.txt`、`licenses/fluent-icons-LICENSE.txt` 为 MIT；`Cargo.lock` 中依赖的各自许可、Microsoft VC++ 运行库条款、`THIRD-PARTY-NOTICES.md` 均不改为 GPL。闭源 `lazer.netease` 不复制进仓库或发行包，不属于本项目许可范围。
- **发行脚本与元数据**：`scripts/build-windows-beta.ps1` 把根 `LICENSE` 作为必需输入并复制到发行包根目录；`使用说明.txt` 带“许可证”段；`BUILD-INFO.json` 写 `license = "GPL-3.0-or-later"`；生成的 `THIRD-PARTY-NOTICES.md` 头部区分自有 workspace 包（GPL-3.0-or-later）与第三方包（保留各自许可）。**该脚本含中文字面量，必须保持 UTF-8 with BOM 与 CRLF**（2026-12-25 编辑后为 BOM + 398 个 CRLF 换行）。

## 4. 能力与实测基线

### 4.1 当前已实现的本地能力（来自原 README）

- **本地曲库**：扫描 `%USERPROFILE%\Music` 或任意文件夹，支持 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；读取标题、艺术家、专辑、时长、采样率、位深、曲目号与年份；中文拼音全拼/首字母搜索；分页（每页 50 首）。
- **本地封面与歌词**：读取音频内嵌封面并缓存到本机；专辑卡片、大封面、小封面。读取内嵌歌词或同名 `.lrc`（多时间戳、逐字标签清理、UTF-8/UTF-16 BOM）；正在播放页显示完整歌词并按当前行滚动高亮（逐词进度由 `lit` 时钟推进）。
- **动态主题强调色**：实测 `1989 (Deluxe)` → `#D5B98F`（深色文字）、`BOOTLEG` → `#EA352A`、`アイドル` → `#EA2AE9`、`孤勇者` → 黄绿色；无封面回退 `#F0646C`。
- **我喜欢与最近播放**：正在播放页切换喜欢/取消；本地收藏持久化，“我喜欢”按排序显示，曲目行有爱心标记。
- **持久化**：见 §3.6；`LILT_DATA_DIR` 可重定向整个数据目录。
- **Lua 插件**：设置→插件有启用开关、插件目录、重新加载；每插件独立 Luau 沙箱、`call(operation, args)`；能力与边界见 §3.3。示例在 [`examples/plugins`](examples/plugins)。

### 4.2 历史基线：0.3.0-beta.3 实测摘要（仅历史参照，不代表当前版本）

| 项目 | 续作实测 |
| --- | --- |
| 共享后端 | 新增 `lilt-backend` 持有全部可变状态；`lilt-core` 仅 Bern 协议适配 |
| Snapshot / Event | `Snapshot` + `backend_revision`；命令/`wake` 后发布 `BackendEvent::SnapshotPublished`；CLI 外层 `revision` 与 `values.backend_revision` 含义不同 |
| Lua 清单/包 | schema 1 风格字段与目录包校验；仍是目录加载，无 ZIP 安装器 |
| Lua 运行时 | `call` 契约、每插件 VM、沙箱、包内 `require`、250,000 单位 / 40s / 64 MiB，超时惰性重建并保留 storage/log |
| Lua host | 离线 host + crypto；Windows `host.http` 为受限 WinHTTP HTTPS（白名单、DNS 公网预检、禁重定向、体限制、头过滤）；`host.add_setting` 未实现 |
| 网易云插件 | clean-room 网关 `sulafat.netease`（多模块 `entry.lua` + `ncm/*.lua`）位于独立 `sulafat-plugins` 仓库、不随 Sulafat 分发：搜索/歌词/取流、按会员封顶的音质选择（默认 exhigh；free→higher、VIP→lossless、SVIP→hires）、Cookie 登录入口；用户需复制到插件目录。`lazer.netease` 闭源插件同样不随包分发，可用导入脚本作后备 |
| 哔哩哔哩插件 | FEAT-022：`sulafat.bilibili`（`sulafat-plugins/plugins/sulafat.bilibili/`，`provider=bilibili`，v0.1.0）：WBI 搜索、DASH 音频取流/档位映射、字幕+LRCLIB 歌词 LRC、QR/Cookie 登录、收藏夹；9 项网络白名单含 `*.bilivideo.{com,cn}:8082`；live 测试 `live_bilibili`（公开 describe/search/stream+下载/lyrics/qrKey/qrUrl/无效 Cookie）；**未验证真实账号登录与收藏/歌单写入、原生 UI** |
| 实际联网验证 | `lilt-lua` ignored live 测试：公开搜索“周杰伦”5 首（首条《屋顶》id `5257138`）、歌词 1 候选、`stream(low)` 返回 `audio/mpeg`/`mp3`（`m801.music.126.net`，白名单内）；weapi 无效 Cookie 返回错误 40、匿名 session null；QR web `qrKey/qrUrl/qrCheck` 返回 800/801/802；匿名音质封顶 low→standard、high/lossless/hires→higher（membership free）。未读取 Lazer Cookie，未做真实账号登录 / VIP/SVIP 音质提升测试 |
| 原生联网端到端 | 应用与生成 CLI 放到短 ASCII 路径后：启用 Lua→列出网易云 v1.3.8→`search-online 周杰伦` 21 首→点《屋顶》→缓存 `5257138.mp3`（5,105,833 字节）→播放进度前进、歌词/封面出现→原生截图。截图在 `artifacts/native-beta-netease-20261224/`（`search-netease.png`、`now-playing-netease.png`、`account-netease.png`、`settings-audio-beta3.png`） |
| 自动化 | `cargo test --locked` 60 通过（lua 48、backend 4、core 2、audio 3、domain 3；另有 2 个 live 测试默认 ignored：HTTPS 权限 smoke 与网易云插件 test）；`cargo fmt --all`；`bern check --target windows`（19 components / 1 window）与 `bern build --target windows --release`；**2026-12-25 工作树（插件迁出后）重跑：70 passed / 2 ignored**（backend 12、lua 50、core 2、audio 3、domain 3；1 个离线 ignored + 1 个 live ignored），`bern check` 双端 24 components / 1 window 与 `cargo check -p lilt-ui` 通过 |
| 原生实测 | 短 ASCII `TEMP` 下启动新构建：初始 `bern-revision=1 / backend_revision=2`；`set-lua --enabled true` 后示例与临时 storage-smoke 插件加载，`storage.json` 写入 `{"loaded":{"count":1}}`；关闭后插件与运行时清空、`backend_revision=4`。截图 `artifacts/native-beta-lua-20261224/settings-plugins.png` |
| 界面修复 | `PlaybackMode` 进入快照；四态图标与按钮圆角见 §3.5 |
| Lazer 参考 UI | 侧栏字标、设置→音频分组行、底栏竖向音量 Popover；截图 `artifacts/native-beta-icon-20261224/bar-volume-{closed,open}.png` |
| 构建/打包 | `0.3.0-beta.3` 实跑通过：隔离冒烟 `scanned=3; playing=0:01->0:02; paused=True; resumed=True; lua=已加载 · API v1`；ZIP 与 `.sha256` 已生成（详见 §6.3） |

> 本轮没有重跑全量真实曲库、长期内存曲线或第二台机器/Windows 10 验证；登录只接了 Cookie 且未用真实账号 Cookie 验证成功分支。

**2026-12-25 工作树补充实测（历史记录，非当前基线）**：最终代码实跑 `cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **62 passed / 2 ignored live**（lua 49 + 1 ignored、backend 5、core 2、audio 3、domain 3，live_netease 另 1 ignored）；`bern check --target windows` → `19 components / 1 window`；`bern build --target windows --release` 通过。短 ASCII 隔离实例（独立 `LILT_DATA_DIR`、两首演示 FLAC 的副本 + 合成同名 `.lrc`）中，Home 与 Library 的 `player_bar.bar_open_now` 均进入 `NowPlaying`；收藏、暂停、恢复控件实测通过；亮/暗与 1360×740 最小窗口截图见 `artifacts/native-now-playing-20261225/`。合成歌词仅用于排版测试，不代表真实歌词或在线链路回归。

### 4.3 历史基线：0.2.0-beta.1 实测摘要（仅历史参照，不代表当前版本）

完整记录与截图见 [`docs/BETA-RELEASE-0.2.0-beta.1.md`](docs/BETA-RELEASE-0.2.0-beta.1.md)。

| 项目 | 结果 |
| --- | --- |
| 原生构建 | `bern check`：`Checked lilt for winui3-windows (18 components, 1 windows)`；release 成功 |
| Rust 测试 | domain 3 + audio 3 + lua 5 + core 3（LRC 2 + 色板 1）= 14 通过（protocol 0） |
| 主可执行文件 | `lilt.exe` ≈ 11.4 MB（XAML Islands 前端 + Rust 引擎 + Luau + 封面解码；无 WebView2/Chromium/Node） |
| 演示 16 首 FLAC（旧演示库，已随 `legacy-desktop/` 移除） | 16 首 / 16 张专辑；16 张内嵌封面全部缓存；`BOOTLEG / LOSER` `FLAC · 44.1 kHz · 24 bit`，4:03 正常播放；首页主推、每日推荐 8 首、专辑卡片、专辑/艺术家详情、歌单、我喜欢、队列与设置子页全部走通 |
| 真实个人曲库 `C:\Users\houmu\Music` | 1584 首 / 1038 张专辑；全量扫描冷 14.5 s / 热 4.4 s；封面缓存 1285 文件 / 466.0 MB；音乐库 32 页、每页 50 首 |
| 动态主题色 | 同一会话随专辑切换 `#D5B98F` / `#EA352A` / `#EA2AE9` / 黄绿；无封面回退品牌 `#F0646C` |
| 同步歌词 | 内嵌歌词与同名 `.lrc` 均支持；1:05 定位活动行=第 12 行、9 行窗口居中；UTF-8/UTF-16 BOM、多时间戳、逐字标签清理 |
| 播放控制 | 播放、暂停/继续、上一首/下一首、进度、音量持久化、循环模式、播完自动下一首均通过真实 UI 控件或 CLI 验证 |
| 数据与持久化 | 收藏/我喜欢、收藏时间、最近播放、歌单（创建/改名/添加/移除/移动/播放/删除）、音量、Lua 开关写入 `state.json`/`lua.enabled` |
| Lua（当时） | 示例插件 `Sulafat 示例插件 0.1.0`（`example.sulafat.listing`）经真实开关加载：`已加载 · API v1`；关闭即清空，明示不提供音源 |
| 内存 | 演示 16 首播放：WS ≈ 101.7 MB / Private ≈ 76.6 MB；全库 1584 首首页：WS ≈ 108.6 MB / Private ≈ 85.1 MB |
| 发行包 | `Sulafat-0.2.0-beta.1-windows-x64.zip`（隔离冒烟通过；SHA-256 见发行目录） |

## 5. 当前边界与未验证（v0.4.1-alpha.5）

- **在线能力依赖外部插件**：在线搜索、歌词、封面上屏与播放由已启用并获网络授权的插件提供，应用默认不随包分发任何在线插件；纯本地模式不发起在线请求；本地曲库与在线结果未做统一来源去重。写入类操作（歌单/收藏/评论/推荐等）未接 UI，界面只接公开搜索、歌词、取流与 Cookie 登录。
- **登录与凭据**：账户页提供二维码登录主卡片与 Cookie 备用登录、检查会话与退出；短信/密码/导出 Cookie 未接界面。真实二维码扫码端到端登录与账号会话识别未做完整联网实测；VIP/SVIP 音质提升仅由插件层联网探针验证（`vipType=110` 黑胶 VIP 返回无损 FLAC），应用内下载/播放页未重新点击复查；网络错误/风控分支未全量验证。
- **外部文件打开（FEAT-016）**：`[[app.opens]]` 声明 `.flac/.mp3/.wav/.ogg/.oga/.m4a/.aac`；Windows 只有通过新版本 `setup.exe` 安装才写入 HKCU 文件关联/右键菜单/`OpenWithProgids`/`Capabilities\FileAssociations`（便携 ZIP 不注册；注册表键在卸载时移除）。本机已安装的 0.4.1-alpha.2 尚未包含该声明，需重装新版本后“打开方式”才会出现 Sulafat。引擎只消费 `file:` URL（Android `content:` URI 未接入），外部文件进入会话曲库 `opened_tracks`（重扫后保留）并在应用重启后不保留；**未做原生安装/“打开方式”点击实测**（运行中的安装版持有单实例互斥锁，未终止该进程）。
- **在线播放与缓存限制**：在线曲目按所选音质（默认 exhigh，按会员等级封顶并逐级回退）使用 FEAT-032 缓存治理：完整缓存为 `<data>/streams/<provider>/<request-key>.<variant-key>.<suffix>` + sidecar `.meta`（`Writing/Complete/Invalid`），快速命中仅接受 `actual_quality==requested_quality`，降级音质需 resolve 后按 `(requested,actual,suffix)` 精确复用；未命中时边下边写到稳定路径，缓冲约 10 秒（按搜索时长与插件 `size`/`bitRate` 估算）后开播，单曲下载上限 48 MiB；桌面/Android 自动缓存上限 512/256 MiB、单曲 48 MiB 预留、90% 触发 LRU 驱逐、`Reserve=clamp(2%,128MiB,512MiB)`；配额不足/磁盘空间不足/同键并发/插件 `session`/`no_store` 或响应 `no-store` 时退回 `<data>/spool/` 临时 Spool（仍写临时文件，不承诺零落盘）；切歌/清空队列/插件变更取消下载且取消不报普通播放错误，取消/提交用 Running→Committing 仲裁；RAII 租约与 `AudioEvent::SourceReleased` 保护正在播放/写入的文件；后台恢复扫描校验大小与清理损坏/孤儿/旧版 `<id>.<quality>.<actual>.<nonce>.<suffix>`/`.done` 缓存（跳过 `streams/saf`）；seek 到尚未下载的位置等待顺序下载到达（无 Range 分段请求），V1.1 连续前缀 ETag/Range 续传未实现；队列中在线曲目是本地缓存副本，不持久化、不跨重启续播；远程歌曲不进本地曲库索引，不参与本地搜索/持久歌单。
- **网络与平台**：`host.http` 在 Windows 使用受限 WinHTTP HTTPS，在 Android 使用 JNI `HttpURLConnection`，在 Linux 使用 `rustls`（系统 CA bundle、直连 TCP、HTTP/1.1、支持 `Content-Length`/chunked、不跟随重定向；不支持 `HTTPS_PROXY`/系统 HTTP 代理设置），其他平台仍返回传输不可用；`host.info().features` 在 Windows/Android/Linux 均声明 `http`；`app_https_get`（检查更新）在 Linux 也可用；Linux 传输与流式回调已在 WSL 用 `lilt-lua` 单测/live HTTPS/live Bilibili 验证，**未在 Linux 桌面应用内构建与播放实测**；Android SAF 媒体库的文件夹选择、持久授权、`bern::files::walk` 递归扫描、JSON/JNI 标签读取、播放缓存（`<data>/streams/saf/`）与下载导出（暂存 + `bern::platform::export_path`）只有离线单测（`file://` 替身）与编译校验，**未在 Android 上实跑**；Android `content:` URI 的 `[[app.opens]]` 外部打开未接入；Android 音频输出流断开（AAudio `DeviceNotAvailable`）已实现自动重建与断点续播，但**未在真机实测**。
- **Lua 子集**：不是完整 Lazer：无 ZIP 安装器、socket/WebSocket/timer/player/UI/data 权限、`host.add_setting`、KRC；Luau 与 Lua 5.3 语义不等价；不能承诺直接运行市场完整插件。
- **Lua 调度**：`scan_plugins` 仍在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`（最坏每插件占启动预算），无独立 worker/崩溃隔离；单次 call 有预算与 VM 重建。
- **Android / 真机未验证**：`bern check --target android` 与 Android Rust check 通过、生成清单已无 `MANAGE_EXTERNAL_STORAGE`，但真机/模拟器安装、竖屏 compact 布局、系统返回手势与 SAF 流程未做真机实拍验证；SAF 媒体库的文件夹选择、持久授权、`bern::files::walk` 递归扫描、JSON/JNI 标签读取、播放缓存（`<data>/streams/saf/`）与下载导出（`<data>/downloads` 暂存 + `bern::platform::export_path` 写入 SAF tree）只有离线单测（file:// 替身）与编译校验，**未在 Android 上实跑**；Android `content:` URI 的 `[[app.opens]]` 外部打开未接入；Android 音频输出流在切后台/路由变化/设备断开时由 cpal AAudio 报 `DeviceNotAvailable`，现已自动重建输出流并按播放位置续播但**未真机验证**；Android 在线能力使用 `host.http` JNI 传输与插件网络授权，未真机验证实际登录、在线喜欢同步与显示。
- **歌词视觉状态与滚动跟随（FEAT-029）**：三层视觉权重（当前 1.0 / 上下句 0.75 / 其他 0.42）、当前行 accent 交叉过渡与逐字填充、`scroll_to + anchor: 0.5` 平滑居中、手动滚动暂停及结束 3 秒后自动恢复。目前只有单测、`cargo check`/双端 `bern check`、Windows release 构建与静态预览图 `vibe_images/sulafat-now-playing-lyrics-states-preview.png`（**待用户确认**），**未在运行中的原生窗口/Android 真机实测滚动动画、暂停恢复与布局**。
- **外观与 DPI**：浅色/深色/跟随系统已发布；Bern 0.7.1 无运行时 UI 缩放/字号缩放 API，系统 DPI 自动跟随；搜索框 `TextInput` 仍为 Bern 原生默认小圆角；字体为系统字体。
- **发行**：Windows `setup.exe` 未代码签名，SmartScreen 可能提示；无自动下载安装更新（检查更新只查询 GitHub Releases 并显示提示）；Android 自 v0.3.2 起使用 release 签名，旧 debug 签名包升级需卸载重装。
- **性能与 UI 限制**：首次扫描逐个解析标签，无曲库索引缓存与扫描进度百分比；缩略图 384/768px 持久化缓存可按需清理重建；队列/歌单/音乐库/专辑与艺术家页已分页（50 首歌曲 / 30 张卡片），列表未虚拟化；本地无歌词歌曲查找在线歌词与插件商店未做全量真实联网回归。
- **路径限制**：应用 exe 或生成 CLI 任一位于长中文路径时，都可能出现控制通道 `os error 10013` / 找不到实例；Bern IPC 套接字在 `%TEMP%\bern-<16hex>\` 或 `BERN_IPC_DIR`，路径上限约 100 字节。用户应把便携包放在短 ASCII 路径并保持 `TEMP` 短；打包脚本的冒烟已改为先复制 stage 到短临时目录再运行。

## 6. 构建、运行与调试

### 6.1 环境与一键打包

环境：Rust 1.100.1、Bern 0.7.1 CLI、MSVC 生成工具；工作区工具链在 `.tools/`（未入库），脚本自动优先使用。本地 registry 缓存完整时脚本保持离线（`CARGO_NET_OFFLINE=true`），避免受限 shell 里的 schannel 证书问题。

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\播放器"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

- 脚本默认版本标签 `0.4.1-alpha.5`（应用版本仍从 `lilt/Bern.toml` 读取），依次执行：Rust 单元测试 → `bern check --target windows` → `bern build --target windows --release` → 组装原生便携目录 → 在隔离数据目录运行冒烟测试 → 生成 ZIP 与 `.sha256`。
- 自打包直接调用 `scripts/build-windows-beta.ps1` 并可用 `-Version` 指定标签；原 `package-test.cmd` 与 `scripts/package-windows-test.ps1` 已于 2026-12-27 删除。不传 `-Version` 时使用脚本默认标签，同名发布会被拒绝覆盖。
- 隔离冒烟覆盖：扫描 3 首 WAV 夹具（3 首歌曲 / 1 张专辑）、确认 `backend_revision>0`、播放并确认进度推进、通过原生控件暂停/继续、切到随机播放并确认 `play_mode`/标签、启用/关闭 Lua 并列出示例插件、截取窗口 PNG。**不触网，不需要网易云账号**。
- 冒烟脚本把 stage 复制到短 ASCII 临时目录（如 `%TEMP%\Sulafat-smoke-…`）再用该副本的 `bin\lilt.exe` 启动；这规避长路径 10013/找不到实例，不改变最终 ZIP 内容。
- 已有同名发布时脚本拒绝覆盖；改 `-Version` 或先确认并清理旧产物。**打包冒烟有两个前置条件**：一是 `TEMP`/`TMP` 必须是合法的短 Windows 路径（在 Git Bash 下显式传 `TEMP='C:\Users\houmu\s3' TMP='C:\Users\houmu\s3'`，默认的 `TEMP=/tmp` 会让控制 socket/夹具路径不合法，冒烟读到空状态或连到真实实例）；二是本机不能有运行中的 Sulafat 实例——Bern 单实例互斥锁是全局 `Local\Bern.dev.lilt.player`，已安装版运行时打包副本启动即退出并把激活消息转发给现有实例。
- **脚本含中文字面量，必须保存为 UTF-8 with BOM**（PowerShell 7 的补丁/写文件常会去掉 BOM）；打包与启动路径尽量短（短 ASCII 目录/短 TEMP），Windows 上过长的中文路径会导致 Bern 控制 socket 失败（`os error 10013`）；启动应用用 `UseShellExecute=false`（`ProcessStartInfo`）避免安全警告弹窗阻断自动化。

### 6.1a 跨平台 GitHub Actions 构建（2026-12-25 起）

- 公开仓库：`https://github.com/houmu05/sulafat`。工作流：`.github/workflows/multiplatform-beta.yml`（`workflow_dispatch` 传 `version`，默认 `0.4.1-alpha.5`；或推 `v*` tag 触发）。`release` job 汇总各平台产物生成 `SHA256SUMS.txt` 并创建/更新 GitHub 预发布 `v<version>`。**最新发布 `v0.4.1-alpha.5`（CI run 待补）；上一版 `v0.4.1-alpha.4`（CI run 待补）与 `v0.4.1-alpha.3`（tag 提交 `faadb69`，CI run 52074509809）。** 历史：`v0.4.1-alpha.2`（提交 `a106785`，CI run 52069478075）、`v0.4.1-alpha`、`v0.3.4-rc1`（`720dfa4`，run 51906148680）；更早 2026-12-25 run 51736064361（attempt 2，88a7971）发布 `v0.3.0-beta.4`；同日 `v0.3.0-beta.5` 由 tag 触发 run 51739074573（`82a66cf`）发布，Android APK 缺 `libc++_shared.so`（见下条）；修复后 `v0.3.0-beta.6` 由 workflow_dispatch run 51743443966（`13e1d2d`）发布。
- **Android STL 必须随 APK 打包（`cxx_runtime`）**：`libbern_app.so` 的 DT_NEEDED 含 `libc++_shared.so`（Luau 等 C++ 依赖经 NDK 动态 STL 链接）。Bern 0.7.1 的 `[targets.android] android.cxx_runtime` 默认 `false`，必须在 `lilt/Bern.toml` 保持 `cxx_runtime = true`，Bern 才会从当前 NDK sysroot 复制 `libc++_shared.so` 到 `app/src/main/jniLibs/arm64-v8a/` 并进入 APK。`0.3.0-beta.5` 的 ARM64 APK 只有 `libbern_app.so` 与 `libandroidx.graphics.path.so`，用户启动即 `UnsatisfiedLinkError: dlopen failed: library "libc++_shared.so" not found`（needed by libbern_app.so）。Android CI job 现在会解包 APK，用 NDK 的 `llvm-readelf -d` 读取 `libbern_app.so` 的全部 DT_NEEDED：凡既不在 APK `lib/arm64-v8a/` 也不在 NDK sysroot 的 API-level 平台库目录（`sysroot/usr/lib/aarch64-linux-android/<api>/`）中的依赖即失败；`libc++_shared.so` 属于必须随 APK 打包的非平台库（已用 beta.5 APK 复现该检查会失败）。
- **Bern CLI 与 glue 依赖必须同版本锁定**：CLI 固定 0.7.1，但 GTK glue 的 Cargo.toml 写 `^0.7.1`，未钉住时 Cargo 会解析到 0.7.3。Bern 0.7.2 给 `ButtonProps`/`ContentButtonProps` 增加必填 `window_drag`，与 0.7.1 CLI 生成的 `ui.rs` 不匹配 → 73 个 E0063（仅 GTK；Android 走 Compose）。CI 用 PATH 前置的 cargo wrapper 把 `lilt/target/bern/**` glue Cargo.toml 的 `^0.7.1` / `"0.7.1"` sed 成 `=0.7.1`。**不要改写 `--manifest-path` 里的斜杠**：`9a61947` 的 `M="${M//\//}"` 曾让 `*/target/bern/*` case 不匹配、pin 失效（`bb7d770` 删除后恢复；成功日志可见 `Adding bern-gtk v0.7.1`）。升级 Bern 时必须 CLI、`BERN_VERSION`、glue 依赖一起改。
- **release job 的 gh 需要显式仓库**：脚本 `cd upload` 后没有 `.git`，`gh release ...` 会 `fatal: not a git repository`。现在同时有 job 级 `GH_REPO: ${{ github.repository }}`（提交 7e81410）与 `gh release view/edit/upload/create -R "$REPO"`（88a7971）。
- Windows job 可能在 `cargo test` 首次下载时遇到 runner 的 `static.crates.io` DNS 瞬断（`[6] Could not resolve hostname`，不是代码错误）；`gh run rerun <id> --failed` 重跑即可。
- 工具链：CI 从 `AimesSoft/Bern` release `v0.7.1` 下载预编译 CLI（Windows zip / Linux x86_64 与 aarch64 tar.gz），Rust `1.100.1`（`lilt/rust-toolchain.toml`）。主工作区 `lilt/Cargo.lock` 为 crates.io 标准源；Bern 生成的 glue/tools 工程解析到 0.7.1 的方式：Linux/Android 用 cargo wrapper 重写 glue `Cargo.toml`，Windows 在 `bern check/package` 前把仓库内 `packaging/windows/glue-Cargo.lock` 与 `tools-Cargo.lock`（已全部 `bern* v0.7.1`）复制到 `lilt/target/bern/windows/{glue,tools}/Cargo.lock`。
- 产物：
  - Windows x64：`lilt/Bern.toml` 设置 `[targets.windows] installer = "exe"` 与 `[[app.opens]]`（音频扩展名文件关联），CI 跑 Rust 单元测试（`cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol`）、预置锁定文件、`bern check --target windows`、`bern package --target windows`，产出原生 WinUI 3 单窗口安装器 `Lilt-<appVersion>-windows-x64-setup.exe` 与便携 ZIP（每用户安装到 `%LOCALAPPDATA%\Programs\Lilt`，免管理员，含卸载器、开始菜单入口与 HKCU 文件关联/右键菜单注册；未签名），CI 将随包 CLI `lilt.exe --help`（exit 0、帮助文本 >1000 字节）与 GUI `lilt.exe`（>1 MB）做冒烟后重命名为 `Sulafat-<version>-windows-x64-setup.exe` / `-windows-x64.zip`。MSI 仍是 opt-in（`installer = "msi"`，历史失败见 TODO §D）。
  - Linux `x86_64`（`ubuntu-24.04`）与 `arm64`（`ubuntu-24.04-arm` 原生 ARM runner）：系统依赖 `pkg-config libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev libasound2-dev libdbus-1-dev libgtk-4-media-gstreamer gstreamer1.0-libav gstreamer1.0-plugins-good flatpak flatpak-builder`（GTK 4.14 / libadwaita 1.5；`libsoup-3.0-dev` 是 `bern-gtk` 的 soup3 必需，`libdbus-1-dev` 供 `libdbus-sys`）。`bern package --target linux` 产出 `.tar.gz` 与 `.deb`，CI 解包后跑 `ldd` 校验无 `not found`；随后 `dpkg-deb -x` 解出 `.deb` 为 `deb-root`，用 `flatpak-builder --system` 基于 `packaging/flatpak/dev.lilt.player.yml` 与 GNOME 48/SDK 打 `.flatpak`（快照来源 `deb-root` + 512×512 `packaging/flatpak/dev.lilt.player.png`；deb 自带的 1024×1024 图标被删除，因为 Flatpak 图标上限 512×512 会 `Export failed`），并在沙箱内 `ldd /app/opt/dev.lilt.player/bin/lilt` 后再 `flatpak build-bundle --arch=<x86_64|aarch64> --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo`（x86_64 与 aarch64 各一）。
  - Android：`ubuntu-latest`（x86_64 主机交叉编译 `arm64-v8a`），JDK 21（`actions/setup-java@v5`）、Gradle 9.5.0（`gradle/actions/setup-gradle@v6`，`BERN_GRADLE` 指向 PATH 中的 gradle；Bern 0.7.1 使用 AGP 9.3.3，最低要求 Gradle 9.5.0，生成的 wrapper 9.4.0 会失败）、SDK `platforms;android-37.0`、`build-tools;37.0.0` 与 `ndk;29.0.14206865`（`ANDROID_NDK_HOME`/`ANDROID_NDK_ROOT` 指向 NDK），`bern package --target android` 产出默认 `arm64-v8a` APK（未设 `BERN_ANDROID_KEYSTORE` 时 Bern 自动用 debug key 签名，可侧载不可上架），CI 解包 APK 用 NDK `llvm-readelf -d` 取 `libbern_app.so` 的 DT_NEEDED，逐一校验每个非平台依赖在 APK `lib/arm64-v8a/` 内（平台库看 NDK sysroot 的 API-level 目录），通过后再命名为 `Sulafat-<version>-android-arm64.apk`。
- **Android release 签名（2026-12-25 起，自 v0.3.2 生效）**：Bern 0.7.1 通过环境变量启用正式签名（`bern-backend-compose` 把它们写进 Gradle signingConfig；源码 `project.rs` 读 `BERN_ANDROID_KEYSTORE` / `BERN_ANDROID_KEYSTORE_PASSWORD` / `BERN_ANDROID_KEY_ALIAS` / `BERN_ANDROID_KEY_PASSWORD`，最后一个缺省回退 store 密码；AGP 自动识别 JKS/PKCS12）。密钥库为本机 `C:\Users\houmu\sulafat-keystore\sulafat-release.p12`（OpenSSL 生成的 PKCS12，alias `sulafat-release`，RSA-2048，有效期到 2056-12-17；证书 SHA-256 指纹 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`），**绝不提交进仓库**；密码在同目录 `store-password.txt`/`key-password.txt`。GitHub 仓库 secrets：`ANDROID_KEYSTORE_B64`（base64 后的 p12）、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。Android CI job 新增“Decode release keystore”步骤（secret 缺失时打印提示并回退 debug 签名，便于 fork）；打包后用 build-tools 的 `apksigner verify --print-certs` 比对上述指纹，**指纹不符即失败**。**后果与边界**：`v0.3.1` 及之前全部是 debug 签名，用户升级到首个 release 签名版（v0.3.2）时需最后一次卸载重装；此后同密钥版本可直接覆盖安装。**keystore 或密码丢失 = 永远无法再发可覆盖升级的更新，必须离线备份 `sulafat-keystore/` 目录**（换密钥只能改 `bundle_id` 作为新应用发布）。
- 非 Windows 数据目录：`lilt-backend::data_dir()` 在非 Windows 下新增 `XDG_DATA_HOME` 回退（`$XDG_DATA_HOME/lilt`），其次 `$HOME/.local/share/lilt`，最后才回退相对路径 `.lilt-data`，使 Flatpak 只读 `/app` 环境下持久化可写（Flatpak 内 `XDG_DATA_HOME` 指向 `~/.var/app/dev.lilt.player/data`）。
- 非 Windows 边界不变：`host.http` 仍为 Windows WinHTTP 专属（Linux/Android 在线网易云不可用）；Android 本地外置存储权限/SAF 与真机播放未做完整回归；Windows 二进制仍未签名。

### 6.2 手工调试命令（上下文重启后可直接用）

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\播放器"
$tools = "$root\.tools"
$env:RUSTUP_HOME = "$tools\rustup"; $env:CARGO_HOME = "$tools\cargo"
$env:TEMP = "$tools\tmp"; $env:TMP = "$tools\tmp"
$env:CARGO_NET_OFFLINE = 'true'
$env:PATH = $env:PATH.Replace('"','') + ";$tools\cargo\bin;$tools\bern-cli"
cd "$root\lilt"

cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol
& "$tools\bern-cli\bern.exe" check --target windows
& "$tools\bern-cli\bern.exe" build --target windows --release

# 运行构建产物前：TEMP/TMP 不要指到很长的中文路径，最好把应用与 CLI 复制到短 ASCII 目录
# Bern IPC 套接字位于 %TEMP%\bern-<16hex>\，路径上限约 100 字节。
$env:LILT_DATA_DIR = "$tools\tmp\dev-data"
# 指向自己的本地音乐目录（旧演示库 legacy-desktop/.lilt-demo 已随 legacy-desktop/ 移除）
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

- CLI 细节：内置命令是 `state`、`ui …`、`window …`、`catalog`、`sessions`；协议命令必须带命名空间，如 `lilt play-first`、`lilt go --page Home`、`lilt seek --permille 500`、`lilt create-playlist --name "…"`。`ui inspect` 返回的 `target` 是真实挂载控件的语义标识。`state` 输出为 `{revision, values}`。
- 生成 CLI 位于 `lilt/target/bern/windows/bin/lilt.exe`；打包后还有 `skills/lilt/SKILL.md`（构建产物，不是仓库源码文件）。**应用 exe 和 CLI exe 都要从短 ASCII 目录运行**（例如整个 app 目录 + `bin` 复制到 `%TEMP%\lsf` 与 `%TEMP%\lsbin`）；只要应用或 CLI 任一是长中文路径，都可能导致控制通道 10013/找不到实例。`TEMP/TMP` 也不要超过约 100 字节 socket 路径。
- 控制套接字的完整路径还会追加 `\bern-<16hex>\<14hex>.windows.sock`（50 字节），所以若用 `BERN_IPC_DIR` 或自定义短临时目录，**目录自身必须 ≤50 字节**。实测目录 52 字节时 `Host::Start` 失败并弹出标题为“应用未能启动”的错误框（stderr 只有正常的 `interface: the system XAML in XAML Islands` 行，没有明显控制通道报错）；遇到该弹窗先缩短 `BERN_IPC_DIR`/TEMP，再判断界面代码。CLI 必须使用与应用相同的 `BERN_IPC_DIR`（或相同短 TEMP）才能发现实例；本次 50 字节目录可正常连接。
- 源码宿主上 `cargo test --locked --offline -p …` 可用（本地 registry 缓存完整时）；`cargo fmt --all`。
- 测试夹具/演示库：旧演示库 `legacy-desktop/.lilt-demo/library` 已随 `legacy-desktop/` 于 2026-12-27 移除，演示请自备本地曲库；打包冒烟自建 3 首 WAV 夹具，不触碰个人曲库/个人状态目录。

### 6.3 当前发行产物（v0.4.1-alpha.5）

- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.5>（prerelease，CI 构建产物；结果待补）；验收记录与各文件大小见 `docs/BETA-RELEASE.md`。
- 资产：Windows x64 `setup.exe`（每用户安装到 `%LOCALAPPDATA%\Programs\Lilt`，免管理员，未签名）与便携 `zip`；Linux x86_64/arm64 的 `.deb` / `.flatpak` / `.tar.gz`；Android arm64 `.apk`（v0.3.2 起 release 签名）；每个文件附 `.sha256` 与汇总 `SHA256SUMS.txt`。
- 使用方式：Windows 可运行 setup 或完整解压 ZIP（不要只在压缩包内运行）后启动 `lilt.exe`；默认扫描当前用户“音乐”文件夹，可在「设置 → 存储」指定其他文件夹并重新扫描；数据目录与环境变量见 §3.6，包内另有 `使用说明.txt`。
- Windows 文件关联：`setup.exe` 安装到 `%LOCALAPPDATA%\Programs\Lilt` 并注册 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.lilt.player` 卸载项；`[[app.opens]]` 的关联（`.flac` 等音频与“用 Sulafat 打开”右键项）由安装器写入 HKCU（Visual Studio 的 `registeredApplications`/`OpenWithProgids`/`Capabilities\FileAssociations` 等），**便携 ZIP 不会注册**；旧版本（0.4.1-alpha.2 及更早）安装包不含 opens 声明，需安装新版本才会出现在“打开方式”。
- 本地 `artifacts/release/` 只是临时暂存目录（未入库、已在 `.gitignore`），2026-12-27 已清理遗留空目录；不要把本地暂存当发行源，发行以 GitHub Release 与 CI 产物为准。

## 7. 测试与验证口径

- 单元测试基线（2026-12-27 FEAT-029 后）：`cargo test --locked --offline --workspace` 当前工作树 **127 passed / 4 ignored**（backend 62、core 4、domain 4、audio 5、lua 52 + 2 ignored（`live_https_permission_smoke`/`live_https_stream_sink_smoke`）、live_netease 1 ignored、live_bilibili 1 ignored；含同工作区并发未提交的在线边下边播/Linux HTTPS/每日推荐改动；本轮新增 `lyric_tiers_and_manual_scroll_follow_pause_resume`；历史计数：FEAT-027/028/031 116 passed / 4 ignored（含 `linux_body_readers_decode_chunked_and_length_limited_bodies`、`growing_source_waits_for_more_bytes_then_reports_eof_or_failure`、`online_start_buffer_targets_ten_seconds_with_fallbacks_and_clamps`、`cached_online_stream_requires_matching_quality_and_done_marker`；WSL Linux `lilt-lua --lib` 52 passed / 2 ignored，`live_bilibili` 1 passed）、FIX-029/FIX-030/FEAT-026 115 passed / 3 ignored、FEAT-024/FIX-027 109 passed / 3 ignored、FEAT-022 108 passed / 3 ignored、FEAT-022 前 108 passed / 2 ignored、FEAT-021 后 107、FEAT-019 后 107、FEAT-018 后 106、FEAT-017 后 105、FEAT-016 后 102、v0.4.1-alpha.3 100、v0.4.1-alpha.2 100、v0.4.1-alpha 99、v0.3.4-rc1 92、响应式轮 72、插件轮 70、竖屏轮 64、beta.3 60）。`cargo deny check` 本轮全通过：`advisories ok, bans ok, licenses ok, sources ok`；`lilt/deny.toml` 的 `[advisories] ignore` 精确记录 `RUSTSEC-2026-0543`（chrono 0.4.46 unmaintained）与 `RUSTSEC-2026-0724`（zbus 5.19.0，Bern 0.7.1 要求 `^5`，修复需 6.x）两条上游既有公告及原因。另已执行并全部通过 `cargo fmt --check`、`cargo fmt --all --check`、`cargo clippy -- -D warnings`、`cargo deny check`。
- Bern 构建基线：`bern check --target windows` 与 `--target android` 均为 **49 components / 3 windows**（FEAT-030 移除 `recommended_album_card` 后；FEAT-023 后为 50；FEAT-020 后至 FEAT-023 前为 48；Android 仍为 3 个窗口声明编译）；`cargo fmt --all --check` 通过；`bern build --target windows --release` 通过（FEAT-018/019 时为 44 components / 3 windows，FEAT-017 前为 42 components / 1 window，v0.3.4-rc1 时为 31 components / 1 window）。**FEAT-016 仅验证到单测、`cargo fmt`、双端 `bern check` 与 release 构建，未原生安装/点击“打开方式”；FEAT-017 Android SAF 仅验证到 `file://` 替身单测、Android Rust check 与 `bern check --target android`，未在 Android 真机/模拟器运行；FEAT-018/019/020 无声卡/真实托盘鼠标点击验证（CLI 模拟窗口开/关/窗口控制）。**
- 真实插件 live 测试：`LILT_NETEASE_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_netease -- --ignored --nocapture`；哔哩哔哩插件：`LILT_BILIBILI_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`；网络/Schannel 需要正常权限的进程（受限 DSH 沙箱里可能因 Schannel 无凭证失败）。测试**不得打印 Cookie、完整签名 URL 或请求头**；不要用截图/日志检查剪贴板或输入框凭据；**不要读取 Lazer 的 `lua_plugin_data`**。
- 完成口径：没有原生构建、真实控件/UIA 操作、包体/内存实测，不写“已完成”。界面截图：真实原生截图在 `artifacts/native-beta*/`，打包冒烟截图在 `artifacts/release/smoke-<version>.png`；冒烟与测试使用独立临时数据目录和短 ASCII 路径，不触碰用户个人曲库/个人数据。
- 许可证核验（2026-12-25 采用 GPL-3.0-only，同日经用户决定改为 **GPL-3.0-or-later**）：`LICENSE` 为 GPLv3 官方文本（35,149 字节，SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`，LF；only/or-later 共用同一文本，未改动）；`cargo metadata --locked --offline --no-deps` 中 7 个 workspace 包许可字段均为 `GPL-3.0-or-later`；`scripts/build-windows-beta.ps1` PowerShell 语法解析通过且保持 UTF-8 BOM + 398 CRLF；重新运行 `cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` 为 62 passed / 2 ignored live，`cargo fmt --all --check` 与 `bern check --target windows` 通过。另在系统临时目录以 `-Version 0.3.0-gplcheck -SkipTests` 实跑完整打包和隔离冒烟通过，确认 stage 根 `LICENSE`、`BUILD-INFO.license`、使用说明和 7 行自有包 GPL 元数据；临时包已清理，`artifacts/release` 未写入新包。v0.3.2-beta.1 及后续发行包已带 GPL-3.0-or-later；v0.3.1 及更早的发行 ZIP 仍是许可声明更新前的产物。
- 历史版本记录：`docs/BETA-RELEASE-0.3.4-rc1.md`、`docs/BETA-RELEASE-0.3.2-beta.2.md`、`docs/BETA-RELEASE-0.3.2-beta.1.md`、`docs/BETA-RELEASE-0.3.1.md`、`docs/BETA-RELEASE-0.3.0-beta.3.md`、`docs/BETA-RELEASE-0.3.0-beta.2.md`、`docs/BETA-RELEASE-0.3.0-beta.1.md`、`docs/BETA-RELEASE-0.2.0-beta.1.md` 是各自时点的记录，其中的“未实现/未联网/测试数量”等不代表当前版本；不要把旧版边界抄回 README 或当作当前事实。

## 8. 上下文重启后的第一件事（原 TODO §2）

1. 先读本文件（`AGENTS.md`）、[`TODO.md`](TODO.md)、当前 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；需要时再读 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)、[`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)、[`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)、[`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。`README.md` 是人类向概览，不用来找工程细节。
2. 在 `lilt/` 设置 `.tools` 工具链环境（见 §6.2），先跑测试：`cargo test --locked --offline --workspace`（当前基线 **151 passed / 4 ignored**，见 §7），再 `bern check --target windows` / `--target android`（当前均 **49 components / 3 windows**）和 `bern build --target windows --release`。真实插件 live 测试按 §7。`scripts/build-windows-beta.ps1` 默认版本标签 `0.4.1-alpha.5`，同名发布会拒绝覆盖；重建改 `-Version` 或先确认并清理旧产物。**脚本含中文字面量，必须保持 UTF-8 with BOM**。
3. 开发调试：按 §6.2 设置环境变量；运行产物 `lilt/target/bern/windows/Lilt/lilt.exe`，CLI `.../bin/lilt.exe`；应用和 CLI 都从短 ASCII 目录运行，启动用 `UseShellExecute=false`；TEMP/TMP 也不要太长。打包脚本会先把 stage 复制到短目录再冒烟。
4. 旧 `legacy-desktop/` 已于 2026-12-27 移除；不要把它重新接回构建或交付；不要删除 `.tools/` 工具链（未入库但本工作区构建依赖它）。
5. **重启 context 后的下一步**：源码主线仍是 `lilt/` Rust + Bern 原生单二进制、无 WebView/Chromium/Node；不把 Lua 子集称为“完整 Lazer 兼容”，闭源插件源码严禁打进包。当前待办见 [`TODO.md`](TODO.md)：等待用户决定外观 DPI 与播放引擎方向；补 Android 真机验证；有真实账号时验收登录态、VIP/SVIP 音质与更多联网插件操作。

## 9. 文档与历史归档索引

- [`TODO.md`](TODO.md)：任务清单、已完成验证记录、下一优先事项与已确认产品边界；重启指引见本文件 §8。
- [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)：当前 `v0.4.1-alpha.5` 多平台发布的变更、CI/产物、已知限制。
- [`docs/BETA-RELEASE-0.4.1-alpha.4.md`](docs/BETA-RELEASE-0.4.1-alpha.4.md)：上一版多平台测试版验证记录。
- [`docs/BETA-RELEASE-0.4.1-alpha.3.md`](docs/BETA-RELEASE-0.4.1-alpha.3.md)：在线歌词富文本解析与网易云 VIP 判定修复记录。
- [`docs/BETA-RELEASE-0.4.1-alpha.2.md`](docs/BETA-RELEASE-0.4.1-alpha.2.md)：正在播放页、Android 紧凑布局、系统媒体控件与打包冒烟修复记录。
- [`docs/BETA-RELEASE-0.4.1-alpha.md`](docs/BETA-RELEASE-0.4.1-alpha.md)：Lua 插件二维码登录与平台登录方式接口化记录。
- [`docs/BETA-RELEASE-0.3.4-rc1.md`](docs/BETA-RELEASE-0.3.4-rc1.md)：大曲库性能、分页与插件卸载记录。
- [`docs/BETA-RELEASE-0.3.2-beta.2.md`](docs/BETA-RELEASE-0.3.2-beta.2.md)：响应式布局、曲目交互、歌词跟随与文案清理记录。
- [`docs/BETA-RELEASE-0.3.2-beta.1.md`](docs/BETA-RELEASE-0.3.2-beta.1.md)：插件管理与首次网络授权记录。
- [`docs/BETA-RELEASE-0.3.1.md`](docs/BETA-RELEASE-0.3.1.md)：竖屏布局、检查更新与插件迁出记录。
- [`docs/BETA-RELEASE-0.3.0-beta.3.md`](docs/BETA-RELEASE-0.3.0-beta.3.md)：网易云接入与受限 HTTPS 记录。
- [`docs/BETA-RELEASE-0.3.0-beta.2.md`](docs/BETA-RELEASE-0.3.0-beta.2.md)：播放模式图标与圆角按钮修复记录。
- [`docs/BETA-RELEASE-0.3.0-beta.1.md`](docs/BETA-RELEASE-0.3.0-beta.1.md)：共享后端与离线 Lua 子集记录。
- [`docs/BETA-RELEASE-0.2.0-beta.1.md`](docs/BETA-RELEASE-0.2.0-beta.1.md)：首个原生测试版记录。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：回到 Rust + Bern 原生单二进制的架构纠正记录与共享后端设计；§6 之后的状态以本文件为准。
- [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)：Lazer Lua API v1 取证、差距与当前子集边界。
- [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)：颜色、圆角层级、字阶、布局、交互原则与路线图。
- [`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)：网易云插件来源/授权、安装、host 依赖、界面/播放接入与安全边界。
- `legacy-desktop/`（旧 Node + Edge/Chrome 预览及其文档）已于 2026-12-27 移除，不再属于工作区；需要时从 git 历史（`v0.3.4-rc1` 及更早提交）查阅。
- 原 README 中的“页面与功能”“快速开始（发行包）”“仓库结构”“历史与归档”中的工程信息已迁入本文件 §3–§6、§9；用户向的项目介绍与稳定特点保留在 [`README.md`](README.md)。测试版特有的环境与导入前提（例如网易云插件须从本机 Lazer 副本导入）只写在本文件 §3.4、[`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md) 与 `docs/BETA-RELEASE.md`，不写回 README。发行包内的人类使用说明是 `使用说明.txt`。
- Repo Wiki 生成计划：[`.qoder/repowiki/wiki_plan.yaml`](.qoder/repowiki/wiki_plan.yaml) 已于 2026-12-27 同步到当前基线（42 组件、102 测试、Windows `setup.exe` 与 `[[app.opens]]`、外部 clean-room 插件）；本地尚未生成可列出的 Repo Wiki 页面（`list_wiki` 返回 `wiki_not_generated`，旧 `wiki.v1.db` 停在 2026-12-25），需在 Qoder 知识中心重新生成 Repo Wiki 后页面才会刷新。
