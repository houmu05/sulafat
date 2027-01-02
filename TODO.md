# Sulafat / 天琴 — 原生主线 TODO

> 主线：`lilt/`（Rust + Bern 0.7.4，Windows x64 / Linux / Android 原生应用）。
> 旧 Node + Edge/Chrome 预览（`legacy-desktop/`）已移除，不再扩展或交付。图例：`[x]` 已实测；`[~]` 部分实现或缺验证；`[ ]` 未做。
> 当前版本验收见 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；工程实现、边界与测试基线在 [`AGENTS.md`](AGENTS.md)；更早的逐轮记录与历史任务清单归档在 [`docs/HISTORY.md`](docs/HISTORY.md)（不默认加载）。`README.md` 只保留给人类看的项目介绍与特点。

+## 2027-01-02 发布 v0.4.3-alpha.2（发布准备）

- [~] **发布 `v0.4.3-alpha.2`**：按「新功能 → alpha、修 bug → beta」规则，仍处于 `0.4.3` 新功能周期；自上一发行标签 `v0.4.3-alpha.1` 后新增 `FEAT-068`/`FEAT-069`/`FEAT-070`，同一周期递增 `alpha.2`；`lilt/Bern.toml`、GitHub Actions 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.3-alpha.2`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述只保留「功能更新」「Bug 修复」两个板块，内容按 `v0.4.3-alpha.1` 起的 `FEAT-068`–`FEAT-070`、`FIX-109`–`FIX-115` 汇总；发布页插件说明移除闭源 `lazer.netease` 相关表述；Android versionCode 403102，高于 `v0.4.3-alpha.1` 的 403101。验证：功能轮次已通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **301 passed / 6 ignored**、`cargo deny --offline check`（仅上游 `duplicate` 告警）；发布准备仅改版本/CI/发布说明/文档，未重跑本地打包、`bern check`、Android `cargo check`、原生或真机测试，CI 产物待 tag 推送后构建。


## 2027-01-02 封面/在线歌词缓存治理（P0、P1a、P1b、P2 已完成待验证；P3 待做）

- [~] **[FIX-112] P0 缓存物理隔离**：`covers/`（原图与缩略图）和 `lyrics/online_local_*.json` 原仍在数据目录，MIUI 备份会打包；新增 `covers_root()`/`lyrics_cache_root()`，全部封面读写、缩略图根、在线歌词匹配缓存改走 `cache_root()`；启动 `migrate_legacy_cache_dirs` 清理旧 `<data>/streams`、`spool`、`covers`、`lyrics`（均为可再生成缓存，不迁移旧文件；内嵌封面由扫描重建、在线封面/歌词联网重新拉取）。验证：`cover_and_online_lyric_caches_use_the_cache_root`、`legacy_cache_dirs_are_removed_when_cache_moves` 单测；离线 workspace **284 passed / 6 ignored**（backend 196 + 2 ignored）、fmt/clippy/deny、`bern check --target windows/android` 通过；**未原生/真机验证 cacheDir 写入、系统清缓存后的重扫重拉与备份体积**。
- [~] **[FIX-113] P1a 内嵌封面孤儿回收**：`covers/` 无前缀 `<hash>.<ext>` 是本地音频第一张内嵌封面的副本，`cache_cover` 在扫描时写入；删除歌曲/重扫换图/移除外嵌封面都不会清理旧文件（`delete_track_file` 不删封面，`apply_scan` 直接替换 library，生产代码没有删除 covers 的运行路径）。方案：在完整成功的扫描后用新 `self.library`（必须包含 `apply_scan` 合入的 `opened_tracks`）收集 live cover 集合，只回收无前缀的 hex 文件；**先把 scanner 的“完整成功”状态做出来**（当前 `scan_folder` 把 `WalkDir` 错误 `continue` 忽略，`Ok(Vec)` 不能证明完整，空目录/部分不可读会误删），扫描失败/取消/不完整不得执行；异步 UI 读取需 lease 或延迟保护；若要 7 天保留期，必须记录首次发现孤儿的时间（当前 mtime 是创建时间，`write_file_atomic` 已存在时不会更新，不能直接用 mtime 当孤儿年龄）。验收：同图多曲共享只删最后无引用；换图/移除内嵌图后旧 hash 被回收；部分扫描不回收；在线前缀文件绝不被误删；本项完成前不要淘汰仍被引用的内嵌封面（等 P3）。**已实现（2027-01-02）**：扫描结果改为 `ScanOutcome { tracks, complete }`，本地 `WalkDir`/元数据读取错误、音频 worker 异常、0 首结果（空目录/根不存在）及 SAF 失败均不视为完整；仅完整扫在 `apply_scan` 合入 `opened_tracks` 并重建视图后执行回收；`cover_cache::plan_embedded_orphans` 只扫描无前缀 16/64 位 hex 封面，live 集合来自最终 `library`，孤儿首次发现时间写入 `covers/cover-orphans.json` 帐本，默认保留 7 天（`EMBEDDED_ORPHAN_GRACE_SECS`，测试可设 0）后再删除并同步清理其派生缩略图；在线前缀与非 hex 文件绝不触碰。验证：`embedded_orphans_use_first_seen_ledger_and_never_touch_online_files`、`complete_scans_reclaim_orphaned_embedded_covers_and_incomplete_ones_do_not`、`empty_or_missing_folders_do_not_report_a_complete_scan` 通过；**未原生/真机实测**。
- [~] **[FIX-114] P1b 在线原图 LRU**：`online_<id>.jpg`、`online_local_*`、`online_album_*`、`artist_online_*` 目前只增不减、无上限。需要给在线原图单独建立 LRU/预算（与 `covers/thumbs` 的 LRU 独立），并在 miss 时能重新下载。**前置问题**：原图现在通过 `MediaSource::file` 发给 UI，后端看不到引擎何时读图，没有访问时间；要把原图纳入 served URL/访问记录，或在构建快照时记使用；现有 `online_album`/`artist_online`/`online_local` 没有通用的“缺失自动重拉”路径（`online_album_card` 只检查缓存路径），需补重新下载/失效内存 `cover_path`；删除时同步失效内存引用。默认值和是否新增设置项待定（遵守“不要过多设置项”，可先定内部预算）。验收：超限按最后使用淘汰且当前视图/播放封面不被误删；缺失后重新访问触发重新下载；离线时优雅降级。**已实现（2027-01-02）**：`cover_cache::OnlineCovers` 为 `online_*`/`artist_online_*` 在线原图维护独立预算（默认 128 MiB，`LILT_ONLINE_COVER_CACHE_LIMIT_MB` 可覆盖，3/4 触发、5/8 目标），按最后访问时间淘汰并始终保留最近使用文件；当前播放/详情/艺术家页封面作为 protected 跳过，淘汰时同步移除派生缩略图；`cover_media_source`/`cover_full_source` 在快照构建时记录访问时间，`wake` 中每 5 秒最多维护一次；失效内存引用统一清理（本地曲目 `online_cover`、在线专辑 `cover_path`、在线曲目 `online_track_cache.cover_path` 等），当前在线曲目/在线专辑/艺术家头像与专辑封面缺失时按 60 秒冷却重新下载（新增 `PlayCover`/`ArtistAvatar` 事件与后台线程），离线下载失败静默降级为无封面。验证：`cover_cache` 的 LRU/protected/缩略图清理/索引单测，及 `missing_online_cover_refs_are_cleared_and_existing_ones_survive`、`missing_online_album_cover_triggers_one_retry_attempt_and_degrades_offline` 通过；**未构建原生应用，未在真实在线源/Android/Linux 实测重新下载与离线降级**。
- [~] **[FIX-115]/[FEAT-070] P2 缓存元数据索引与哈希迁移**：当前封面相关 `DefaultHasher` 用在 `cache_cover`（内嵌图片内容哈希）、`local_media_cache_key`（`online_local` 键）、`artist_avatar_cache_key`（`artist_online` 键）、`artist_album_cover_key`（`online_album` 键）；Rust 官方不保证 `DefaultHasher` 跨版本稳定，升级工具链会使这些缓存整体改名成孤儿，且 64 位哈希较弱。方案：改用 **SHA-256**（项目已直接依赖 `sha2`，`Cargo.lock` 没有 BLAKE3，不必引入新依赖）；迁移后旧 16 位 hex 文件由孤儿回收/在线 LRU 清理；给 `write_file_atomic`/`cache_cover` 增加已存在路径的内容/大小校验，避免损坏缓存被永久复用。元数据索引按需记录 key、路径、大小、最后访问时间、清理状态，作为 P1b 与缩略图 LRU 的统一基础（不必先做完整引用数据库）。验收：同一输入跨版本键稳定；损坏文件被重建；旧缓存清理不误删新引用。**已实现（2027-01-02）**：`cache_cover` 改用内容 SHA-256（64 位 hex），`local_media_cache_key`/`artist_avatar_cache_key`/`artist_album_cover_key` 改为长度前缀 SHA-256；`write_file_atomic`/`save_cover_file`/`cache_cover` 对已存在文件校验大小与字节，损坏或不一致时原子重写；`covers/cover-index.json` 按需记录在线原图的 `key`/`path`/`size`/`last_access`/`state`（`present`/`evicted`），启动时清理旧 16 位 hex 在线封面与 `online_local_<16hex>.json` 歌词缓存（新 64 hex 与内嵌文件不动）。验证：`cover_and_online_cache_keys_use_stable_sha256`、`corrupt_cover_cache_files_are_rebuilt_instead_of_reused`、`index_tracks_key_path_size_access_and_cleanup_state`、`legacy_sixteen_hex_online_keys_are_purged_but_new_keys_and_embedded_stay` 通过；**未原生/真机实测**。
本轮整体验证：离线 `cargo test --locked --offline --workspace` **301 passed / 6 ignored**（backend 213 + 2 ignored）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）通过；未构建/启动原生应用，未在 Windows/Linux/Android 实机验证。
- [ ] **P3 内嵌封面按需重新提取**：当前 `IndexedTrack.cover` 是 `PathBuf`，只有扫描时调用 `cache_cover`，缓存缺失时无法从音频标签重新提取，因此不能对仍被引用的内嵌封面做硬容量淘汰。后续将其改为可重新解析的 `CoverKey`/按需从音频提取，才可让内嵌封面进入真正容量管理。**现在不做**；先完成 P1a/P1b/P2，P3 是更深层架构改动，且不影响当前孤儿回收/在线 LRU。

## 2027-01-02 喜欢同步去重（单测与静态检查通过，未原生/真机实测）

- [~] **[FIX-111] 在线已喜欢时本地补红心只建立关联、不再写在线**：本地没有红心但在线已喜欢/收藏时，点本地红心会重复写在线（网易云重复 `like=true` 刷新“最近喜欢”排序；B 站重复 `add_media_ids` 重新进默认收藏夹），取消喜欢也可能重复写 → 宿主本地已有在线喜欢记录时直接建立 `local_online_links`、沿用原在线收藏时间并跳过写入；状态未知时先调用新增可选插件操作 `favoriteState`（网易云查喜欢 ID 集合，B 站查默认收藏夹 `resource/ids`），已在目标状态则只补关联/清理镜像；查询失败不猜测、不写在线，旧插件未声明能力则回退原行为；`setFavorite` 在两个插件中也改为幂等（状态一致时直接成功、不发写请求）；插件版本网易云 0.2.3、B 站 0.1.3；`docs/LAZER-LUA-REFERENCE.md` 与 `docs/PLUGINS-NETEASE.md` 记录扩展能力。验证：新增 `favorite_state_skips_writes_when_online_already_matches`、`local_favorite_sync_checks_online_state_after_search`、`local_favorite_links_known_online_like_without_syncing` 三个后端单测；在仅含本次改动的干净 worktree 中离线 `cargo test --locked --offline --workspace` **268 passed / 6 ignored**（backend 180 + 2 ignored）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）通过；临时加载两个真实插件验证 `describe` 声明 `favoriteState`、未登录调用返回 401（临时测试已删除）；**未用真实账号联网验证喜欢/取消写入与排序，未构建/启动原生应用，未 Android/Linux 实机验证**。

## 2027-01-02 缩略图缓存参数细化、内存层与容量设置（单测/静态检查通过；UI 预览待确认；未原生/真机实测）

- [~] **[FEAT-068] 缩略图内存缓存**：新增 16 MiB 内存 LRU（编码 PNG 字节，超限淘汰到 8 MiB 低水位；刚插入/使用的条目不淘汰），生成时写入、`bern::files::serve` 注册 `lilt-thumb:` scheme 供 `Image` 内存解码，首次读盘后回填内存；缩略图 `MediaSource` 改走 served URL，原图仍为 file URL；磁盘淘汰时同步移除内存条目。验证：`memory_cache_evicts_lru_entries_down_to_low_water`、`memory_cache_never_evicts_the_entry_just_inserted`、`memory_cache_ignores_empty_and_oversized_entries`、`served_urls_round_trip_only_for_thumbnail_paths`、`served_bytes_use_memory_after_the_first_disk_read` 通过；未原生验证 WinUI/Linux/Android served 显示。
- [~] **[FEAT-069] 单一可调缩略图缓存容量**：设置→存储新增“封面缩略图缓存 / 缩略图缓存上限”Picker（32/64/128/256 MB，默认 64 MB），只增加这一项设置；`Persist.thumb_cache_limit_mb`、`Snapshot.thumb_cache_limit`、`set_thumb_cache_limit` 贯通 protocol/core/backend/UI，切换后后台清理；`LILT_THUMB_CACHE_LIMIT_MB` 仍可覆盖。验证：`thumbnail_cache_limit_presets_round_trip_and_persist` 通过、`bern check --target windows/android` 通过；静态预览 `vibe_images/sulafat-storage-thumbnail-cache-preview.png` **待用户确认**，未构建原生应用/未实机点击。
- [~] **[FIX-110] 磁盘 LRU 触发/目标与解码并发**：磁盘容量 64 MB 时改为 48 MB 触发、40 MB 目标（3/4 与 5/8 随容量缩放）；解码 worker 从固定 2 个改为按 `available_parallelism()` 取 2～4 个；单测覆盖触发前后行为与最新文件保护。

本轮整体验证：离线 `cargo test --locked --offline --workspace` **283 passed / 6 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows/android`（56 components / 3 windows）通过；未构建原生应用，未在 Android/Linux 真机验证，UI 预览待确认。

## 2027-01-02 缩略图缓存 LRU 清理（单测与静态检查通过，未原生/真机实测）

- [~] **[FIX-109] 缩略图缓存 LRU**：生成的 384/768 缩略图只增不减（真机 MIUI 备份中 `covers/thumbs` 39.1 MB / 78 个，`covers/` 共 156.8 MB） → 新增 `lilt/lilt-backend/src/thumb_cache.rs`：默认总上限 64 MiB（`LILT_THUMB_CACHE_LIMIT_MB` 覆盖），生成新缩略图与启动（后台线程）按 mtime 淘汰最旧文件到上限的 90%；`display_cover`/`small_cover_for_original`/`ThumbPlan::add_track` 经 `serve` 刷新 mtime（60 秒内不重复写），`serve` 读锁、`trim` 写锁，始终保留最新一个；只处理 `covers/thumbs/**/*.png`，原图不动。验证：新增 7 个单测（跨层淘汰到 90%、serve 刷新 mtime、60 秒节流、保留最新、缺失/空目录、服务缺失返回 None、服务与调度刷新时间）；离线 workspace **272 passed / 6 ignored**、fmt/clippy/deny 通过；未构建原生应用、未 Android/Linux 真机验证，原图 `covers/` 与歌词缓存仍无上限。

## 2027-01-02 发布 v0.4.3-alpha.1（发布准备）

- [~] **发布 `v0.4.3-alpha.1`**：按「新功能 → alpha、修 bug → beta」规则，从 `v0.4.2-beta3` 的新功能周期迭代到 `0.4.3-alpha.1`；`lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.3-alpha.1`，刷新 `docs/BETA-RELEASE.md`；CI 变更内容按自 `v0.4.2-beta3` 起的 `FEAT-061`–`FEAT-067` 与 `FIX-091`–`FIX-108` 汇总，发行标签描述只含「功能更新」「Bug 修复」；tag 使用 `v0.4.3-alpha.1`，Android versionCode 403101。验证：发布准备重跑 fmt/clippy/离线测试 **265 passed / 6 ignored**/deny、双端 `bern check`、Android `cargo check` 均通过；仅改版本/文档/打包默认值，未重跑本地打包与原生/真机测试，CI 产物待 tag 推送后构建。

## 2027-01-02 远程歌单按来源收起（已确认并提交，未原生实测）

- [~] **[FEAT-067] 远程歌单平台分组收起**：歌单页每个平台（Lua 网关）的远程歌单全部展开，平台多时需滑到最底才能看到下一个平台 → `RemotePlaylistSourceRow.collapsed` + `Persist.collapsed_remote_playlist_sources`（按 `remote_playlist_source_id` 逐来源保存，默认展开，刷新/同步/重启保留）；新增命令 `toggle_remote_playlist_source(id)`（protocol/core/backend），未知来源报错、空来源不切换；`lilt-ui` 平台卡片头部整行可点，桌面显示「收起/展开」+上/下箭头，compact 仅箭头并保留完整无障碍标签；收起后隐藏歌单列表但保留平台名、数量与同步状态；Windows/Linux/Android 共用同一 UI 与状态。验证：新增 `remote_playlist_source_collapse_is_per_source_and_persisted`（逐来源隔离、刷新不重置、state.json 往返、再点恢复、未知 ID 报错）；离线 `cargo test --locked --offline --workspace` **265 passed / 6 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）、双端 `bern check`（56 components / 3 windows）、Android Rust `cargo check` 通过；预览 `vibe_images/sulafat-remote-playlists-collapse-expanded-preview.png`、`vibe_images/sulafat-remote-playlists-collapse-collapsed-preview.png`、`vibe_images/sulafat-remote-playlists-collapse-compact-preview.png` **为静态模拟渲染图（桌面以上一版已确认的远程歌单预览为底重绘；移动端沿用真实 Android 截图的系统栏、迷你播放器与底部导航素材，重绘 compact 歌单页），用户已确认**；代码已随 2027-01-02 提交并入（预览文件在忽略目录、不进入版本库），未原生实测。

## 2027-01-02 在线查找第一批正确性修复（单测通过，未原生实测）

- [~] **[FIX-097] 本地封面/歌词/翻译补全按未满足需求回退**：只缺封面时首个网关后即停止、封面+歌词时拿到歌词即停止，后续网关重复请求已满足封面，且候选源会被错误排除 → worker 逐网关继续直到全部需求满足，后续网关只请求未满足且自身能提供的项；候选源按封面搜索/歌词能力分别判定，纯音乐与翻译结果分别视为完成。验证：新增 `local_media_gateway_fit_keeps_cover_only_sources_when_lyrics_are_also_missing`、`local_media_cover_only_lookup_tries_later_gateways`、`local_media_cover_lookup_continues_after_lyrics_are_found`；本轮 workspace **240 passed / 6 ignored**、fmt/clippy/deny 通过；未用真实插件/原生应用复测。
- [~] **[FIX-098] 艺术家歌曲失败不再跳过专辑**：`artistSongs` 失败即跳过同一网关 `artistAlbums` → 歌曲与专辑独立尝试，歌曲失败仍拉取专辑并保留已取得分页。验证：新增 `artist_online_worker_keeps_albums_when_song_pages_fail`，随本轮测试通过；未连接真实网关。
- [~] **[FIX-099] 艺术家/在线专辑失败后可显式重试**：失败后 requested 标记仍保留，重新进入同页直接返回 → 新增失败标记，仅在显式 `open_artist`/`open_album` 时清空一次以重查，普通重建不自动重试，成功清除标记。验证：新增 `failed_artist_and_album_lookups_retry_when_explicitly_reopened`；未原生实测点击重试。
- [~] **[FIX-100] 拆分搜索与在线播放状态**：`online_status` 同时承载搜索与播放、互相覆盖 → 协议与后端拆分为 `online_search_status`/`online_play_status`，搜索页与账户页显示搜索状态，诊断分别输出两字段。验证：新增 `online_search_and_play_status_stay_independent`、fmt/clippy/workspace 测试通过；未原生界面实测。
- [~] **[FIX-101] 在线查找终态与 busy 清理**：worker panic、本地补全线程启动失败、插件重载或关闭 Lua 时可能缺少终态或残留 `lyrics_lookup_busy` → 搜索/艺术家/在线专辑/本地补全/在线播放用 `catch_worker_panic` 回传失败（播放区分两阶段）；线程启动失败不置 busy；重载与关闭 Lua 清理 busy 并写说明。验证：新增 `worker_panics_become_failed_results`、`lyrics_lookup_invalidation_clears_busy_once`；未原生注入异常实测。

## 2027-01-02 在线查找第二、三批（单测与静态检查通过，随 2027-01-02 提交并入，未原生实测）

### 第二批：宿主并发与生命周期

- [~] **[FIX-102] 插件存储并发安全（P1）**：每个后台 worker 新建 `PluginRuntime`，分别加载 `storage.json` 快照；`host.rs` 写入使用固定临时文件 `storage.json.tmp` 且无跨 runtime 锁，存在丢失更新、临时文件冲突以及 Cookie/令牌在 VM 间不可见的风险 → lilt-lua 新增进程内共享存储注册表（按规范化 data_dir 以 `Weak` 缓存 `Arc<Mutex<SharedStorage>>`，同目录多个 VM 共享状态与锁）；读/keys/写/清空在共享锁内重读磁盘（外部修改可见）、仅合并本次 key、校验 1 MiB 上限，用唯一临时文件（pid+原子计数+随机 hex、`create_new`）写入/sync/rename 并清理自己的临时文件；损坏文件仍报 Storage 且不被覆盖；`data_dir=None` 保持每 runtime 独立内存。验证：`concurrent_vms_writing_different_keys_keep_every_update_without_temp_residue`（两线程各 25 key 全部保留、仅剩 storage.json、新 VM 读到全部）、`a_new_vm_and_existing_vms_see_the_latest_login_token_and_merge_external_writes`（新 VM 读到最新登录值、已存在 VM 看到后续写入并合并外部写）、`storage_without_permission_never_reads_or_writes_the_shared_file`、`corrupt_storage_file_is_a_storage_error_and_is_not_overwritten_by_a_write`；lilt-lua **72 passed / 4 ignored**、workspace **264 passed / 6 ignored**、fmt/clippy/deny 通过；**未在真实插件多 worker 场景/Android/Linux 实测**。
- [~] **[FEAT-065] 宿主侧插件级限流（P1）**：原先只有调用点退避重试，没有 `plugin_id` 级别的统一请求限流/并发上限 → lilt-lua 新增 `rate_limit.rs`：按 `manifest.id` 的进程内并发上限（默认 4）+ 令牌桶（容量 16、平均 8 次/秒）+ 单次有界等待 2000ms（`LILT_PLUGIN_HTTP_MAX_CONCURRENT`/`BURST`/`REFILL_PER_SECOND`/`MAX_WAIT_MS` 可覆盖，clamp），等待用 `Mutex + Condvar::wait_timeout`；接入 `host.http`、`PluginRuntime::download_media` 与新增 `download_media_stream_for_plugin`（backend 流式播放/下载已切换，旧 `download_media_stream` 保留为不限额兼容包装）；根导出 `PluginRateLimitMetrics { total_requests, rate_limit_waits, rate_limit_rejections, upstream_429_responses }` 与 `plugin_rate_limit_metrics`/`plugin_rate_limit_snapshot`，诊断日志新增 `[host_rate_limit]` 段；拒绝以 `PluginError::Network("plugin request rate limited: wait limit reached (...)")` 返回，等待受调用 wall budget 截止。验证：限流器/入口单测 11 个（并发上限与等待计数、等待超限拒绝、调用 deadline 截断、许可释放通知、令牌桶突发/补充、429 计数与快照、`host_http_rate_limit_rejection_is_explicit_and_counted_without_network`、`host_http_rate_limit_wait_never_outlives_the_call_wall_budget`、`download_media_rate_limit_rejection_is_counted_without_network`、`download_media_stream_for_plugin_rate_limit_rejection_is_counted_without_network`）；saturate 后于建立连接前拒绝，**未用真实 HTTP 429 做端到端验证，已进入阻塞传输的请求不可瞬时中断且占用并发槽直至返回**。
- [~] **[FIX-103] 在线查找真正可取消（P1）**：搜索、艺术家、本地补全、在线专辑的旧 worker 只靠 generation 丢弃结果，继续翻页/重试/下载封面 → `CancelToken` 新增 `sleep`（50ms 分片、可被取消打断），`retry_gateway_call_cancellable`/`retry_gateway_call_for` 在每次尝试前、退避等待中与结束后检查取消并返回 `GatewayCallFailure::Cancelled`；`fetch_artist_songs`/`fetch_artist_albums`/`fetch_album_songs`/`search_lyric_song_entry`/`lookup_local_media_worker`/`lookup_local_media_gateway`/`linked_artist_queries`/艺术家与专辑 worker 全部接入取消检查，取消时不再保存封面/歌词缓存或发送过期结果；新增 `FlightQueue<J>` 单槽待办与 `run_search_flight`/`run_artist_flight`/`run_local_media_flight` 单作用域单 runner（新请求替换待办并取消当前 job，只运行最新）；`clear_online_results` 取消搜索/艺术家/专辑令牌并清空 `online_search_parts`，`bump_lyric_lookup_generation` 统一递增并取消本地令牌；Backend Drop 取消全部查找令牌。验证：`rapid_searches_keep_only_the_latest_and_stop_old_retries`（连续 20 次 `start_online_search` 后仅最新查询出结果，旧 405 重试被取消，插件 search 调用 1–2 次且 `last_query=q19`）、`artist_lookup_cancellation_interrupts_retry_backoff`（等待中取消 <500ms 返回、仅 1 次调用）、`local_media_lookup_cancellation_interrupts_retry_and_pre_cancel_skips_requests`（等待中取消 1 次调用；预取消 0 请求）；分页中途取消与阻塞 HTTP 实时中断未实测（HTTP 仍受平台超时约束：WinHTTP 5/10/15/30s、Android 15/30s、Linux rustls 10/30s 读、15s 写）。
- [~] **[FIX-104] 播放附属媒体取消（P1）**：`lilt-online-play` 完成后串行获取封面/歌词，切歌或取消后旧 worker 仍可能继续拉取媒体并写封面文件 → 拆出 `online_fetch_cover`/`online_fetch_lyrics`，`online_fetch_media_worker` 在封面下载前后、写封面文件前、歌词请求前后检查 `CancelToken`；`run_online_play_worker` 音频就绪后若已取消不再发起媒体请求、不写封面、不发 `PlayMedia`（panic 分支也先检查取消）。验证：`play_media_cancellation_skips_remaining_cover_and_lyrics_requests`（预取消不请求封面/歌词；封面阶段完成后取消不再发起歌词请求，插件歌词计数保持 0）；**未在真实在线音源切歌场景实测**。

### 第三批：查询体验与数据质量

- [~] **[FEAT-066] 搜索逐网关回传结果（P2）**：搜索 worker 串行请求所有网关、全部结束后才发一个 `Search` 结果，一个慢源拖住全部展示 → 保留串行查询，删除单一 `Search` 事件，改为每网关完成即发 `OnlineTaskResult::SearchGateway { generation, order, songs, problem }`（后端按 `order` 累积到 `online_search_parts` 并按网关顺序扁平化，不因到达时间重排）与终态 `SearchFinished { generation, providers, problems, cancelled, error }`；部分来源失败保留已显示结果，进行中状态显示“正在搜索在线来源… 已返回 N 首”，终态状态沿用来源/失败摘要。验证：`search_worker_streams_gateways_in_order_and_retries_transient_failures`（首网关结果在慢源重试完成前已回填并显示“正在搜索…”，最终 3 个来源按顺序展示）；**未原生界面实测**。
- [~] **[FIX-105] 搜索入口瞬时错误重试（P2）**：搜索页直接调用 `runtime.search`，没有 `retry_gateway_call` → 搜索 worker 改用 `retry_gateway_call_for`，复用既有 405/406/429/-460/5xx/超时瞬时分类与 700/1800ms 退避（可被取消打断），业务错误不重试。验证：`gateway_retry_handles_transient_failures_and_never_retries_business_errors`（405/429/500/503 与 PluginError::Timeout 在后续尝试成功；code 70 仅调用 1 次）、`search_worker_streams...`（405 后第 2 次成功、code 70 仅 1 次）；慢源真实延迟未压测。
- [~] **[FIX-106] 在线专辑曲目与封面解耦（P2）**：`run_online_album_lookup_worker` 先下载封面再 `albumSongs`，封面慢或超时会延后曲目列表 → lookup worker 不再下载封面，先返回专辑与曲目并发送 `AlbumLookup`；后台线程随后用独立 `download_online_album_cover(gateway, album, cancel)` 下载并缓存封面，成功后发 `OnlineTaskResult::AlbumCover`，`apply_online_album_cover` 回填 `online_album_info`/艺术家在线专辑卡/专辑详情 `detail_cover`；封面失败或取消不影响已显示曲目。验证：`online_album_lookup_resolves_title_and_tracks_through_one_gateway`（夹具含 `coverUrl`，返回时 `cover_path=None`）、`online_album_tracks_show_before_cover_backfill`（先收到曲目且 `detail_has_cover=false`，封面事件后为 true）；**未用真实慢封面/超时接口实测**。
- [~] **[FIX-107] 搜索结果去重/相似分组（P2）**：搜索页跨源结果直接累加，没有去重 → 新增 `lilt-backend/src/online_search.rs`：同一 `plugin_id + remote_id` 只保留首个；跨插件与同插件不同 remote id 全部保留（来源、ID 不丢）；按归一化歌名+歌手统计相似组，`OnlineTrackRow` 新增 `group_label`（如“同曲 · 3 个版本”）仅作展示提示，不合并不同录音版本；`online_search::search_track_rows` 用于搜索结果，艺术家/专辑/远程歌单行 `group_label` 为空；`lilt-ui` 的 `online_track_row` 在紧凑标题栏与宽标题列下以次要字号显示该提示。验证：`search_results_dedupe_within_a_plugin_and_group_similar_songs_without_dropping_versions`、`search_worker_streams...` 分组断言；workspace 测试、`bern check --target windows/android` 通过；预览 `vibe_images/sulafat-online-search-grouping-preview.png` **为静态模拟渲染图（非原生截图），随 2027-01-02 提交并入**。
- [~] **[FIX-108] 查询词顺序与并发度评估（P2）**：在线专辑解析原按标题 → 标题+艺术家，本地补全按标题+艺术家优先 → 用已安装真实插件 `sulafat.netease` 0.2.2 与 `sulafat.bilibili` 0.1.1 采样（10 专辑 + 10 本地补全样本；报告 `.tmp/query-eval-report.md`，探针/原始输出 `.tmp/query-eval/`）：网易云在线专辑 `标题 艺术家` 优先目标选中 9/10（标题优先 8/10，a08 选到同名另一张 Reol 专辑），两者总耗时均值 1144ms vs 1240ms（抖动范围、未增往返），故 `online_album_search_queries` 改为标题+艺术家 → 标题回退（单测 `online_album_lookup_tries_title_and_artist_before_title_only`）；本地补全保持标题+艺术家优先（首查 10/10 第 1 位、单页、均值 1070ms；标题优先 9/10，`45/Shinedown` 掉到第 88 位、3 页 4791ms vs 1158ms）；a05 两方案都因专辑歌手≠歌曲 credit 被严格 pick 规则拒绝，非顺序问题；`sulafat.bilibili` 的 `search` 只处理 songs/artists，`types=["albums"]` 直接返回空（6 次均 0 结果），顺序无解；并发度：在线专辑只查单网关无收益，本地补全/艺术家当前串行命中质量已足够，**保持单任务内网关串行，不启用有界并发**（后续若做建议每 lookup 最多 2 个网关任务 + 宿主有界池；当前为代码结构估算，未做并发压测）；探针进程单线程采样线程峰值 9（含系统/WinHTTP 线程，非生产 app 线程峰值）。

明确暂缓（不作为当前批次任务）：完整优先调度器/TaskScheduler、统一 TaskStamp/RequestPhase 大枚举、PlaybackSessionId（现有 `online_play_generation` 已覆盖播放事件防串台）、全量网关并发查询。

## 2027-01-02 独立更新模块与 Lua 插件版本化更新（UI 预览待确认，未提交）

- [~] **[FEAT-062] 独立更新模块与设置→更新页**：新增 `lilt-backend/src/update.rs` 与 `build.rs`；协议 `SettingsSection::Updates` 与两套独立更新配置/状态/命令（应用自动检查默认开、自动下载默认关、安装需确认；Lua 插件自动检查默认开、自动更新默认关）；启动后台检查每 24 小时最多一次（手动立即检查），失败静默、不阻塞启动/播放；手动模式展示版本、Release Notes、仓库/发布页地址；自动模式后台下载并校验 `.sha256`（下载后与安装前各校验一次 SHA-256），安装前仍需用户确认；UI 设置→更新页与总览入口（关于页不显示更新）；`LILT_DISABLE_UPDATE_CHECK=1` 禁用自动检查。验证：fmt/clippy/deny、离线 workspace **232 passed / 6 ignored**、Android `cargo check`、双端 `bern check`（56 components / 3 windows）、Windows release 构建；live 探针 GitHub API + Windows setup 6,403,584 字节下载 SHA-256 通过；隔离实例 Fake-IP 关闭时自动检查静默失败并记录时间、开启后手动检查返回最新版本；**未实际运行安装包/APK 安装，未 Android/Linux 实测，未实现 Ed25519 元数据签名；UI 预览 `vibe_images/sulafat-updates-settings-preview.png`（模拟新版本 0.4.3-beta.1）与 `vibe_images/sulafat-updates-settings-auto-preview.png` 待用户确认，未提交**。
- [~] **[FEAT-063] Lua 插件版本目录、原子切换与启动失败回滚**：`plugin_versions.rs` 使用 `versions/<version>/` + `current`/`previous` 指针原子切换，保留上一版本；旧扁平插件首次更新先迁移到 `versions/legacy`；加载/describe 失败自动回滚并记录 `plugin_note`；设置→更新页支持已安装插件版本检查、单插件更新、更新全部与自动更新。验证：4 个版本目录/回滚单测；隔离 Windows 实例实测旧版 0.0.1 → 0.2.2 更新（`current=0.2.2`、`previous=legacy`）→ 破坏 0.2.2 `entry.lua` 重启后回滚到 legacy 0.0.1 正常加载；**未 Android/Linux 实测，未提交**。
- [~] **[FIX-094] 插件商店本地较新版本误报可更新**：改用 SemVer 预发布数值比较，区分可更新/已是最新/本地高于仓库；`update::tests::version_comparison_orders_prereleases_numerically` 通过；隔离实例更新行状态从可更新变为已是最新。
- [~] **[FIX-095] 自动检查失败被误报为已是最新**：`init_update_state` 仅在存在成功版本记录时显示“已是最新版本。”；仅有检查时间戳时保持“尚未检查更新。”；新增 `initial_app_update_status` 单测。验证：离线 **232 passed / 6 ignored**、fmt/clippy/deny；真实数据 `last_app_version` 为空时显示“尚未检查更新。”。
- [~] **[FIX-096] 关于页移除更新入口与状态**：关于页只保留版本、平台、错误日志导出；更新只在设置总览与设置→更新页。验证：双端 `bern check`、Windows release 构建与“关于”页截图确认无更新区；未 Android/Linux 实机。
- [~] **[FEAT-064] Android 保守更新策略与编译期发行渠道**：`DistributionChannel { GooglePlay, ThirdPartyStore, DirectApk }` 由 `LILT_DISTRIBUTION_CHANNEL` / `LILT_ANDROID_STORE_URL` 在构建期固化；仅 Windows 允许应用内下载与安装交接，Android/Linux 不自动下载 APK、不应用内安装、不申请 `REQUEST_INSTALL_PACKAGES`、不做 OEM 适配，只由 backend 经平台桥跳转 Google Play / 第三方商店 / GitHub Release；设置→更新页在 Android/Linux 隐藏自动下载开关并显示渠道说明；更新页文案已简化为用户向短句（不再展示后端/SHA/版本目录/回滚等技术细节）；`app_update_source_label` 快照字段。验证：新旧单测、fmt/clippy/deny、Android `cargo check`、双端 `bern check`、Windows release 构建通过；**未 Android 真机验证跳转，未注册 Developer Verification，未上架 Play/第三方商店**。
- [ ] **Android Developer Verification 注册**：在 Android Developer Console 为非 Play 分发注册 applicationId `dev.lilt.player`、开发者身份与 APK 签名证书 SHA-256 指纹（当前 release 证书 SHA-256 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`）；开源仓库注册流程待评估；未注册时用户可能需要在认证设备上走一次性 Advanced Flow。
- [ ] **Android 签名与 Play App Signing 规划**：保持 applicationId 与签名证书稳定、`versionCode` 使用 `scripts/patch-android-version.py` 单调递增；若未来上架 Google Play，需规划 Google Play App Signing 上传密钥与应用签名密钥差异，并改用 Play In-App Updates / 商店跳转而非 `REQUEST_INSTALL_PACKAGES` 自更新。
- [ ] **Android 更新渠道真机验证**：分别以 `LILT_DISTRIBUTION_CHANNEL=direct-apk` / `google-play` / `third-party-store`（配 `LILT_ANDROID_STORE_URL`）构建 APK，在真机验证“前往官方更新渠道”打开正确页面、自动检查静默失败不弹窗、Android 版不出现自动下载开关与安装按钮；未开始。
- [ ] **更新元数据 Ed25519 签名校验**：当前已强制校验 `.sha256` 且只从固定 GitHub 仓库 HTTPS 下载；SHA-256 不能证明发布者身份。后续需生成发布签名密钥、CI 对 `SHA256SUMS.txt`/版本清单签名并在应用内验证（`ring` 已在依赖中可评估）；本轮未实施。


## 2027-01-01 艺术家分名可点与在线专辑封面（用户已确认并提交）

- [x] **[FIX-093] 合作艺人艺术家行只可整串点击、单艺人页匹配不完整**：正在播放/专辑详情把“张杰 / HOYO-MiX”作为单个艺术家链接，点击后合并两人作品；单艺人页又只按完整 group key 匹配本地曲目，合作曲不进入个人页 → `Snapshot` 新增 `current_artist_parts`/`detail_artist_parts`（`ArtistCreditPart { id,text,artist,clickable }`）；后端按显式分隔符与空格规则拆成逐名可点段/不可点分隔符，空格规则额外支持两段中英混排（`张杰 HOYO-MiX`→张杰、HOYO-MiX；`Taylor Swift`/`周杰伦 Jay Chou`/`星野 源`/`宇多田 ヒカル` 不拆）；UI 的正在播放三种信息区与专辑详情两种布局改为 Flow+ForEach，每个名字一个 `Button(variant: infolink)`、分隔符为 secondary，动作以单名调用 `open_artist`；`build_artist_detail`、`album_entries` 与 `ensure_artist_online` 联动提示改用 `artist_credit_matches`（group key 或名称包含），使单艺人页包含其合作曲且不混入其他艺人。验证：新增 `single_artist_page_includes_collaborations_without_mixing_other_artists` 并扩展查询/credit/匹配单测；离线 workspace **218 passed / 4 ignored**、fmt/clippy/deny、Windows release 构建通过；隔离实例原生：正在播放“经过”有 `now_info.now_open_artist[artist-credit-0]`（张杰）与 `[artist-credit-2]`（HOYO-MiX）两个目标；点击张杰后本地 3 首（不眠之夜/经过/逆态度）、在线 878 首/170 张，点击 HOYO-MiX 后本地 3 首（不眠之夜/经过/No Ceiling）、在线 1000 首/172 张，均未混入对方独唱曲；专辑详情生成两个 `album_detail_page.album_open_artist[...]` 目标；**UI 预览已由用户确认（2027-01-01）并随本次提交纳入；未 Android 真机/Linux 验证**。
- [x] **[FEAT-061] 艺术家页在线专辑封面（只有本地专辑有封面）**：`online_album_card` 固定 `has_cover=false`，在线专辑卡无封面、在线专辑详情也无封面（本地合作专辑只有 2 张 → 看起来“只获取前两张封面”）→ `OnlineArtistAlbum` 保存 `coverUrl`（仅 https）与 `cover_path`；`online_album_from_item` 解析 `coverUrl/cover_url/picUrl` 并读 `covers/online_album_<hash>.<ext>` 缓存；艺术家在线 worker 结束后后台逐张下载（≤4 MiB），每 4 张发 `OnlineTaskResult::ArtistAlbumCovers` 批量唤醒；`handle_online_task` 按 generation 回填 `artist_online_albums`、`online_album_info` 与在线专辑详情 `detail_cover`；`online_album_card` 与在线专辑详情优先用缓存封面；`run_online_album_lookup_worker` 解析到在线专辑后也下载封面。验证：离线 workspace **218 passed / 4 ignored**、fmt/clippy/deny、Windows release 构建通过；真实 `sulafat.netease` live 探针：张杰 878 首/170 张、HOYO-MiX 1000 首/172 张均返回 coverUrl，4 张封面下载缓存成功；隔离实例打开张杰艺术家页截图中 170 张在线专辑已回填 158 张封面（后台继续），前 6 张卡片均显示封面；**全量封面下载耗时未测量，未 Android 真机/Linux 验证；UI 预览已由用户确认（2027-01-01）并随本次提交纳入**。

## 2027-01-01 修复 Android 首页标题竖排（用户已确认并提交）

- [x] **[FIX-092] Android 首页“首页”标题竖排**：Bern 0.7.4 Compose 的 `BernAdaptive` 在行内固定 `fillMaxWidth()`，首页页头 `Row` 的标题被 `weight(1f)` 挤出宽度，折成单字竖排 → 页头改为按 `window.compact` 直接渲染 `IconButton`（`home_rescan_compact`）或 `Button`（`home_rescan`），不再用 `Adaptive`。验证：`bern eject` 生成 Kotlin 无 `BernAdaptive`；同签名 APK（versionCode 402203）真机覆盖安装截图确认“首页”横排、刷新按钮在右上角；预览 `vibe_images/sulafat-android-home-header-fix-preview.png`；`cargo fmt --all --check`、`git diff --check` 通过；**UI 预览已由用户确认（2027-01-01），已提交**。

## 2027-01-01 在线歌单曲目进入播放队列

- [~] **[FIX-091] 在线歌单点选/播放时曲目不进入播放队列**：远端歌单只把当前单曲写入 `AutoQueue`，其余曲目不进入队列，上一首/下一首与自动续播无法在歌单内切换 → 远端歌单曲目以 `TrackOrigin::Remote` 整单入队（`QueueOrigin::PlaylistPlayback`），点选行从被点索引开始；`load_track` 对 `Remote` 项调用 `online_song_for_queue_track` 经 Lua 网关解析，`apply_online_audio` 保留匹配的远端队列项，只有一次性在线歌曲才回退单曲 `AutoQueue`；队列持久化保留 `Remote` 条目，重启后可重建网关请求并继续切歌。验证：新增 4 个后端单测并调整队列快照测试的“缓存单曲”夹具，离线 workspace **217 passed / 4 ignored**、fmt/clippy/deny（仅上游 duplicate 告警）通过；Windows `bern build --target windows --release` 通过；短路径隔离实例夹具远端歌单原生点选第 2 行后队列 3 首且第 2 行 active、`next-track` 移到第 3 行，重启后队列与 active 保持，再次 `next-track` 回到第 1 行并触发网关解析；**夹具未实现真实取流，未验证真实在线音频连续播放/自动续播与缓存；未 Android/Linux 实测；已提交（2027-01-01）**。

## 2027-01-01 艺术家多艺人查询与在线头像（用户已确认并提交）

- [x] **[FIX-087] 艺术家页把“雨良 雨衣”当成单个名字查询在线来源**：本地 FLAC 标签 `雨良 雨衣`（空格分隔）被整串发给网关 artists 搜索，网易云/哔哩哔哩均返回空；网易云真实艺人是 `雨良 Amala`（59372743）与 `雨衣`（97136660），单拆 `雨良` 还会选中同名无关艺人 99824667 → `artist_search_queries` 在整串之外，仅当空白拆出的 2–4 段全为 ≥2 字纯汉字名时追加分段查询（`Taylor Swift`/`星野 源`/`宇多田 ヒカル` 不拆）；艺术家在线 worker 先用该艺术家本地匹配曲目的 `local_online_links`（最多 3 条）调用通用 `song` 详情取网关真实艺人名并只保留与本地 credit 匹配者，取不到再回退拆分词。验证：新增 `artist_online_worker_prefers_linked_remote_artist_names` 并扩展查询/匹配单测；离线 workspace **208 passed / 4 ignored**、fmt/clippy/deny、Windows `bern check`/release 构建通过；真实插件 live 探针得到 487 首/154 张且含 `愛 Love U (feat. 雨衣)`（`雨良 Amala / 雨衣`）；短路径隔离实例原生 `open_artist("雨良 雨衣")` 后 `artist_meta=1 首歌曲 · 1 张专辑 · 在线 487 首歌曲 · 154 张专辑`、在线第 10 行是该曲；哔哩哔哩探针返回“当前歌曲或音质不可用”（该来源 artistSongs 受限，与本修复无关）；未 Android/Linux 实测；已随本次提交纳入。
- [x] **[FEAT-060] 艺术家头像（Lua 已提供 `coverUrl`，Sulafat 原先未接；用户已确认并提交）**：网易云 `model.artist()` 与哔哩哔哩 `artist_row()/artist_detail()` 都输出 `coverUrl`，问题在 Sulafat 协议/后端/UI 没有 artist avatar 字段与显示（头部写死 ♪）→ `Snapshot` 新增 `artist_cover`/`has_artist_cover`；后端从匹配到的 artists 搜索结果取所选 artist 的 `coverUrl`（仅 https），`download_media`（≤4 MiB）下载后原子缓存到 `covers/artist_online_<hash>.<ext>`；`build_artist_detail` 在 Lua 开启时先加载缓存，否则回退本地匹配曲目的 384px 封面；在线回填时替换；关闭 Lua/重载/清空在线结果时清除；UI 头部改为 `Image(84×84, fit cover, corner 13)`，无头像保留 ♪。验证：离线 workspace **208 passed / 4 ignored**、fmt/clippy/deny、`bern check`/Windows release 构建通过；真实插件 live 探针下载头像 67,576 字节；隔离实例原生 `has_artist_cover=true` 且截图确认头部头像（临时改生成物 bundle_id 避开用户运行实例）；**预览 `vibe_images/sulafat-artist-avatar-preview.png` 已由用户确认（2027-01-01）并随本次提交纳入；未 Android 真机/Linux 验证；用户安装版仍是 beta3 旧构建，未重新安装**。

## 2027-01-01 修复单测写真实数据目录与二维码登录联网授权提示

- [x] **[FIX-085] 后端单测把夹具写入真实 `%LOCALAPPDATA%\Lilt\state.json`**：`remote_playlists_group_by_lua_source_and_keep_cache_on_failure` 等测试经 `apply_remote_playlist_sync` 触发 `save_persist()`，默认数据目录指向本机真实用户目录，19:28 实测真实状态被写成仅含 `test.remote.alpha/beta` 的 2 KB 夹具，原有 1.6 MB 状态数据被覆盖 → `#[cfg(test)]` 下 `resolve_data_dir()` 固定返回 `%TEMP%\lilt-test-data-<pid>`、`cache_root()` 固定落在该测试目录；新增 `unit_tests_never_use_the_real_user_data_directory`。验证：离线 `cargo test --workspace` **207 passed / 6 ignored**、`cargo fmt --all --check` 通过，修复后测试不再修改真实状态文件；**旧状态已丢失的收藏、在线喜欢缓存、本地-在线链接无法恢复**。
- [x] **[FIX-086] 插件未获联网授权时二维码登录误报“上游请求失败”** → `start_qr_login_internal` 在启动 worker 前检查所选登录插件的 `plugin_network_grants`，缺失或拒绝时直接给出联网权限提示并重新打开授权弹窗；新增 `qr_login_without_network_grant_reopens_consent_instead_of_upstream_error`。验证：离线测试与 fmt 通过；真实数据目录经 CLI `lilt start-qr-login` 已生成二维码（`qr_state=waiting`）且两个插件 `network_allowed=true`；`cargo clippy --locked --offline --workspace -- -D warnings` 通过，`cargo deny --offline check` 因沙箱无法取 advisory 数据库锁未完成（非策略失败）；**Android 真机未复验；已提交（2027-01-01）**。

## 2027-01-01 修复 Android 锁屏期间二维码轮询中止

- [x] **[FIX-088] Android 二维码在锁屏/后台时一次轮询失败即作废**：真机 0.4.2-beta3 上 19:49 二维码生成成功、联网授权均为 true，熄灭屏幕约 2 分钟后 19:52 唤醒即复现“扫码登录失败：上游请求失败” → `run_qr_login_worker` 的 `qrCheck` 失败改为继续轮询，连续 2 次失败发 `QrEvent::Retrying` 只显示“网络不稳定，正在重试…”，二维码与 generation 保留；新增 `qr_poll_survives_transient_check_failures_until_success`。验证：离线测试 208 passed / 4 ignored、fmt/clippy 通过；真机复现旧版问题；**修复尚未打包安装到手机，需新 APK 真机复测锁屏恢复**。

## 2027-01-01 加固二维码登录状态机

- [x] **[FIX-089] 二维码状态机一致性与后台过期自动换码**：新增 `Recovered`/`PollTimeout` 事件，`800` 才自动换码且有 3 次/5 秒限制，`8821`/未知码不再误判为过期；终态不回退、`scanned` 不回退 `waiting`；`803` 会话刷新一次性并按失败显示；所有分支统一清 `qr_has_image`；旧 generation 不再删除新二维码 PNG；瞬时与业务错误分类。验证：离线测试 **213 passed / 4 ignored**、fmt/clippy 通过；APK 已重构建签名覆盖安装到真机；**5 分钟后台自动换码真机等待未完成复验，cargo deny 未跑，未提交**。

## 2027-01-01 二维码 EAPI 与 8821 风控处理

- [x] **[FIX-090] 网易云二维码 key/轮询改 EAPI，8821 正确显示风控**：插件 `qr_key`/`qr_check` 从 `web` 改 `eapi`（对齐 ncm-api-rs / NeteaseCloudMusicApi 参考实现），PC 与手机插件副本已更新；后端 8821 改为“需要行为验证码验证（触发风控），请改用 Cookie 登录或稍后重试”，不自动换码。验证：PC 更新插件后生成二维码，用户用网易云扫码确认，`lilt state` 显示 `online_logged_in=true`、`qr_state=idle`，真实账号登录成功；issue #26 确认 8821 为风控验证码，后续仍可能触发，可用 Cookie 登录；**Android 新 APK 未复验 EAPI 扫码，插件改动未提交**。

## 2027-01-01 待继续（重启 context 后从这里开始）

- [ ] **视频平台收藏夹不进入我喜欢（Android 真机剩余）**：后端 `favorite_gateways` 过滤与单测已完成（FIX-077），但 Android 真机部分尚未开始：构建/安装新 APK、把 `sulafat.bilibili` 从 v0.1.0 升级到仓库 v0.1.1、重新加载插件，再验证 885 条哔哩哔哩收藏不再进入“我喜欢”以及普通音乐源红心同步。需要重新启用无线调试。
- [ ] **打开方式关联后曲目显示封面（详细信息视图）**：已确认 Windows 11 资源管理器“详细信息”视图不支持缩略图，仍显示关联应用图标；已注册 ShellEx 仅让大/中图标等视图使用内嵌封面（FIX-078），未实现自定义图标处理器。若要在详细信息列表也显示封面，需要另案设计/实现 Shell 图标处理器并实测。

## 2027-01-01 移除不属于本项目的 Lazer 网易云导入脚本

- [x] **[FIX-084] 删除 `scripts/install-lazer-netease.ps1` 及打包/文档引用**：该脚本从本机 Lazer 复制闭源 `lazer.netease`，不是本项目的东西 → 删除脚本；`scripts/build-windows-beta.ps1` 移除 `tools/` 目录创建与脚本复制；`AGENTS.md`、`docs/PLUGINS-NETEASE.md`、`docs/LAZER-LUA-REFERENCE.md` 去掉导入脚本/回退表述；`docs/HISTORY.md` 历史归档保留不改。验证：仅删除脚本与文档/打包清理，未改 Rust 代码，未重跑 cargo 构建测试；打包脚本 PowerShell 语法解析通过且 BOM 保留，全仓库搜索确认无 `install-lazer-netease` 残留引用（历史归档除外）。

## 2027-01-01 依赖更新待评估（未开始）

- [ ] **评估 Bern 0.7.4 → 0.8.1**：Cargo 提示 `bern-ffi v0.7.4 (available: v0.8.1)`、`bern-adapter-cli v0.7.4 (available: v0.8.1)`（Bern 0.8.0/0.8.1 于 2026-12-31 发布；crates.io 上 0.7.4 之后没有 0.7.5）。已查官方 release notes：
  - 0.8.0：`Menu` 动态子节点（`if`/`if let`/`match`/`ForEach`）；`Button`/`IconButton` 按住连发 `repeat`；`TextInput`/`Search` 的 `auto_focus` 与统一 `Esc`/IME 分发；无边框多实例 `utility` 悬浮工具窗（iOS/iPadOS、Android、Web、Qt 6、GPUI）；`Window(keep_screen_on:)`；`WebPage(init_script:)`（Qt 6 补 Cookie/UA、GPUI 纯 Wayland 网页嵌入）；统一 Tooltip 与 `ScrollView(clip:)`；`photo` 文件类别、`save_video`、剪贴板图像探测、Android `install_packages` 权限与 `open_path` APK 安装引导；tvOS/Android TV 支持；`bern-protocol` 多文件协议子模块递归加载与多 trait 命令/查询/事件合并、胶水依赖精确锁定 `=x.y.z` 与 `release-plan.py`；以及 WinUI 3 `Stack` 悬停/无障碍、GTK 菜单栏、Qt 6 布局振荡等修复。
  - 0.8.1：全七端 `Stack` 悬停 `scale` + `shadow` 统一（WinUI 3 `Wrap`+`MoveTo` 弹簧缩放与外层阴影、GTK 4 `MotionBox`、Compose、Qt 6、GPUI、Web 等，含 `settle`、减少动态效果与禁用态复位）；Windows 凭据存储改为 DPAPI 加密文件并自动迁移旧 Credential Manager 条目。
  - `bern-adapter-cli` 自身在 0.7.4 → 0.8.1 无源码变更（`crates/bern-adapter-cli` 最后提交 2026-12-21 #412，早于 0.7.4；两版 `Cargo.toml` 一致；crates.io 三版均 1730 行/3 文件），行为变化来自底层 `bern-protocol`/`bern-command`/`bern-runtime` 等。
  - 升级范围（未实施）：`lilt/Cargo.toml`、`lilt/Cargo.lock`、`packaging/windows/{glue,tools}-Cargo.lock`、`.tools/bern-cli`、CI `BERN_VERSION`、`scripts/linux-cargo-wrapper.sh` 的 `=0.7.4` 规则（0.8.0 起 Bern 自己把胶水依赖锁成 `=x.y.z`，sed 可能需调整）、`lilt/vendor/bern-gtk`（重新 vendor 0.8.1 并重打 LazyGrid/LazyRow dispose 补丁与回归测试）、`deny.toml` 的 zbus/chrono 豁免待核、README/docs 版本说明。
  - 风险（假设，待升级时验证）：`scripts/patch-winui-runtime.py` 与 `scripts/patch-android-runtime.py` 的文本锚点按 0.7.4 生成运行时编写且 fail-closed，而 0.8.0/0.8.1 改动了 WinUI `Stack` 悬停/渲染与 GTK `Layers`/Android runtime，需先验证锚点与补丁仍生效。`bern-adapter-cli` 只出现在 `packaging/windows/{tools,glue}-Cargo.lock`，须随整套一起升。
- [ ] **target-lexicon 0.13.5 → 0.13.6（非 Sulafat 直接依赖）**：Cargo 提示 `target-lexicon v0.13.5 (available: v0.13.6)`；`F:\Player` 的 `lilt/Cargo.lock` 与 `packaging/windows/{glue,tools}-Cargo.lock` 均不含该 crate，本机 `.tools` registry 缓存为 0.13.5，来源应为工具链或其他工程。0.13.6（2026-11-13，前版 0.13.5 为 2026-02-15）仅新增目标三元组：`Aarch64Architecture::Arm64_32`（`arm64_32-apple-watchos`）、z/OS（`OperatingSystem::Zos`、`BinaryFormat::Goff`、`CallingConvention::ZosXplink64`）与 `OperatingSystem::Hyperlight`；无既有目标行为改动，仅需注意下游对相关 enum 的穷举 `match`。不影响 Sulafat 运行时；如决定升，在对应工程执行 `cargo update -p target-lexicon` 即可。
- 来源：[Bern v0.8.0](https://github.com/AimesSoft/Bern/releases/tag/v0.8.0)、[Bern v0.8.1](https://github.com/AimesSoft/Bern/releases/tag/v0.8.1)、[crates.io bern-ffi versions](https://crates.io/api/v1/crates/bern-ffi/versions)、[crates/bern-adapter-cli](https://github.com/AimesSoft/Bern/tree/v0.8.1/crates/bern-adapter-cli)、[target-lexicon v0.13.5...v0.13.6](https://github.com/bytecodealliance/target-lexicon/compare/v0.13.5...v0.13.6)。

## 2027-01-01 发布 v0.4.2-beta3

- [~] **发布 `v0.4.2-beta3`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.2-beta3`（并恢复脚本 UTF-8 BOM），刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两板块（按自 `v0.4.2-beta2` 起的 commit 生成，e515ffb + 3cf11f2），汇总 `FEAT-057`/`FEAT-058`/`FEAT-059` 与 `FIX-076`–`FIX-082`；tag 使用 `v0.4.2-beta3`（与 beta2 同命名规则，Android versionCode 402203）。验证：发布准备重跑 fmt/clippy/离线测试 **204 passed / 4 ignored**/deny 通过；未重跑本地打包、`bern check` 与原生/真机测试，CI 产物与发布状态待 tag 推送后构建。

## 2027-01-01 清理 artifacts 测试截图

- [x] **[FIX-082] artifacts 只保留产品展示图**：删除 `artifacts/lyrics-status-20270101/`、`artifacts/native-now-playing-credits-20270101/`、`artifacts/native-now-playing-rework-20270101/` 以及本地忽略目录 `artifacts/native-now-playing-20261227/`；保留 README 展示图 `artifacts/native-recommendations-20261227/home.png`；新增 `artifacts/README.md` 说明目录用途；更新 AGENTS.md 验证截图存放口径、清理 `.gitignore` 过期规则并同步 `docs/UI-UX-PLAN.md`。验证：仅文件/文档整理，未改代码、未重跑测试；历史提交仍保留已删除对象，未改写历史。

## 2027-01-01 曲库分类目录统一、歌词纯音乐状态与解码池补丁加固

- [~] **[FEAT-058] 三端曲库分类目录（桌面对齐 Android）**：Windows/Linux 曲库根目录在扫描时创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`；在线下载写入 `Sulafat Download/`，下载歌词与本地在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过、原子写），桌面错误日志导出到曲库根 `Logs/`；旧 `Sulafat Downloads/` 安全合并（同内容去重、不同内容编号、不覆盖，空后移除）；桌面与 Android SAF 扫描可从 `Lyrics/` 按 stem/去编号 stem/元数据关联 LRC。验证：新增/更新 3 个后端单测，离线 **204 passed / 4 ignored**、fmt/clippy/deny、Android `cargo check`、`bern check --target windows/android`、Windows release 构建通过；**未在真实用户曲库执行迁移（避免改个人文件），未做原生窗口冒烟（已有运行中的 Sulafat 实例占用全局单实例互斥锁），未在 Linux 实测**。
- [~] **[FEAT-059] 空歌词状态区分（已确认并提交 e515ffb）**：`Snapshot` 新增 `lyrics_lookup_busy`/`lyrics_instrumental`；空歌词区按“正在查找歌词 / 纯音乐（请欣赏~）/ 未找到歌词 + 具体 `lyric_note`”显示；`OnlineLyric.instrumental` 随本地缓存持久化；Lua `lyrics` 候选 `pureMusic` 被识别并作为明确结果处理；`../sulafat-plugins` 的 `sulafat.netease`（`pureMusic`/`nolyric`，含回退）与 `sulafat.bilibili`（LRCLIB `instrumental`）返回 `{ pureMusic = true }`。验证：新增 3 个后端单测，离线 **204 passed / 4 ignored**、fmt/clippy/deny、Android `cargo check`、`bern check --target windows/android`、Windows release 构建通过；预览 `vibe_images/sulafat-now-playing-lyrics-status-preview.png` 已确认（该目录被忽略）；插件仓库改动已提交（c8ed3e8）；**`%LOCALAPPDATA%\Lilt\plugins` 已安装副本未更新，未用真实在线纯音乐实测，未在 Android/Linux 实测**。
- [~] **[FIX-080] Android 旧 `Sulafat Downloads` 合并**：设备取证 `/sdcard/.Sulafat` 下 `Sulafat Download` 为 beta2 新下载（3 首）、`Sulafat Downloads` 为旧版遗留（2 首）；复用检测本身正常。`scripts/patch-android-runtime.py` 在导出 `Sulafat Download` 时用 `moveDocument` 把旧目录文件移入（同名编号、不覆盖），旧目录空后 `deleteDocument`；验证：全新/旧文件补丁路径各跑两次幂等、`python -m py_compile`、Gradle `:app:compileDebugKotlin`、`bern check --target android` 通过；**用户取消设备端手动合并，手机文件未改动；需新 APK 自动迁移，未真机验证**。
- [~] **[FIX-081] FIX-079 补丁审查与 fail-closed 加固**：确认 `best` 仅存索引、删除不破坏索引、`next`/`cancelled` 持 shared_ptr 保活、3 处 `ReleaseSlotLocked` 调用都在同一 `State::lock` 下；循环的 `sig` 改为 shared_ptr 拷贝、`cancelled.push_back(std::move(sig))`；`patch-winui-runtime.py` 锚点必须唯一、已含 marker 必须完整匹配预期函数体，否则失败且不写入；PCH marker 改 `-lilt-decodepool-shared-owner`。验证：补丁负例测试（缺失/重复锚点、marker 残留但函数体改动均失败不写）、全新生成运行时自动应用且幂等、Windows release 构建成功并重建 PCH；**未做并发压力复现与长期稳定性测试**。

## 2027-01-01 修复 WinUI 图片解码池崩溃

- [~] **[FIX-079] WinUI 图片解码池释放槽位崩溃**：WER 报 `lilt.exe` 16:25:42 `0xc0000005`（偏移 `0xbaa832`），符号化为 Bern 生成的 `DecodePool::ReleaseSlotLocked`；`std::deque` 的 stale waiter 中途 erase 使保存的 `best` 迭代器失效，`next->granted.store` 成释放后使用。改为索引遍历/删除；`scripts/patch-winui-runtime.py` 构建期注入，PCH marker 更新为 `-lilt-decodepool-index`。验证：补丁应用/幂等、`bern build --target windows --release` 成功并重建 PCH、生成运行时含补丁、安装 exe 16:31 更新并重启运行；**未做旧版并发压力复现、未做长期稳定性测试**。

## 2027-01-01 歌词/翻译补全、收藏网关隔离、文件关联缩略图与曲目右键操作

- [~] **[FIX-076] 本地歌词/翻译补全**：本地补歌词优先用 `local_online_links` 的插件与 `remote_id`，失败后回退其余启用网关；本地已有原词但有映射且缺翻译时重新查找，只接受带翻译的结果并按时间戳 ≤1s 合并；下载/导出 LRC 合并翻译为同时间戳两行。验证：新增 5 个后端单测，离线 **198 passed / 4 ignored**、fmt/clippy/deny、Android `cargo check`、Windows `bern check` 与 release 构建通过；隔离实例真实网易云插件实测带映射曲目约 2 秒取得原词+翻译，内嵌仅原文（67 行、无封面）约 8 秒补出翻译与封面；**Android 新 APK 未构建/未真机安装，真机仍是旧构建**。
- [~] **[FIX-077] 收藏网关隔离**：`favorite_gateways` 改为遍历所有启用且声明普通 `favorites` 的网关，并排除 `favorites-as-playlists`，避免选中视频平台时普通音乐源不同步、视频平台收藏进入“我喜欢”；更新单测。验证：离线 **198 passed / 4 ignored**、fmt/clippy/deny；桌面状态仅网易云收藏，Android 真机状态核对到 885 条哔哩哔哩收藏且安装的 `sulafat.bilibili` 为 v0.1.0（无 `favorites-as-playlists` 能力）；**Android 真机需安装新 APK 并把插件升级到仓库 v0.1.1 后复验**。
- [~] **[FIX-078] 文件关联缩略图**：Windows 启动时为 `dev.lilt.player.file` 注册系统媒体缩略图 ShellEx（IThumbnailProvider/IExtractImage）与 `PerceivedType=audio`，只写 HKCU 本应用键，不改默认关联。验证：隔离实例启动后注册表出现两个 ShellEx 键，`IShellItemImageFactory` 256px 取 FLAC 副本为内嵌专辑封面；**Windows 11“详细信息”视图不显示缩略图是系统限制，实测仍显示关联应用图标，仅大/中图标等视图使用缩略图；未实现自定义图标处理器**。
- [~] **[FEAT-057] 曲目右键“在资源管理器中打开 / 删除此文件”**：新增 `reveal_track_file` 与 `delete_track_file`（复用 `trash::move_to_trash`，同步清理曲库、队列、打开列表、本地喜欢/映射），右键与“更多操作”菜单新增两项，删除前确认框。验证：fmt/clippy/离线测试 **198 passed / 4 ignored**、deny、Android `cargo check`、Windows `bern check` 与 release 构建通过；隔离实例 `reveal_track_file` 成功定位文件、`delete_track_file` 将测试副本 `2184.flac` 移入回收站且曲库/队列更新；预览 `vibe_images/sulafat-track-menu-preview.png`、`vibe_images/sulafat-track-delete-confirm-preview.png` **UI 待用户确认**；未在真实曲库删除，未在 Android/Linux 实测。

## 进行中：播放页视觉与二级菜单圆角（用户已确认并提交，2027-01-01）

- **状态**：主界面与播放页二级菜单圆角、强调色选中行、半透明弹层已由用户确认并提交（2027-01-01）；同批提交含 Bern 0.7.4 升级与 FIX-071 音频修复。
- **已完成**：见下方 `[FIX-072]`（播放页信息层级、核心/辅助/音量控制分级、循环四项菜单、音质胶囊、移除四宫格专辑图标、居中空歌词）、`[FIX-073]`（二级菜单圆角 + 强调色选中行 + 半透明亚克力弹层：模式/音质改用 PopoverButton，Windows 12px 圆角+显式半透明弹层、Android 14dp+88% 透明补丁、Linux 原生 15px 圆角）、`[FEAT-055]`（在线曲目专辑按标题/艺术家解析）、`[FEAT-056]`（同一根进度条三态：强调色已播放 / 低饱和强调色已缓存 / 轨道底色未缓存；拖动时间、冻结预览、滑块 28×64→36×80、松手提交；透明原生 Slider 保留真实触控与无障碍）。
- **后续**：本任务已由用户确认并提交；验证命令见 `AGENTS.md` §6.2。Windows 测试版在 `C:\Users\houmu\sulafat-local-2`；未验证边界见下方 FIX-073/FIX-074 记录。
- **未验证/边界**：Android/Linux 只在 `bern check` 级别通过，未真机/模拟器实测；二级菜单：Android 仅校验 0.7.4 生成 Kotlin 的形状 14dp + 容器 88% 透明度补丁及幂等，未编译 APK/真机；Linux 仅核对 libadwaita 1.7.6 CSS（15px 圆角），未原生实拍，Linux 弹层仍为原生主题背景不透明；Windows 的亚克力/圆角依赖生成运行时补丁（0.7.4 下已重新构建并通过原生截图验证）。真实在线流的三态进度条原生显示未实拍；在线专辑解析只用通用 Lua 夹具单测；未做 Linux 原生窗口验证。

## 2027-01-01 发布 v0.4.2-beta2

- [~] **发布 `v0.4.2-beta2`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.2-beta2`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两板块（按自 `v0.4.2-beta1` 起的 commit 生成），汇总 `FEAT-055`/`FEAT-056` 与 `FIX-071`/`FIX-072`/`FIX-073`/`FIX-074`；tag 使用 `v0.4.2-beta2`（与 beta1 同命名规则）。验证：发布准备重跑 fmt/clippy/离线测试 **193 passed / 4 ignored**/deny 通过；未重跑本地打包、`bern check` 与原生/真机测试，CI 产物与发布状态待 tag 推送后构建。

## 2027-01-01 补归档 2026-12-28 历史记录

- [x] **[FIX-075] 补归档并恢复 AGENTS 截断**：从 `72733ed` 恢复 `AGENTS.md` 的完整 `2026-12-29 发布 v0.4.1-alpha.7` 条目与第 1–9 节当前事实（含 Bern 0.7.4 当前事实更新）；将 10 个 `2026-12-28` 历史章节补归档到 `docs/HISTORY.md`，归档切点改为 `2026-12-28` 及更早。验证：10 个标题可在 HISTORY 检索、AGENTS 无截断、`git diff --check` 通过（仅文档变更）。

## 2027-01-01 升级 Bern 依赖到 0.7.4

- [~] **[FIX-074] Bern 0.7.1 → 0.7.4 依赖升级**：`bern = "=0.7.4"`，同步 `lilt/Cargo.lock`、`packaging/windows/{glue,tools}-Cargo.lock`、CI `BERN_VERSION`/步骤名、本地 `.tools/bern-cli`、`scripts/linux-cargo-wrapper.sh` 的固定规则、Android/WinUI 补丁脚本版本说明与 `lilt/vendor/bern-gtk`（0.7.4 + `LazyGrid`/`LazyRow` dispose 补丁与回归测试）；同步当前文档版本说明（`AGENTS.md`、`TODO.md`、`docs/BETA-RELEASE.md`、`docs/ARCHITECTURE.md`）。验证：隔离副本用 crates.io 0.7.4 解析并编译测试 **193 passed / 4 ignored**、fmt/clippy/deny 与 Android target check 通过，`bern build --target windows`（0.7.4 debug）成功，Android `bern eject` 补丁与 versionCode 幂等；本工作树 fmt/clippy/deny/test 与三端 `bern check`（56 components / 3 windows）通过。**未在 Linux 编译 vendored GTK、未构建 Android APK；与并行 UI 改动同批提交（2027-01-01）**。

## 2027-01-01 播放页视觉、控制区与三态进度条重做（用户已确认并提交，2027-01-01）

- [~] **[FEAT-055] 在线曲目点击专辑时按标题与艺术家解析在线专辑**：`lilt-lua` 新增 `search_albums`；后端新增严格的标题/艺术家匹配 `pick_online_album`、同网关解析并取曲目的 `run_online_album_lookup_worker`，`open_album` 对当前在线曲目打开占位专辑页并异步回填 `AlbumLookup`；未知专辑仍报 `unknown_album`。验证：新增 3 条单测，离线测试 **193 passed / 4 ignored**、fmt/clippy/deny 通过；**未用真实网易云/哔哩哔哩账号或真实在线曲目实测**。
- [~] **[FEAT-056] 进度条自绘为已播放/已缓存/尚未缓存三态**：原生 Slider 以 `opacity: 0` 叠在上层保留真实触控与无障碍，底层 `now_seek_bar` 用 1000×80 `ScaleBox` 绘制 `control.track` 轨道、主题强调色已播放段、0.42 透明度缓冲段和胶囊滑块；拖动显示预览时间、冻结进度但滑块由 28×64 放大到 36×80 并跟随拖动，松手才 `seek`；`StreamGate` 统计已下载字节计算缓冲比例。验证：`seek_preview_splits_played_buffered_and_uncached_segments`，离线 **193 passed / 4 ignored**、fmt/clippy/deny、双端 `bern check`（54 components / 3 windows）通过；Windows release 原生拖动实测（拖动显示 3:08、松手跳转并恢复滑块尺寸）；**Android/Linux 实机未验证，真实在线流的三段缓冲未实拍（仅单测与示意）**。
- [~] **[FIX-072] 播放页信息层级、控制区、空歌词与菜单整理**：艺术家/专辑同一行同字体同字号无衬底；核心三键加大、循环菜单/队列缩小为辅助、音量独立；循环按钮为四项原生菜单并删除底部“列表循环”；移除四宫格专辑图标（专辑标题已可点）；音质改为半透明描边胶囊；空歌词区居中显示“暂无歌词”+一行简短说明。验证：fmt/clippy/deny、双端 `bern check`、Windows release 原生截图与 `ui activate` 切换模式通过；预览 `vibe_images/sulafat-now-playing-rework-preview.png`、`vibe_images/sulafat-now-playing-seek-preview.png`、`vibe_images/sulafat-now-playing-mode-menu-preview.png` **主界面与二级菜单圆角均已由用户确认（2027-01-01）并提交**；**Android/Linux 实机未验证**。

## 2027-01-01 播放页二级菜单圆角（用户已确认并提交，2027-01-01）

- [~] **[FIX-073] 播放页二级菜单圆角、强调色与半透明弹层**：循环模式/音质菜单改为 `PopoverButton` 自绘菜单行（静息透明 `Button.menurow`、选中行强调色 0.16 底色 + 强调色文字/图标/勾选，模式/音质变化后自动收起）；移除 `PopoverButton` 不透明背景；Windows 经 cargo shim 构建期给 `FlyoutPresenter` 补 12px 圆角并让 `MakePopover` 使用 alpha 204 的半透明 `surface.raised`（`InAppAcrylic` 在本系统 XAML 运行时实测回退为不透明），固定 PCH KEY 后缀 `-lilt-translucent-popovers`；Android 将 0.7.4 生成 Kotlin 的 `BernMenu`/`BernPopoverButton` 形状改为 14dp 且 `containerColor` alpha 0.88；Linux 使用 libadwaita 原生 15px 圆角与主题背景（未加透明）。验证：fmt/clippy/离线 **193 passed / 4 ignored**/deny、双端 `bern check`（56 components / 3 windows）、Windows 经 shim 的 0.7.4 release 构建与原生截图/`ui activate` 交互通过；**Android 仅校验生成 Kotlin 补丁，未编译 APK/真机；Linux 仅核对 CSS，未原生实拍**；预览三张半透明弹层预览 **用户已确认（2027-01-01）并提交**。

## 2027-01-01 修复 B 站 AAC/M4A 容器声道缺失被误判为 0 声道

- [~] **[FIX-071] B 站 AAC/M4A 被误判为 0 声道**：Symphonia 探测 B 站 DASH `audio/mp4` 时 `codec_params.channels=None`，宿主把它当 0 声道拒绝；`lilt-audio` 改为只拒绝明确的非 1/2 声道，未知时放行并在解码后用实际 `SignalSpec` 复核；`AudioEvent::Error` 同步更新在线播放失败文案；新增 AAC M4A 夹具与两条单测。验证：修复前新单测复现失败，修复后 fmt/clippy/离线测试 **188 passed / 4 ignored**/`cargo deny --offline check` 通过；干净 `HEAD + 本次修复` 工作树的 Windows release 安装后，CLI 实测 B 站音轨约 **1.66 秒**进入 `playing=true`、进度正常推进；**Android/Linux 实机与错误文案注入未验证**。

## 2027-01-01 修复 Android 预发布版本共用 versionCode 导致无法升级

- [~] **[FIX-070] Android 预发布版本 versionCode 递增**：Bern 0.7.1 忽略预发布后缀（`0.4.2-alpha.3`/`0.4.2-beta1` 都是 402，本地 alpha.3 构建为 403），导致 beta1 被安装器判为降级；新增 `scripts/patch-android-version.py` 按 SemVer 预发布序重写生成工程的 `versionCode`（`major*10_000_000 + minor*100_000 + patch*1_000 + rank`，alpha 100+N、beta 200+N、rc 300+N、其他预发布 500+N、稳定 900；`0.4.2-beta1=402201`），`scripts/linux-cargo-wrapper.sh` 在 `bern package` 的 glue 编译时（Gradle 读取前）应用，Android CI 在 `bern package` 后 `--check` 并用 `aapt2 dump badging` 核对 APK。验证：版本映射断言（`alpha.3=402103 < beta1=402201 < rc.1=402301 < stable=402900 < 0.4.3-alpha.1=403101`）、脚本幂等与 `--check` 负例、wrapper 夹具集成、`bash -n`、Python 语法检查、fmt/clippy/离线测试 **186 passed / 4 ignored**/`cargo deny --offline check` 通过；**重建验证（CI run #53077044947 全流程成功）：下载的发布 APK 实测 `versionCode='402201'`、`versionName='0.4.2-beta1'`，`apksigner` 证书 SHA-256 与 release 证书一致，APK SHA-256 `2434e164...`；未在 Android 真机实测覆盖安装（设备未连接 adb），需用户安装确认**。

## 2027-01-01 发布 v0.4.2-beta1

- [~] **发布 `v0.4.2-beta1`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.2-beta1`，刷新 `docs/BETA-RELEASE.md`，CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两板块（按自 `v0.4.2-alpha.3` 起的 commit 生成），汇总 `FEAT-049`/`FEAT-050`/`FEAT-051`/`FEAT-052`/`FEAT-053`/`FEAT-054` 与 `FIX-069`；同步提交并推送插件仓库 `sulafat-plugins` 的 `sulafat.bilibili` v0.1.1 `favorites-as-playlists` 改动。验证：发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo deny --offline check` 均通过；未重跑本地打包、`bern check` 与原生/真机测试，新附注标签创建于升版提交，CI 产物与发布状态待 tag 推送后构建。

## 2026-12-31 Android 紧凑端统一视觉与正在播放改版（用户已确认并提交，2026-12-31）

- [~] **[FEAT-054] Android 紧凑端统一视觉与正在播放改版（已实现并原生预览，用户已确认并提交，2026-12-31）**：贴底播放台（迷你条 + 五等分标签栏、强调色选中胶囊、无悬浮阴影）、统一页头“标题 + 一行摘要”、搜索分类自绘强调色胶囊、专辑/艺术家双列（艺术家紧凑竖排头像卡）、单页隐藏翻页条、音乐库去表头；正在播放紧凑页回到统一画布，280dp 大封面下显示 4 行歌词预览（当前行 + 后 3 行；`Snapshot.lyric_preview`、`has_lyrics_translation`、`has_lyrics_romanization`），曲目信息与工具行下移到进度条上方、进度与播放控件贴底，移除音量键与重复曲目行；右上角 `…` 改为 `PopoverButton`，收纳封面/歌词、翻译、罗马音、歌曲信息，其中「翻译」「罗马音」只在对应歌词轨道存在时显示，点击项后收起；无歌词时只显示大封面，不再有空歌词说明；在线歌词解析新增 `romanization`/`romanLyric`/`romaji`/`rlyric` 轨道并持久化显示开关（`set_lyrics_translation`/`set_lyrics_romanization`）；Android 构建期补丁去掉主窗口自动顶栏，Android palette roles 让状态栏/Scaffold 与画布同色。验证：`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（backend 115、lua 57）、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、双端 `bern check`（52 components / 3 windows）、Android `cargo check`（backend/core/lua）通过；Windows release 以临时 412dp/紧凑断点隔离实例实拍首页/搜索/音乐库/歌单/设置/正在播放（4 行歌词预览、翻译开关、无歌词仅大封面）及深色，并 `ui inspect` 核对 `…` 弹出层条件项；预览 `vibe_images/sulafat-android-native-{light,dark}-preview.png` 与 `sulafat-android-unified-*` 用户已确认（2026-12-31）并提交；**未在 Android 真机/模拟器实测（含顶栏补丁与 palette 角色在真实构建中的显示），未用真实在线插件验证罗马音展示（仅单测/解析），未在 Linux 实测**；细节见 `docs/UI-UX-PLAN.md` §10.5。

## 2026-12-31 按 Lua 源同步远程歌单（用户已确认并提交）

- [~] **[FEAT-053] 按 Lua 源同步远程歌单**：仅从启用且声明 `playlists` 能力的 Lua 网关发现来源，逐源分页同步歌单列表并持久化（失败保留上次缓存），歌单页按 provider 显示名分组；远程歌单详情按需经 `playlistSongs` 刷新曲目、缓存并分页，曲目复用在线播放链路；作者名跳过纯数字账号 ID；新增通用能力 `favorites-as-playlists`，声明该能力的网关不参与「我喜欢」/本地喜欢写回并清理旧缓存；`sulafat.bilibili` v0.1.1 声明该能力，默认收藏夹只进入远程歌单并保留原名，不硬编码在线源。验证：新增 5 个后端单测并扩展 Lua runtime 转发断言，离线 `cargo test --locked --offline --workspace` **185 passed / 4 ignored**（backend 114、lua 57）、fmt/clippy/`cargo deny --offline check`、双端 `bern check`（51 components / 3 windows）、Android `cargo check` 通过；Windows release 构建 + 隔离实例用两个通用 Lua 夹具源验证同步、分组、原生按钮打开远程歌单与详情分页；预览 `vibe_images/sulafat-remote-playlists-preview.png`、`vibe_images/sulafat-remote-playlist-detail-preview.png` 用户已确认（2026-12-31），随本次提交纳入；**未用真实 `sulafat.netease`/`sulafat.bilibili` 登录账号验证，未 Android/Linux 实机验证**。

## 2026-12-31 播放页艺术家可点击并聚合本地与 Lua 在线作品

- [~] **[FEAT-052] 播放页艺术家可点击 → 艺术家页展示本地 + 在线歌曲/专辑**：正在播放页艺术家行改为可点击链接（大/中/紧凑信息区与紧凑底栏）；艺术家页聚合本地曲库与所有已启用的 search-capable Lua 网关：`search`（`types:["artists"]`）按名匹配（归一化、合作分隔符与括号别名拆词）→ `artistSongs`/`artistAlbums` 分页（每页 100、每类最多 10 页，截断提示）并按“网关 + 远端 id”去重异步回填；在线专辑卡片可打开专辑详情经 `albumSongs` 加载曲目，在线歌曲行复用 `play_online_track` 且可从艺术家/在线专辑列表解析；艺术家页为横向滚动专辑条 + 本地/在线歌曲区，无本地作品的在线艺术家也可进入。验证：新增 4 个后端单测，离线 `cargo test --locked --offline --workspace` **180 passed / 4 ignored**（backend 109）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（49 components / 3 windows）、Android `cargo check`（backend/core/lua）通过；Windows release 构建 + 隔离实例加载真实 `sulafat.netease` 插件真实验证：播放页 `now_info.now_open_artist` 点击后显示本地 2 首/2 张 + 在线 589 首/49 张专辑，在线专辑《太阳之子》显示 13 首；预览 `vibe_images/sulafat-artist-link-now-playing-preview.png`、`vibe_images/sulafat-artist-page-local-online-preview.png`、`vibe_images/sulafat-online-album-detail-preview.png` 用户已确认（2026-12-31），已随 `a291db8` 提交并推送；**匿名账号在线取流返回“当前歌曲或音质不可用”，未验证已登录账号播放成功；未在 `sulafat.bilibili`/Android/Linux 实机验证**。

## 2026-12-31 大图封面使用原图、小展示位保留缩略图

- [x] **[FEAT-051] 大图封面改用原图，小展示位保留缩略图**：`AlbumCard`/`RecommendedAlbumRow`/专辑详情使用 `effective_cover` 原图（缺失回退缩略图）；`Snapshot` 新增 `cover_full`/`has_cover_full`，260/300/400/540dp 正在播放大封面使用原图；迷你条 38/46dp、紧凑顶栏 42dp、设置 72dp、艺术家 52dp 与模糊背景继续使用 384/768px 缩略图；在线曲目封面下载后生成 768px 缩略图供小图。验证：新增 `large_cover_slots_prefer_the_original_file` 单测，离线 `cargo test --locked --offline --workspace` **176 passed / 4 ignored**、fmt/clippy/`cargo deny --offline check`、`bern check` 双端通过；release 签名本地 APK（versionCode 403）在真机 `c51fcfa1` 实拍确认首页推荐拼图、本地专辑卡片、专辑详情、正在播放 260dp 封面均显示原图（首页拼图边缘梯度较修复前 tile1 +36%、tile2 +9%、tile3 +10%）；真机正在播放时 `ps` RSS **237,576 KB**、PSS **208,549 KB**，与专辑详情页 RSS 222,728 KB 接近。

## 2026-12-31 修复歌曲行红心大小错位

- [x] **[FIX-069] 歌曲行红心统一且不再被标题压缩**：把 `ContextMenu` 从播放 `Button` 移到行外层 `Stack`，恢复播放按钮在 Row 中的 `weight(1f)`，长标题/副标题改由截断处理；`IconButton.fav` 补 `padding: 10`，让 24dp 红心在 44dp 列内正常渲染而不是被 Bern 默认 16dp 横向内边距挤成约 12dp。验证：`bern eject --target android` 生成 Kotlin 确认 `Modifier.weight(1f)`、`BernPointerEvents` 行外层、`iconButtonFav.padding = 10.0`；离线 `cargo test --locked --offline --workspace` **175 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android` 通过；release 签名本地 APK（versionCode 403）在真机 `c51fcfa1` 升级安装并实拍确认长短标题行、实心/空心红心尺寸对齐，长按菜单与点心切换正常。

## 2026-12-30 桌面在线下载附带同名歌词文件

- [~] **[FEAT-050] 桌面在线下载写入同名 `.lrc` 歌词文件**：本地文件夹下载保存音频后，若网关 `lyrics` 返回非空歌词，原子写入同目录同名 `.lrc`（重名音频 `歌名 (2).flac` 对应 `歌名 (2).lrc`，与曲库同名 `.lrc` 扫描规则一致），失败只在下载提示追加警告；Android SAF 仍走 FEAT-049 的 `Lyrics/` 导出。验证：新增 `download_lyric_sidecar_matches_audio_stem_and_numbered_names` 单测，离线 **175 passed / 4 ignored**、fmt/clippy/`cargo deny --offline check` 通过；**未真实联网下载复测桌面歌词落盘，未 Android/Linux 实测**。

## 2026-12-30 Android SAF 根目录分类目录（Logs/Sulafat Download/Local Music/Lyrics）

- [~] **[FEAT-049] Android SAF 根目录分类目录与日志/歌词导出**：所选 SAF 根目录自动创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`（启动/设置下载目录/扫描时后台确保，复用 runtime 目录复用补丁并串行化 SAF 导出）；日志导出写入 `Logs/`，在线下载写入 `Sulafat Download/`，下载歌词与本地在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过）；已有 SAF 音乐不移动，媒体库仍递归扫描根目录。验证：新增 `saf_layout_and_lyric_sidecar_helpers_match_expected_names` 单测，离线 **174 passed / 4 ignored**、fmt/clippy/`cargo deny --offline check`、Android `cargo check` 通过；**未构建 APK、未在 Android 真机验证**。

## 2026-12-30 发布 v0.4.2-alpha.3

- [~] **发布 `v0.4.2-alpha.3`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.2-alpha.3`，刷新 `docs/BETA-RELEASE.md`，CI 发布正文仅保留本版变更；标签描述按自 `v0.4.2-alpha.1` 起的 commit 生成（仅列「功能更新」「Bug 修复」两板块，缺失板块写“无”，不带入旧版本描述），汇总 `FIX-063`、`FEAT-048`、`FIX-068`；已撤回的 `v0.4.2-alpha.2` 不在发行序列内。验证：升版仅版本/文档与发布说明更新，未重跑构建/测试，新附注标签创建于升版提交，CI 产物待 tag 推送后构建。

## 2026-12-30 在线下载写入网关元数据/封面并修复 Android 导出目录

- [~] **[FEAT-048] 在线下载写入网关元数据、封面与歌词**：下载临时文件上调用网关 `song`/`album`/`lyrics` 取标题/歌手/专辑/专辑艺术家/年份/歌词/封面 URL，经 `download_media`（≤4 MiB）取封面，使用 `lofty` 写 FLAC/OGG Vorbis Comments + PICTURE、MP3/WAV/AAC ID3v2.3、M4A MP4 ilst；元数据或标签失败不阻断保存但提示警告。验证：新增 2 个单测（含无扩展名临时文件），并用本机真实 STARSET FLAC 副本临时探针回读标签/封面；离线 **173 passed / 4 ignored**、fmt/clippy/`cargo deny --offline check`、Android `cargo check` 通过；**未真实联网下载复测、未验证 MP3/M4A 实文件、未 Android 真机确认**。
- [~] **[FIX-068] Android SAF 下载创建并复用 `Sulafat Downloads` 目录**：SAF 下载先构建 `Sulafat Downloads/<歌手 - 歌名>.<ext>` 暂存目录再调用 `export_path` 导出整目录，并用 `bern::files::list` 定位新文件 URI；`scripts/linux-cargo-wrapper.sh` 在 Android glue cargo 调用时运行 `scripts/patch-android-runtime.py` 修补生成的 `BernRuntime.kt` `exportPath` 复用已有目录，CI Android 步骤显式 shim 优先并断言补丁标记。验证：新增 `saf_exported_file_matches_numbered_duplicate_names` 单测、补丁脚本本地副本与 wrapper 集成两次幂等、`bash -n`、Python 语法、Android `cargo check` 通过；**未构建 APK、未 Android 真机验证**。

## 2026-12-30 修复 Linux GTK 崩溃补丁未注入 CI 构建

- [x] **[FIX-063] Linux/Flatpak 实际未用 vendored `bern-gtk`（FIX-054 补丁从未生效）**：Bern `modules::configure` 把生成的 `app/Cargo.toml` 重写为 `[dependencies.bern-gtk]` 分表格式，wrapper 的 `grep '^bern-gtk'` 永不命中，CI 从 crates.io 编译未修补 `bern-gtk v0.7.1`，故 `0.4.2-alpha.1` Flatpak 仍有 `Finalizing BernLazyGrid ... children left` 警告；wrapper 同时匹配两种清单布局并支持 `--manifest-path=`，Linux 构建步骤显式把 cargo shim 放 `PATH` 最前并断言 `[dependencies.bern-gtk]`、`lilt/vendor/bern-gtk` 与 `[patch.crates-io]` 存在。验证：`bash -n`、YAML 解析、本地两种清单模拟注入/幂等通过，CI 0.4.2-alpha.1 日志确认此前未注入；WSL Debian 实测 CI 流程构建成功，`Compiling bern-gtk v0.7.1 (.../lilt/vendor/bern-gtk)`、清单含 `=0.7.1` 与 `[patch.crates-io]`，vendored `bern-gtk` `on_a_display` 回归测试（WSLg）`1 passed`；WSLg 运行应用多轮页面/设置切换 + 正常关窗 `Finalizing`/`CRITICAL` 均为 0，去掉修补的对照构建复现 3 次 `Finalizing BernLazyGrid` 并段错误；**已发布 Flatpak 仍含未修补 bern-gtk，未在 WSL 实际构建 Flatpak bundle，需下次 CI 构建/发版确认**。

## 2026-12-29 Windows 回滚为仅 setup.exe 安装包

- [~] **[FIX-062] Windows 恢复仅 setup.exe 安装包（撤销 FEAT-037）**：`lilt/Bern.toml` 恢复 `installer = "exe"`；CI Windows job 恢复检测/上传 `Sulafat-<version>-windows-x64-setup.exe` 并保留便携 ZIP，移除 MSI 打包、上传与发布说明条目。验证：工作流 YAML 解析与 `bern check --target windows` 通过；本机已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`（6,018,048 字节）与同名 ZIP；**未触发 CI，未安装实测 setup.exe**。

## 2026-12-29 发布 v0.4.2-alpha.1

- [~] **发布 `v0.4.2-alpha.1`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.2-alpha.1`，刷新 `docs/BETA-RELEASE.md`，CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.8` 起的 commit 生成（仅列本版「功能更新」「Bug 修复」两板块，缺失板块写“无”，不带入旧版本描述），汇总 `FEAT-037` 与 `FIX-060`/`FIX-061`。验证：升版仅版本/文档与发布说明更新，未重跑构建/测试，新附注标签创建于升版提交，CI 产物待 tag 推送后构建。

## 2026-12-29 本地歌词查找限流误报修复与收藏同步限流

- [~] **[FIX-060] 在线歌词查找只搜歌曲并加退避重试与错误区分**：`PluginRuntime::search_songs` 传 `types: ["songs"]`，网易/哔哩插件搜索支持可选 `types` 过滤（网易歌词搜索 4 次 cloudsearch 降为 1 次）；`retry_gateway_call` 对 405/406/429/-460、5xx、裸 `Request failed`、`PluginError::Network/Timeout` 最多 3 次退避（700ms/1.8s），歌词搜索分页间隔 300ms；网易插件 `wire.lua` 2xx 空/不可解析响应改抛 `502`、`entry.lua` 405 归为 429，`gateway_error_text` 区分限流/上游异常/无歌词（code 70 立即报无歌词不重试）；在线播放歌词复用同一重试与映射。验证：新增 `local_media_retry_classifies_transient_errors_and_keeps_no_lyrics_immediate`、扩展 runtime 参数与分页匹配单测，离线 **170 passed / 4 ignored**（backend 99）、fmt/clippy/`cargo deny --offline check` 通过，仓库网易插件 live smoke 加载/搜索/歌词返回正常（匿名取流断言失败为既有测试前提）；**未重建 Windows 安装实例实测 405/空响应恢复与重试节奏，未 Android/Linux 实测**。
- [~] **[FIX-061] 打开我喜欢页再同步在线喜欢并加限流**：移除 `scan_plugins` 启动时自动 `start_online_favorites_sync()`，改为进入“我喜欢”页/会话刷新成功时按需同步；收藏同步页间间隔 400ms，并复用 `retry_gateway_call` 退避重试与具体错误提示。验证：离线 **170 passed / 4 ignored**、fmt/clippy/deny 通过；**未在原生窗口实测打开我喜欢页同步与限流节奏**。

## 2026-12-29 Windows 工作流打包改为 MSI

- [~] **[FEAT-037] Windows 安装包改用 Bern 原生 MSI**：`lilt/Bern.toml` `installer = "msi"`；CI Windows job 检测/上传 `Sulafat-<version>-windows-x64.msi`（保留便携 ZIP），发布说明同步改为 MSI 推荐 + ZIP；MSI 无需管理员/UAC，含目录选择向导、文件关联与系统设置卸载。验证：工作流 YAML 校验、Bern 0.7.1 源码核对；本机 PowerShell 环境 `bern package --target windows` 成功产出 `Lilt-0.4.1-alpha.8-windows-x64.msi` 与 zip；未安装测试 MSI、未触发 CI，待下次 tag 或手动 workflow_dispatch 验证。

## 2026-12-29 发布 v0.4.1-alpha.8

- [~] **发布 `v0.4.1-alpha.8`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.1-alpha.8`，刷新 `docs/BETA-RELEASE.md`，CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.7` 起的 commit 生成（仅列本版「功能更新」「Bug 修复」两板块，缺失板块写“无”，不带入旧版本描述），汇总 `FIX-056`–`FIX-059`。验证：升版仅版本/文档与发布说明更新，未重跑构建/测试，新附注标签创建于升版提交，CI 产物待 tag 推送后构建。

## 2026-12-29 拆分持久缓存/传输上限与续传一致性校验

- [~] **[FIX-057] 拆分 48 MiB 持久缓存准入与传输硬上限**：`PERSISTENT_TRACK_MAX_BYTES` 48 MiB 仅管持久缓存准入/预留，`ONLINE_STREAM_TRANSFER_MAX_BYTES` 512 MiB 为传输硬上限；已知超限曲目走 `SessionSpool`，大小未知时写入超限后 `mark_no_store()` 不提交、播放结束后清理；首缓冲上限与下载到曲库同步使用 512 MiB。验证：新增 `oversized_expected_tracks_use_session_spool` 与缓冲断言，离线 **169 passed / 4 ignored**、fmt/clippy、`cargo deny --offline check` 通过；未真实长曲/Hi-Res 或 Android 真机实测。
- [~] **[FIX-058] 续传 ETag/Last-Modified/If-Range 一致性校验**：首次响应记录 ETag/Last-Modified/Content-Length；续传带 `If-Range`（强 ETag 优先，弱 ETag 回退 Last-Modified，无校验器拒绝续传），响应必须 206 且校验器与 `Content-Range`（起止与总长）一致，完成校验已写字节数；不一致/200 直接失败且不截断正在解码的文件。验证：新增 `resume_validators_require_strong_match_and_reject_changed_content` 并扩展续传辅助单测，离线 **169 passed / 4 ignored**、fmt/clippy/deny 通过；未做断流注入/真实 CDN 续传与 Android/Linux 实测。

## 2026-12-29 在线缓存迁移到平台缓存目录（Android 备份瘦身）

- [~] **[FIX-056] Android 备份打包在线缓存**：`cache_root()` 优先 `bern::storage::cache_dir()`（Android 系统 cache 目录、Linux `$XDG_CACHE_HOME/dev.lilt.player`、Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`；`LILT_DATA_DIR` 覆盖时为 `<data>/cache`），`streams/`、`spool/`、`streams/saf/` 全部迁入；启动清理旧 `<data>/streams`、`<data>/spool`；`stream_cache` 对系统清除后缺失/大小不符条目在 lookup/prepare/clear/LRU 自愈并归还 `used_bytes`。验证：新增 4 个单测，离线 `cargo test --locked --offline --workspace` **167 passed / 4 ignored**、fmt/clippy、`cargo deny --offline check`、Android 目标 `cargo check`（`.tools/android-ndk-r30`）通过；**未在 Android 真机验证缓存路径、系统备份排除与旧目录清理，未重新生成 Android 备份确认体积；旧备份不会自动缩小**。

## 2026-12-29 发布 v0.4.1-alpha.7

- [~] **发布 `v0.4.1-alpha.7`**：应用版本 `lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.1-alpha.7`，刷新 `docs/BETA-RELEASE.md`，CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.6` 起的 commit 生成（仅列本版「功能更新」「Bug 修复」两板块，缺失板块写“无”，不带入旧版本描述），汇总 `FEAT-035`/`FEAT-036` 与 `FIX-049`–`FIX-055`。验证：升版仅版本/文档与发布说明更新，未重跑构建/测试，原 tag 移至升版提交并重新推送，CI 产物待 CI 构建完成。

## 2026-12-28 本地曲目在线补全分页匹配修复

- [x] **[FIX-055] 本地曲目在线补全被前 10 条翻唱/Live 结果阻塞**：真实 `sulafat.netease` 搜索中《晴天》前 10 条全是翻唱/伴奏/其他版本、原曲排第 67 条，导致缺封面/歌词的本地曲目提示“没有找到匹配的在线歌词”且不补封面；现在依次尝试标题+歌手、标题+歌手+专辑、标题+专辑、纯标题查询，并按页收集最多 90 条候选后统一严格匹配（原曲后续页可胜出）。验证：新增 `local_media_lookup_pages_past_decoy_results_and_prefers_the_original`、查询候选断言；离线测试 **163 passed / 4 ignored**、fmt/clippy、`cargo deny --offline check` 通过；Windows release 隔离实例真实网易云插件实测《晴天》补全封面与歌词成功（缓存文件已落盘）；未做 Android/Linux 与 `sulafat.bilibili` 实测，仍只补封面/歌词、不回写 ID3。

## 2026-12-28 曲库内容去重（保留 / 移入回收站）

- [~] **[FEAT-036] 扫描曲库检测同内容重复歌曲并可移入回收站（UI 待预览确认）**：同大小文件 SHA-256 分组，默认保留文件名更干净的一首；设置→存储列出重复组与保留/重复标记，支持「保留重复项」（持久化 `kept_duplicate_hashes`）与带确认的「移入回收站」（Windows `SHFileOperationW`、Linux/Unix XDG Trash；Android 仅检测/保留）；删除后更新曲库/队列当前状态。验证：新增 3 个单测、离线测试 **162 passed / 4 ignored**、fmt/clippy、`cargo deny --offline check`、`bern check` 双端 49 components / 3 windows 通过；Windows release 构建 + 隔离实例扫描重复并截图 `vibe_images/sulafat-storage-duplicates-preview.png`，CLI `remove-duplicates` 实测移入回收站成功；未点击 UI 确认弹窗按钮、未 Linux 实机/Android SAF 验证；**UI 待预览确认**。

## 2026-12-28 Linux 目录本地化与 Flatpak 打包修复

- [x] **[FIX-051] Linux 默认音乐目录跟随 XDG 本地化目录**：`default_music_folder` 依次解析 `XDG_MUSIC_DIR` → `user-dirs.dirs` 的 `XDG_MUSIC_DIR`（展开 `$HOME`/`${HOME}`、忽略 `$HOME/` 禁用项）→ `$HOME/Music`，优先已存在目录，`LILT_LIBRARY_DIR` 仍优先；新增单测。验证：离线 `cargo test --locked --offline --workspace` **159 passed / 4 ignored**、fmt/clippy、`cargo deny --offline check`（上游 duplicate 警告）、`bern check --target windows` 49 components / 3 windows；未在 Linux 桌面/Flatpak 实机验证。
- [~] **[FIX-052] Flatpak 默认命令/GUI 入口与托盘权限**：`/app/bin/sulafat` 链接到 GUI，`command: sulafat`、桌面 `Exec=sulafat %U`，保留 `/app/bin/lilt` CLI；增加 `org.kde.StatusNotifierWatcher` talk 与 `org.kde.StatusNotifierItem-2-1` own 权限。验证：YAML 解析通过；未构建 Flatpak、未 Linux 实机验证桌面启动与托盘。
- [~] **[FIX-053] Flatpak 升级 GNOME 50 runtime**：`org.gnome.Platform/Sdk` 48 → 50（48 已 EOL），CI 安装与发行说明同步。验证：YAML 解析通过；未实际构建，需 CI 验证 SDK 50。
- [~] **[FIX-054] Linux Flatpak SIGSEGV（Bern GTK 延迟销毁 UAF）**：根因是 `bern-gtk` `LazyGrid`/`LazyRow` 的 `dispose()` 未解除已移入 `DEFERRED_QUEUE` 的子控件，父容器 finalize 后队列访问失效 parent 指针；仓库 vendoring 修补版 `lilt/vendor/bern-gtk`（`dispose()` 清理 `first_child()` 残留子控件，`DeferredItem` 强引用与 1.2 ms/frame 分片未改，并带上 `faulty_server` 测试夹具）与回归测试 `cleanup_drained_rows_are_unparented_when_parent_destroys_before_idle`（模拟 on_cleanup 已 drain built、GLib idle 未执行时销毁父/网格）注册到 `on_a_display()`，由 `scripts/linux-cargo-wrapper.sh` 注入 `[patch.crates-io]`。验证：shim 注入/幂等与 Android 不注入模拟、`bash -n`、`cargo metadata` 实测解析到本地 vendor `bern-gtk 0.7.1 source=null`、`rustfmt --edition 2024 --check`、Bern pin 未改；**GTK 回归测试需 display/Xvfb 未在本机运行，未在 Linux/Flatpak 实机复测，需触发 CI 构建 GTK**。

## 2026-12-28 设置新增「网络」分区

- [x] **[FEAT-035] 设置新增网络分区并迁移 Fake-IP 开关**：`SettingsSection::Network`、总览「网络」卡片（副标题仅「代理」）、二级网络页承载「代理与 Fake-IP」说明与开关，存储页移除该分组；验证：预览经用户确认、Windows release 构建 + 隔离实例点击实拍、fmt/clippy、离线测试 **158 passed / 4 ignored**、Android check、`bern check` 双端、`cargo deny --offline check` 通过；未在 Android 真机复测。

## 2026-12-28 在线播放流式下载断点续传

- [~] **[FIX-050] 在线播放中途断流 Range 续传重试**：`stream_online_media` 对可重试传输错误保留前缀并以 `Range` 续传（校验 206/Content-Range），最多 3 次；`stream_online_to_file` 传输错误最多重跑 3 次；本地错误/HTTP 状态/取消不重试；验证：真实 CDN 实测 Range 206、10 首下载成功，fmt/clippy、离线测试 **158 passed / 4 ignored**、Android check、cargo deny 通过；未复现 10054 本身与原生播放中断流注入验证。

## 2026-12-28 修复 Android 在线请求证书加载

- [~] **[FIX-049] Android 系统根证书按 PEM 解码**：`parse_certificates` 解析 PEM 证书块并回退原始 DER，Android `platform_root_ders` 正确解码 `cacerts/*.0` 系统根证书，修复 `host.http` 全部失败导致插件会话/搜索显示“上游请求失败”；验证：新增单测、fmt/clippy、离线测试 **157 passed / 4 ignored**、Android `cargo check`、`cargo deny check` 通过；未在 Android 真机验证在线请求恢复。

## 2026-12-28 发布 v0.4.1-alpha.6

- [~] **发布 `v0.4.1-alpha.6`**：`lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 升至 `0.4.1-alpha.6`，刷新 `docs/BETA-RELEASE.md`；汇总 `FEAT-033`/`FEAT-034` 与 `FIX-034`–`FIX-047`。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **156 passed / 4 ignored**、`cargo deny check`、Android `cargo check`、双端 `bern check` 通过、Windows 本机 live HTTPS 冒烟通过；本次发布仅版本/文档变更，未重跑本地打包与原生/真机测试，CI 产物待 tag 推送后构建。

## 2026-12-28 Bug 修复、需求补齐与安全审计整改

- [~] **[FEAT-033] 存储页缓存/下载上限与 SAF 导出设置（UI 待预览确认）**：在线缓存上限 Picker（256 MB–4 GB）与运行时生效、占用文案、清理在线缓存；Android SAF「下载与缓存导出文件夹」选择/清除（下载与错误日志导出优先写入该目录）；Fake-IP 开关入口；新增协议/命令/持久化与 `stream_cache` 运行时配额/清理单测。验证：离线测试、clippy、Android `cargo check`、双端 `bern check` 通过；未原生窗口/真机实测。
- [~] **[FEAT-034] 本地缺失封面/歌词在线自动补全（Windows 网易云已实测；其他平台/网关未实测）**：播放缺封面或歌词的本地曲目时后台严格匹配并下载封面/歌词，缓存到 `covers/online_local_*` 与 `lyrics/online_local_*.json`，扫描/启用 Lua 时恢复，关闭 Lua 隐藏。验证：离线测试/clippy；FIX-055 后 Windows 隔离实例真实 `sulafat.netease` 补全成功；未做 Android/Linux 与 `sulafat.bilibili` 实测。
- [~] **[FIX-034] 在线喜欢翻页**：按 100/页翻页同步全部在线喜欢（最多 50 页去重）；验证：编译/离线单测，未真实账号 >100 首实测。
- [x] **[FIX-035] 每日推荐四类板块补齐**：冷启动与缺失分类从加权池补齐四类，缓存校验四类齐全；验证：离线单测通过，未原生界面复查。
- [~] **[FIX-036] 在线歌词/封面严格匹配**：精确标题优先、歌手冲突/时长差 >10 秒拒绝，封面取自同一匹配条目；验证：扩展单测通过，未真实联网回归。
- [~] **[FIX-037] 本地曲目隐藏下载按钮（UI 待预览确认）**：三种正在播放布局仅在在线曲目显示下载；验证：`bern check`。
- [~] **[FIX-038] Android 我喜欢行布局修复（UI 待预览确认）**：收藏/更多按钮固定宽度列；验证：`bern check`，未真机复测。
- [~] **[FIX-039] Android 错误日志导出到 SAF**：优先写入已选 SAF 下载/导出文件夹（回退媒体库 SAF 文件夹），提示可见路径；验证：Android/bern check；未真机验证。
- [x] **[FIX-040] 安全审计 H-1/L-1 DNS 固定与预检**：Windows/Android/Linux 直连改为一次解析校验后固定 IP + rustls（系统根证书、原始域名 SNI/证书校验）；静态系统代理/PAC 保留平台代理路径；`app_https_get` 恢复 DNS 预检；验证：离线测试/clippy/Android check、Windows 本机 live HTTPS smoke status=200 通过；未测平台代理/Android/Linux 真机。
- [x] **[FIX-041] 安全审计 M-1 凭据头域隔离**：敏感头仅发往插件首个显式网络主机所属 registrable domain，跨域剥离 `CROSS_ORIGIN_STRIP_HEADERS`；验证：单测通过。
- [~] **[FIX-042] 安全审计 M-2 显式 Fake-IP 策略（UI 待预览确认）**：默认拒绝；存储页开关放行 198.18.0.0/15；`LILT_FAKE_IP_POLICY`/`LILT_FAKE_IP_RANGES` 显式 CIDR；移除环境代理/网卡自动授权；硬拦截私网等；验证：策略单测通过；未原生/真机实测。
- [x] **[FIX-043] 安全审计 M-3 公共后缀表扩充**：新增常见 gTLD/两级 ccTLD/免费托管域与 `registrable_domain`；验证：单测通过。
- [x] **[FIX-044] 安全审计 L-1 插件商店完整性校验**：store tree blob SHA-1 校验 manifest 与每个下载文件；验证：store 单测通过；仍无签名/tag pinning。
- [~] **[FIX-045] 安全审计 L-2 控制台输入上限与 Android 清单核对**：Lua 控制台输入 ≤64 KiB；确认仅 MainActivity launcher 导出、无控制台 Intent 入口；验证：编译/清单核对。
- [~] **[FIX-046] 安全审计 L-3 下载流式落盘与安全持久化**：在线下载流式写临时文件+同步+原子替换；`state.json`/推荐/插件存储同步原子替换且失败不删旧文件；验证：离线测试/clippy；未崩溃注入/真实在线下载实测。
- [x] **[FIX-047] GitHub Release 发布说明改版**：发布正文拆为「功能更新」「Bug 修复」两个板块并更新本轮修复/功能与过时边界描述，删除“各平台成熟度不同，请按下方说明选择包；”；验证：文本编辑，未触发 CI。
- [x] **[FIX-048] rustls 弃用警告修复**：HTTP TLS 配置改用 `builder_with_provider` + 显式 ring provider（仅 provider 构造处 `#[allow(deprecated)]`），消除 CI 弃用警告；验证：fmt/clippy、根证书加载单测与 Windows live HTTPS 冒烟 status=200 通过。

## 2026-12-28 工作区与文档整理

- [x] **[FIX-033] 文档与工作区清理**：逐轮历史/旧基线归档到 `docs/HISTORY.md`；AGENTS.md/TODO.md 精简为当前事实与任务并修正过时结论；删除旧版 `BETA-RELEASE` 归档、历史 artifacts 截图、本地 `artifacts/release/` 与旧 `vibe_images/` 预览；历史压缩为单个初始提交。验证：仅文档与文件整理，未改代码，未重跑构建测试。

## 已发布基线（v0.4.1-alpha.5，2026-12-27）

- [x] **发布 `v0.4.1-alpha.5`**：`lilt/Bern.toml`、CI 默认 `version`、`scripts/build-windows-beta.ps1` 默认 `-Version` 均为 `0.4.1-alpha.5`；汇总 `FEAT-026`–`FEAT-032` 与 `FIX-029`–`FIX-032`。验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **151 passed / 4 ignored**、`cargo deny check`、`cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core` 通过；未重跑本地 bern check/打包与原生在线缓存实测，CI 产物在 tag 推送后构建。

## 当前任务

### A. 在线能力与插件

- [x] 外部 Lua 插件接入（`sulafat.netease` / `sulafat.bilibili` 独立仓库）：公开搜索、歌词、取流、按会员等级封顶的音质选择、Mock/Gateway 多平台登录选择、受限 HTTPS `host.http`（Windows WinHTTP / Android JNI / Linux rustls）、网络授权弹窗、插件商店、插件卸载、Lua 控制台。
- [x] 在线播放边下边播（约 10 秒预缓冲）与完整缓存秒开（FEAT-027）；在线流缓存治理 V1（FEAT-032：稳定键、sidecar、配额、LRU、租约、取消、Spool、恢复清理）。
- [~] **真实账号与联网回归**：真实 VIP/SVIP 音质提升与会员识别仅有离线单测/探针；真实扫码登录、插件商店下载安装、检查更新、本地无歌词歌曲的在线歌词查找未做全量真实联网回归；写入类操作（歌单/收藏/评论/推荐/一起听等）未接 UI。
- [ ] 登录入口扩展：把插件已实现的短信/密码登录与导出 Cookie 接到账户页。
- [~] 本地歌曲自动补全封面与歌词（保守匹配、拒绝翻唱/钢琴版、本机缓存；关闭插件后隐藏匹配媒体）：已落地 FEAT-034/FIX-036/FIX-055，播放本地曲目缺封面或歌词时后台在线补全并缓存，关闭 Lua 隐藏；**Windows 真实网易云已实测；Android/Linux 与 `sulafat.bilibili` 未实测，未做全库批量预取**。
- [ ] 在线歌词/封面来源回退（如第三方源）的 Rust 原生 HTTP 客户端、限流/超时/重试/取消与缓存；保持「关掉插件 = 纯本地播放器」：中止在途请求、清空在线列表并断言零请求。
- [~] Lua 插件宿主超时/并发：单次 call 有预算/墙钟与 VM 重建，但 `scan_plugins` 仍在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`，无独立 worker/崩溃隔离。
- [~] 流缓存 V1 仅单测与编译验证，待原生窗口/真实在线音源实机复核（首播、缓存秒开、切歌取消、配额驱逐、租约释放删除时序、Android `statvfs`）；缓存目录已迁平台 cache 目录（FIX-056），持久准入/传输上限已拆分（FIX-057），续传已加 ETag/If-Range 校验（FIX-058），均待真机与断流注入复核；仍缺队列内在线曲目跨重启续播。

### B. 原生体验收口

- [x] 队列/歌单拖拽排序、队列与歌单分页（50 首）、删除歌单二次确认、全量歌词跟随与点击跳转、歌词三层视觉状态与居中滚动（FEAT-029）、专辑/艺术家分页（30 张）、曲目行收藏与“加入播放队列/歌单”菜单、确定性每日专辑推荐卡片（FEAT-030）、队列跨会话持久化（FEAT-031）。
- [ ] 歌单补充：从搜索/曲库多选加入、说明编辑；当前有“加入当前播放/曲目行加入歌单”。
- [ ] 搜索 `All` 页面只显示部分结果、无独立“查看全部”分页（各分类 tab 可看）。
- [ ] 队列虚拟化与“原始顺序/加入顺序”排序恢复；当前仅按歌曲名/歌手名排序，无清空队列按钮。
- [ ] 翻译合并歌词、逐字 YRC/TTML。
- [ ] 键盘快捷键（空格播放/暂停、Ctrl+K 搜索等）；键盘焦点与 UIA 审计；100%/125%/150% 多尺寸截图矩阵；窗口最小宽度与右侧队列同时打开时的极端布局测试。
- [ ] 推荐与列表的更多排序/策略（推荐已含本地行为评分与队列意图，可继续扩展冷启动与排除项 UI；加入“最近加入”首页区块可选）。
- [ ] 正在播放页/compact 布局的 Android 真机实拍与手感验收（歌词滚动动画也需原生窗口/真机复核）。

### C. 引擎、持久化与性能

- [ ] 曲库索引缓存（按 mtime/大小增量）——当前每次启动都重新解析标签；扫描取消与进度百分比。
- [x] 封面两级持久化缩略图（384/768px，2 个后台 Worker 有界调度、当前/相邻页优先、切页取消）与专辑聚类/分页；原图不再进入列表 UI。
- [~] 缩略图缓存清理策略（LRU）：已由 FIX-109/110 与 FEAT-068 实现（磁盘默认容量 64 MiB、48 MiB 触发/40 MiB 目标，16 MiB 内存层低水位 8 MiB，容量可在设置→存储调整，2～4 个解码 worker）；未原生/真机实测，UI 预览待确认；启动/空闲/连续播放后的 Working Set 与 Private 曲线仍为单点读数，需设内存/包体门禁。
- [x] 队列、来源、当前索引与播放模式跨重启持久化（FEAT-031）；`state.json` 已保存收藏/时间/最近播放/歌单/音量/外观偏好/上次扫描文件夹/在线音质/插件开关与授权/账户网关/退出最小化/无边框窗口。
- [ ] 设置持久化补全：当前页/分页与推荐权重重启后不保留（按需增加）；补充重启持久化回归单测。
- [ ] 播放格式矩阵（M4A/AAC/OGG/Opus 实听）、音频设备切换/独占/错误恢复；`seek` 边界与循环模式在结尾处的行为。
- [ ] 全库扫描时同时重建多份 `album_entries` 的性能优化；艺术家分组每页重建；缓存派生列表。

### D. 发行工程

- [x] 跨平台 CI（`.github/workflows/multiplatform-beta.yml`）：Windows x64 setup/zip、Linux x86_64/arm64 deb/flatpak/tar.gz、Android arm64 APK（v0.3.2 起 release 签名）；`v0.4.2-beta1` 已由 CI run #53077044947 全流程构建发布；最新 `v0.4.3-alpha.1` 发布准备完成（tag `v0.4.3-alpha.1`，CI 产物待 tag 推送后构建）。
- [~] Windows 安装器：保持/恢复 Bern 原生 `setup.exe`（`lilt/Bern.toml` `installer = "exe"`），Windows 工作流产出/上传 `Sulafat-<version>-windows-x64-setup.exe` 并保留便携 ZIP（撤销 FEAT-037 的 MSI 切换，FIX-062）；本机已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`，待 CI 构建与安装测试验证。
- [ ] 在另一台干净 Windows 机器与 Android 真机安装运行验证（当前仅开发机隔离数据目录+夹具库与 CI 构建）。
- [ ] Windows 代码签名与 SmartScreen；更新元数据 Ed25519 签名（自动检查/后台下载/确认安装与 SHA-256 校验已实现，见 2027-01-02 FEAT-062）。
- [ ] 将页面/冒烟测试进一步自动化；若脚本或产品再改，重跑 `scripts\build-windows-beta.ps1` 并更新 `docs/BETA-RELEASE.md` 的校验和/大小/结果。

### E. 等待用户决定

- [ ] **外观 DPI 缩放**：Bern 0.7.1 无运行时 UI 缩放/字号缩放 API，系统 DPI 已自动跟随；是否接受仅“跟随系统”或改用分页/重载方案。
- [ ] **播放引擎**：当前为本机 Rust 引擎（Symphonia 解码 + rubato 重采样 + cpal 输出），在线插件解析后走同一引擎；是否更换。

### F. 在线缓存 P1 / P2（未开始）
