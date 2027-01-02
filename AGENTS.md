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
- 历史轮次记录只追加、不改旧编号含义；为避免上下文膨胀，`2026-12-28` 及更早的逐轮记录已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，本文件只保留最近一轮记录与当前事实。
- **UI/UX 变更标准流程**：任何 UI/UX 修改都必须**先生成渲染图/预览图给用户确认效果**，效果确定后再合并（提交/合入）；未确认前不得合并或视为定稿，只能保留在工作树草稿中并标注“待确认”。
- **提交前代码质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，任何更改提交前必须运行并全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录下使用 `.tools` 工具链，依赖 `lilt/deny.toml`）；任一项失败不得提交。**上游告警例外**：仅由上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate` 等）可作为例外如实记录、不阻塞提交；本仓库自身代码的 warning/错误不可例外。
- **发行标签描述约定**：tag 描述只列本版本的「功能更新」「Bug 修复」两个板块；内容以自上一个发行 tag 以来的 commit 为准；没有内容的板块写“无”，不要把之前版本的描述带入新版本。
- **版本迭代规则（2027-01-02 起）**：新功能发布使用 `-alpha.N`，只修 bug 的发布使用 `-beta.N`。进入新的功能周期时把版本号第三段 +1 并从 `alpha.1` 开始（如 `0.4.2-beta3` → `0.4.3-alpha.1`）；同一周期继续发新功能只递增 `alpha.N`；进入修复阶段后沿用当前第三段版本号，从 `beta.1` 起递增（如 `0.4.3-beta.1`）；`beta` 之后若再新增功能，第三段 +1 并重新从 `alpha.1` 开始。tag 名使用 `v<version>`，必须与 `lilt/Bern.toml`、CI/本地打包默认版本和发布说明一致；含新功能的发布不得只标 beta，仅修 bug 的发布不得标 alpha。

+## 2027-01-02 发布 v0.4.3-alpha.2

**新增功能**
- 无（发布准备：按「新功能 → alpha、修 bug → beta」规则，仍处于 `0.4.3` 新功能周期；自上一发行标签 `v0.4.3-alpha.1` 后新增 `FEAT-068`/`FEAT-069`/`FEAT-070`，版本从 `0.4.3-alpha.1` 递增为 `0.4.3-alpha.2`；应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.3-alpha.2`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留「功能更新」「Bug 修复」两个板块，内容按自 `v0.4.3-alpha.1` 起的 `FEAT-068`–`FEAT-070` 与 `FIX-109`–`FIX-115` 汇总；Android versionCode 403102，高于 `v0.4.3-alpha.1` 的 403101）。

**修复**
- 无（验证口径：本次仅版本号、CI 默认值/发布说明、本地打包参数与文档变更，未改 Rust 代码；发布准备未重跑 cargo 构建测试/`bern check`/Android `cargo check`，功能轮次已验证 `cargo fmt --all --check`、离线 `cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **301 passed / 6 ignored** 与 `cargo deny --offline check`；tag `v0.4.3-alpha.2` 推送后由 CI 构建发行包，未在本地重跑完整打包、原生或真机测试）。


## 2027-01-02 封面缓存治理 P1a/P1b/P2（单测与静态检查通过，未原生/真机实测）

**新增功能**
- [FEAT-070] 封面/在线缓存缺少可查询的元数据索引 → 新增 `lilt/lilt-backend/src/cover_cache.rs`：`covers/cover-index.json` 按需记录在线原图的 key、相对路径、大小、最后访问 Unix 秒与清理状态（`present`/`evicted`）；`OnlineCovers` 提供 touch/note_saved/trim 与磁盘对账，淘汰时把状态写为 `evicted`、下次加载清理过期记录；所有写入走临时文件原子替换；`thumb_cache::forget_original` 在原图被淘汰时同步移除其派生缩略图与内存条目（影响范围：`lilt/lilt-backend/src/{cover_cache.rs,thumb_cache.rs,lib.rs}`；验证口径：`index_tracks_key_path_size_access_and_cleanup_state`、`evicting_an_original_forgets_its_thumbnails`、`index_save_is_atomic_and_contains_no_stale_evicted_entries_after_reload` 单测通过；缩略图 LRU 仍保留自身 mtime 策略，未原生/真机实测）。

**修复**
- [FIX-113] P1a 内嵌封面只增不减且原扫描无法证明完整（`WalkDir` 错误被忽略、空目录/根缺失与 worker 异常也可能得到 `Ok`） → 新增 `ScanOutcome { tracks, complete }`：本地 `WalkDir`/元数据错误、音频 worker join 失败、SAF 失败、空结果均标记不完整；只有完整且非空的扫描在 `apply_scan` 合入 `opened_tracks` 并重建视图后才调用 `reclaim_embedded_cover_orphans`；`cover_cache::plan_embedded_orphans` 只处理无前缀 16/64 位 hex 封面（在线前缀、非 hex、缩略图绝不触碰），live 集合取自最终 `library`，孤儿首次发现时间写入 `covers/cover-orphans.json`，默认保留 7 天（`EMBEDDED_ORPHAN_GRACE_SECS`）后删除并清理派生缩略图；同图多曲共享仅在最后无引用时回收（影响范围：`lilt/lilt-backend/src/{cover_cache.rs,lib.rs}`；验证口径：`embedded_orphans_use_first_seen_ledger_and_never_touch_online_files`、`complete_scans_reclaim_orphaned_embedded_covers_and_incomplete_ones_do_not`、`empty_or_missing_folders_do_not_report_a_complete_scan` 单测通过；**未构建原生应用、未 Android/Linux 真机实测异步 UI 读取与 7 天保留期行为**）。
- [FIX-114] 在线原图（`online_*`/`artist_online_*`）无上限且缺失后无法自动重拉 → `cover_cache::OnlineCovers` 采用独立预算（默认 128 MiB、`LILT_ONLINE_COVER_CACHE_LIMIT_MB` 可覆盖，3/4 触发、5/8 目标），按最后访问时间淘汰并保留最近使用文件；当前播放、在线专辑详情、艺术家页封面及头像作为 protected 不淘汰；`cover_media_source`/`cover_full_source` 在构建快照时记录访问时间，`wake` 每 5 秒最多维护一次并清理失效内存引用（本地曲目 `online_cover`、在线专辑 `cover_path`、`online_track_cache.cover_path` 等）；缺失时在线曲目/在线专辑/艺术家头像与专辑封面按 60 秒冷却重新下载（新增 `PlayCover`/`ArtistAvatar` 事件与后台线程），离线失败静默降级为无封面；旧缓存文件缺失时不展示旧路径（`effective_cover`/`online_album_card`/专辑详情过滤 `is_file`）（影响范围：`lilt/lilt-backend/src/{cover_cache.rs,lib.rs}`；验证口径：`trim_evicts_least_recently_used_online_originals_to_target`、`trim_keeps_recently_used_and_protected_covers`、`trim_never_evicts_the_most_recently_used_file_and_handles_missing_root`、`missing_online_cover_refs_are_cleared_and_existing_ones_survive`、`missing_online_album_cover_triggers_one_retry_attempt_and_degrades_offline` 单测通过；**未原生/真机实测真实在线封面下载、重拉与离线降级**）。
- [FIX-115] 封面缓存键依赖 `DefaultHasher`（跨工具链不稳定、64 位较弱），已存在缓存文件被无条件复用（损坏后永久保留），旧 16 hex 在线键缓存无清理 → `cache_cover` 改用内容 SHA-256（64 hex），`local_media_cache_key`/`artist_avatar_cache_key`/`artist_album_cover_key` 改用长度前缀 SHA-256（在线封面/歌词共享稳定键）；`write_file_atomic`/`save_cover_file`/`cache_cover` 对已存在文件校验大小与完整字节，不一致或损坏时原子重写，save 时移除同 key 的旧扩展名文件；启动时清理旧 16 hex 在线封面与 `lyrics/online_local_<16hex>.json`，新 64 hex 与内嵌封面不动（影响范围：`lilt/lilt-backend/src/{cover_cache.rs,lib.rs}`；验证口径：`cover_and_online_cache_keys_use_stable_sha256`、`corrupt_cover_cache_files_are_rebuilt_instead_of_reused`、`sha256_keys_are_stable_and_known`、`legacy_sixteen_hex_online_keys_are_purged_but_new_keys_and_embedded_stay` 单测通过；**未原生/真机实测**）。

本轮整体验证：离线 `cargo test --locked --offline --workspace` **301 passed / 6 ignored**（backend 213 + 2 ignored、audio 7、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored；因 DSH 沙箱拒绝写工作区 `target`，测试使用临时 `CARGO_TARGET_DIR`）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 通过；`cargo deny --offline check` 在 danger-full-access 下复跑通过（`advisories ok, bans ok, licenses ok, sources ok`，仅上游依赖 `duplicate` 告警）；**未构建/启动原生应用，未在 Windows/Linux/Android 实机验证扫描完整态、孤儿 7 天账本、在线封面 LRU/重拉、旧键清理与离线降级；仅后端/缓存模块变更，无 UI 变更**。


## 2027-01-02 封面与在线歌词缓存迁到平台缓存目录（P0，单测/静态检查通过，未原生/真机实测）

**新增功能**
- 无。

**修复**
- [FIX-112] `covers/`（含所有原图与缩略图）和 `lyrics/online_local_*.json` 仍在数据目录，MIUI 备份会打包这些可再生缓存（用户备份实证：`ef/lilt/covers` 156.8 MB / 300 个文件，其中缩略图 39.1 MB / 78 个） → 新增 `covers_root()` / `lyrics_cache_root()`，均基于 `cache_root()`；所有封面读写（`cache_cover`、`find_cover_file`、`save_cover_file`、`online_fetch_cover`、`thumb_root`）与 `local_online_lyric_path` 改用缓存根；`migrate_legacy_cache_dirs` 启动时清理旧 `<data>/streams`、`spool`、`covers`、`lyrics`（不迁移旧缓存；均为可再生成数据：内嵌封面由扫描重建、在线封面/在线歌词联网重新获取，原音频文件不受影响）；`LILT_DATA_DIR` 隔离实例仍落在 `<data>/cache`，测试同样使用临时目录的 `cache/`（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `cover_and_online_lyric_caches_use_the_cache_root` 并更新 `legacy_cache_dirs_are_removed_when_cache_moves` 单测；离线 `cargo test --locked --offline --workspace` **284 passed / 6 ignored**（backend 196 + 2 ignored）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）、`bern check --target windows`/`--target android`（56 components / 3 windows）通过；**未构建/启动原生应用，未在 Android/Linux 真机验证 cacheDir 写入、系统清缓存后的重扫/重拉与备份排除**；P1a 内嵌封面孤儿回收、P1b 在线原图 LRU、P2 缓存元数据/哈希迁移、P3 内嵌封面按需重提均未做，原因与验收见 `TODO.md`）。

## 2027-01-02 喜欢同步去重（单测与静态检查通过，未原生/真机实测）

**新增功能**
- 无。

**修复**
- [FIX-111] 本地没有红心但在线已经喜欢/收藏时，本地点红心会再次写在线：网易云重复请求 `/api/song/like` 的 `like=true` 刷新“最近喜欢”排序，哔哩哔哩重复 `add_media_ids` 重新进默认收藏夹；取消喜欢也可能重复写 → 宿主在本地已有在线喜欢记录时直接建立 `local_online_links` 并沿用原在线收藏时间、不再调用插件写入；在线状态未知时先通过新增的可选插件能力/操作 `favoriteState` 查询是否已喜欢/收藏，已在目标状态则不调用 `setFavorite`，只在本地补关联/清理镜像并区分反馈文案；查询失败时不猜测、不写在线，旧插件未声明能力则回退为原有直接写入；后台 worker 返回 `changed` 标记是否实际写入。两个插件都实现 `favoriteState`（网易云查喜欢 ID 集合、B 站查默认收藏夹 `resource/ids`），并让 `setFavorite` 自身幂等（服务端状态与目标一致时直接成功、不发写请求），插件版本 `sulafat.netease` 0.2.2 → 0.2.3、`sulafat.bilibili` 0.1.2 → 0.1.3（影响范围：`lilt/lilt-backend/src/lib.rs`、`docs/LAZER-LUA-REFERENCE.md`、`docs/PLUGINS-NETEASE.md`、`../sulafat-plugins/plugins/sulafat.netease/{manifest.json,entry.lua,ncm/catalog.lua}`、`../sulafat-plugins/plugins/sulafat.bilibili/{manifest.json,entry.lua,bili/catalog.lua,README.md}`、`../sulafat-plugins/AGENTS.md`；验证口径：新增 `favorite_state_skips_writes_when_online_already_matches`、`local_favorite_sync_checks_online_state_after_search`、`local_favorite_links_known_online_like_without_syncing` 三个后端单测，覆盖已喜欢/已取消跳过写入、状态不同仍写入、旧插件回退、状态查询失败 fail-closed、本地关联与在线时间沿用；在仅含本次改动的干净 worktree 中离线 `cargo test --locked --offline --workspace` **268 passed / 6 ignored**（backend 180 + 2 ignored），`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）通过；用临时 lilt-lua 测试加载两个真实插件，`describe` 声明 `favoriteState` 且未登录调用返回 401 错误而非“不支持操作”（临时测试随后删除）；**未用真实账号联网验证喜欢/取消写入与排序，未构建/启动原生应用，未在 Android/Linux 实机验证**）。

本轮整体验证：在仅含本次改动的干净 worktree 中离线 `cargo test --locked --offline --workspace` **268 passed / 6 ignored**（audio 7、backend 180 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）通过；**未构建/启动原生应用，未在真实账号或 Android/Linux 实机验证喜欢同步**。

## 2027-01-02 缩略图缓存参数细化、内存层与容量设置（单测/静态检查通过；UI 预览待确认；未原生/真机实测）

**新增功能**
- [FEAT-068] 缩略图每次显示都要重新读盘并由引擎解码，缺少应用侧内存层 → `lilt/lilt-backend/src/thumb_cache.rs` 新增内存 LRU 缓存（编码后的 PNG 字节，默认容量 16 MiB；超限时淘汰最久未用条目到低水位 8 MiB，刚插入/使用的条目不自淘汰）；缩略图生成成功即写入（`remember`），通过 `bern::files::serve` 注册 `lilt-thumb:` scheme 供 `Image` 视图在内存中解码：首次从磁盘读取并回填内存，之后命中内存；磁盘 LRU 淘汰文件时同步移除对应内存条目；`cover_media_source` 让缩略图 `MediaSource` 改走 served URL，原图仍为 file URL（影响范围：`lilt/lilt-backend/src/thumb_cache.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：`memory_cache_evicts_lru_entries_down_to_low_water`、`memory_cache_never_evicts_the_entry_just_inserted`、`memory_cache_ignores_empty_and_oversized_entries`、`served_urls_round_trip_only_for_thumbnail_paths`、`served_bytes_use_memory_after_the_first_disk_read` 单测通过；**未构建原生应用，未在 WinUI/Linux/Android 实机验证 served 图片显示**）。
- [FEAT-069] 缩略图缓存容量不可调 → 设置→存储新增单一“封面缩略图缓存”区块与“缩略图缓存上限”Picker（32/64/128/256 MB，默认 64 MB），不增加触发点/目标/内存/并发等其他设置项；`Persist.thumb_cache_limit_mb`、`Snapshot.thumb_cache_limit`、命令 `set_thumb_cache_limit`（protocol/core/backend/UI）持久化到 `state.json`，切换后后台按新容量清理；`LILT_THUMB_CACHE_LIMIT_MB` 仍可覆盖（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、预览 `vibe_images/sulafat-storage-thumbnail-cache-preview.png`；验证口径：`thumbnail_cache_limit_presets_round_trip_and_persist` 单测、离线 `cargo test --locked --offline --workspace` **283 passed / 6 ignored**、fmt/clippy、`bern check --target windows` / `--target android`（56 components / 3 windows）通过；**UI 预览为静态模拟渲染图（以旧存储页截图为底改绘，待用户确认），未构建/启动原生应用，未在 Android/Linux 实机验证**）。

**修复**
- [FIX-110] FIX-109 的磁盘清理在 64 MB 才触发、清理到 90%，与约定“64 MB 容量 / 48 MB 触发 / 40 MB 目标”不符；解码 worker 固定 2 个 → `trim` 在容量 3/4（默认 48 MiB）触发，清理到 5/8（默认 40 MiB），随用户容量等比缩放，仍保留最新文件并只处理 `covers/thumbs/**/*.png`；`thumb_decode_workers()` 按 `available_parallelism()` 取 2～4 个；`trim` 淘汰磁盘文件时同步移除对应内存条目（影响范围：`lilt/lilt-backend/src/thumb_cache.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：`disk_policy_uses_the_agreed_trigger_and_target`、`trim_does_nothing_until_the_trigger_is_exceeded`、`trim_evicts_oldest_thumbnails_across_tiers_until_target` 等单测通过，fmt/clippy/deny 通过；**未构建/启动原生应用或 Android/Linux 真机实测**）。

本轮整体验证：离线 `cargo test --locked --offline --workspace` **283 passed / 6 ignored**（audio 7、backend 195 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 `duplicate` 告警）、`bern check --target windows`/`--target android`（56 components / 3 windows）通过；**未构建/启动原生应用，未在 Windows/Linux/Android 实机验证缩略图 served 显示、内存/磁盘淘汰与设置切换；UI 预览待用户确认**。

## 2027-01-02 缩略图缓存 LRU 清理（单测与静态检查通过，未原生/真机实测）

**新增功能**
- 无。

**修复**
- [FIX-109] 生成的 384/768 封面缩略图只增不减，`covers/thumbs` 会随浏览/播放无限膨胀（真机 MIUI 备份实证：`ef/lilt/covers` 共 156.8 MB / 300 个文件，其中缩略图 39.1 MB / 78 个；`TODO.md` 的“缩略图缓存清理策略（LRU）”一直未实现） → 新增 `lilt/lilt-backend/src/thumb_cache.rs`：缩略图缓存默认总上限 64 MiB（`LILT_THUMB_CACHE_LIMIT_MB` 可覆盖），生成新缩略图后与启动时（后台线程）按文件修改时间（最近使用时间）淘汰最旧文件到上限的 90%；提供/调度缩略图时（`display_cover`、`small_cover_for_original`、`ThumbPlan::add_track`）经 `serve` 刷新 mtime，60 秒内不重复写；`serve` 持读锁、`trim` 持写锁，避免“刚检查存在就被淘汰”；始终保留最新一个文件，防止单个超大缩略图在极小上限下反复重建；只处理 `covers/thumbs/**/*.png`，不触碰原图 `covers/*` 与非 PNG 文件（影响范围：`lilt/lilt-backend/src/thumb_cache.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `trim_evicts_oldest_thumbnails_across_tiers_until_target`、`touching_a_thumbnail_makes_it_newer_than_older_files`、`touch_does_not_rewrite_recently_used_thumbnails`、`trim_never_evicts_the_newest_thumbnail`、`trim_handles_missing_root_and_empty_cache`、`serving_a_missing_thumbnail_returns_none`、`serving_and_planning_a_thumbnail_refreshes_its_lru_timestamp` 单测；离线 `cargo test --locked --offline --workspace` **272 passed / 6 ignored**（backend 184 + 2 ignored）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）通过；**未构建/启动原生应用，未在 Android/Linux 实机验证 mtime 刷新与淘汰，未重新生成手机备份确认体积；原图 `covers/` 与歌词缓存仍留在数据目录且不在本次清理范围**）。

本轮整体验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 `duplicate` 告警）、离线 `cargo test --locked --offline --workspace` **272 passed / 6 ignored**（audio 7、backend 184 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）通过；**未构建/启动原生应用，未在 Windows/Linux/Android 实机验证缩略图淘汰与 LRU 时间刷新**。

## 2027-01-02 发布 v0.4.3-alpha.1

**新增功能**
- 无（发布准备：按「新功能 → alpha、修 bug → beta」规则，把自 `v0.4.2-beta3` 起的新功能周期版本号从 `0.4.2` 迭代到 `0.4.3`，使用 `v0.4.3-alpha.1`；应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.3-alpha.1`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文的变更内容与发行标签描述按本版「功能更新」「Bug 修复」两个板块汇总自 `v0.4.2-beta3` 起的 `FEAT-061`–`FEAT-067` 与 `FIX-091`–`FIX-108`；Android versionCode 403101，高于 `v0.4.2-beta3` 的 402203；规则已写入本文件 §0）。

**修复**
- 无（验证口径：本次仅版本号、CI 默认值、发布说明、本地打包参数与文档变更，未改 Rust 代码；发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **265 passed / 6 ignored**、`cargo deny --offline check`（仅上游 duplicate 告警）、双端 `bern check`（56 components / 3 windows）与 Android `cargo check` 均通过；tag `v0.4.3-alpha.1` 推送后由 CI 构建发行包，未在本地重跑完整打包、原生或真机测试）。

## 2027-01-02 远程歌单按来源收起（用户已确认并提交，未原生实测）

**新增功能**
- [FEAT-067] 歌单页每个平台（Lua 网关）的远程歌单全部展开，平台多时需滑到最底才能看到下一个平台的歌单 → `RemotePlaylistSourceRow` 新增 `collapsed`；`Persist.collapsed_remote_playlist_sources` 按 `remote_playlist_source_id` 记住每个来源的收起状态（默认展开，来源刷新/同步与重启后保留）；新增命令 `toggle_remote_playlist_source(id)`（protocol/core/backend），未知来源返回错误、空来源不切换；`lilt-ui` 的远程歌单平台卡片头部改为整行按钮，桌面显示「收起/展开」+ 上/下箭头，compact 仅显示箭头但保留完整的可访问标签；收起后隐藏该平台歌单列表，保留平台名、歌单数量与同步状态，空来源保持原静态提示；Windows/Linux/Android 共用同一 UI 与状态（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、预览 `vibe_images/sulafat-remote-playlists-collapse-expanded-preview.png`、`vibe_images/sulafat-remote-playlists-collapse-collapsed-preview.png`、`vibe_images/sulafat-remote-playlists-collapse-compact-preview.png`；验证口径：新增 `remote_playlist_source_collapse_is_per_source_and_persisted` 覆盖逐来源隔离、刷新不重置、state.json 往返、再次点击恢复与未知来源错误；离线 `cargo test --locked --offline --workspace` **265 passed / 6 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）、双端 `bern check`（56 components / 3 windows）、Android Rust `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；**预览为静态模拟渲染图（桌面以上一版已确认的远程歌单预览为底重绘数量、状态与平台卡片；移动端沿用真实 Android 截图的系统栏、迷你播放器与底部导航素材，重绘 compact 歌单页），用户已确认并随 2027-01-02 提交并入（预览文件在被忽略的 `vibe_images/`，不进入版本库）；未构建/启动原生应用，未在 Android/Linux 实机操作，未原生截图**）。

**修复**
- 无。

本轮整体验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 `duplicate` 告警）、离线 `cargo test --locked --offline --workspace` **265 passed / 6 ignored**（audio 7、backend 177 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）、`bern check --target windows`/`--target android`（56 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；**未构建/启动原生应用，未在 Windows/Linux/Android 实机点击验证；UI 预览 `vibe_images/sulafat-remote-playlists-collapse-{expanded,collapsed}-preview.png` 与 `vibe_images/sulafat-remote-playlists-collapse-compact-preview.png` 为静态模拟渲染图（用户已确认）；代码与文档已随 2027-01-02 提交并入，预览文件留在被忽略的 `vibe_images/` 不进入版本库**。

## 2027-01-02 在线查找第二、三批（单测与静态检查通过，随 2027-01-02 提交并入，未原生实测）

**新增功能**
- [FEAT-065] 宿主没有按 `plugin_id` 的统一请求限流/并发上限，同一插件并发任务可叠加请求 → lilt-lua 新增 `rate_limit.rs`：按 `manifest.id` 的进程内并发上限（默认 4）+ 令牌桶（容量 16、平均 8 次/秒）+ 单次有界等待 2000ms（`LILT_PLUGIN_HTTP_MAX_CONCURRENT`/`BURST`/`REFILL_PER_SECOND`/`MAX_WAIT_MS` 可覆盖），等待用 `Mutex`+`Condvar::wait_timeout`；`host.http`、`PluginRuntime::download_media`、新增 `download_media_stream_for_plugin`（旧 `download_media_stream` 为不限额兼容包装）统一接入，backend 流式播放/下载改走带插件 id 的版本；根导出 `PluginRateLimitMetrics { total_requests, rate_limit_waits, rate_limit_rejections, upstream_429_responses }`、`plugin_rate_limit_metrics`、`plugin_rate_limit_snapshot`，诊断日志新增 `[host_rate_limit]`；限流拒绝以 `PluginError::Network("plugin request rate limited: wait limit reached (...)")` 返回并受调用 wall budget 截止（影响范围：`lilt/crates/lilt-lua/src/{rate_limit.rs,host.rs,runtime.rs,budget.rs,lib.rs}`、`lilt/lilt-backend/src/lib.rs`；验证口径：限流器/入口 11 个单测与 lilt-lua **72 passed / 4 ignored**、fmt/clippy/deny 通过；**未用真实 HTTP 429 做端到端验证，阻塞中的传输不可瞬时中断且占用并发槽**）。
- [FEAT-066] 在线搜索 worker 串行查所有网关、全部结束后才发一个 `Search`，慢源拖住全部展示 → 改为每网关完成即发 `OnlineTaskResult::SearchGateway { generation, order, songs, problem }`，后端按 `order` 累积到 `online_search_parts` 并按网关顺序扁平化，终态发 `SearchFinished { generation, providers, problems, cancelled, error }`；部分来源失败保留已显示结果，进行中状态显示“正在搜索在线来源… 已返回 N 首”（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`search_worker_streams_gateways_in_order_and_retries_transient_failures`；未原生界面实测）。

**修复**
- [FIX-102] 每个 worker 新建 `PluginRuntime` 各自加载 `storage.json`，固定临时文件 `storage.json.tmp` 且无跨 runtime 锁，会丢失更新/冲突/令牌在 VM 间不可见 → lilt-lua 新增进程内共享存储注册表（按规范化 data_dir 以 `Weak` 缓存 `Arc<Mutex<SharedStorage>>`，同目录多个 VM 共享状态与锁）；读/keys/写/清空在共享锁内重读磁盘、仅合并本次 key、校验 1 MiB，唯一临时文件（pid+计数+随机 hex、`create_new`）写入/sync/rename 并清理失败临时文件；损坏文件仍报 Storage 且不覆盖；`data_dir=None` 保持独立内存（影响范围：`lilt/crates/lilt-lua/src/host.rs`、`runtime.rs`；验证口径：`concurrent_vms_writing_different_keys_keep_every_update_without_temp_residue`、`a_new_vm_and_existing_vms_see_the_latest_login_token_and_merge_external_writes`、`storage_without_permission_never_reads_or_writes_the_shared_file`、`corrupt_storage_file_is_a_storage_error_and_is_not_overwritten_by_a_write`，workspace **264 passed / 6 ignored**；未在真实插件多 worker/Android/Linux 实测）。
- [FIX-103] 搜索/艺术家/本地补全/在线专辑旧 worker 只用 generation 丢弃结果，仍继续翻页、重试、下载封面 → `CancelToken` 新增 `sleep` 分片等待，`retry_gateway_call_cancellable`/`retry_gateway_call_for` 在尝试前、退避中与结束后检查取消并返回 `GatewayCallFailure::Cancelled`；`fetch_artist_songs`/`fetch_artist_albums`/`fetch_album_songs`/`search_lyric_song_entry`/`lookup_local_media_worker`/`lookup_local_media_gateway`/`linked_artist_queries` 与搜索/艺术家/专辑 worker 接入取消，取消后不再保存封面/歌词缓存或发送过期结果；新增 `FlightQueue<J>` 与 `run_search_flight`/`run_artist_flight`/`run_local_media_flight` 单作用域单 runner（新请求替换待办并取消当前 job）；`clear_online_results` 取消搜索/艺术家/专辑令牌，`bump_lyric_lookup_generation` 统一递增并取消本地令牌（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`；验证口径：`rapid_searches_keep_only_the_latest_and_stop_old_retries`（20 次连续搜索后插件 search 仅 1–2 次、`last_query=q19`）、`artist_lookup_cancellation_interrupts_retry_backoff`、`local_media_lookup_cancellation_interrupts_retry_and_pre_cancel_skips_requests`、`gateway_retry_handles_transient_failures_and_never_retries_business_errors`；分页中途取消与阻塞 HTTP 实时中断未实测，HTTP 仍受平台超时约束）。
- [FIX-104] `lilt-online-play` 音频就绪后获取封面/歌词时未检查 `CancelToken`，切歌后旧 worker 仍可能拉取媒体并写封面文件 → 拆出 `online_fetch_cover`/`online_fetch_lyrics`，`online_fetch_media_worker` 在封面下载前后、写文件前、歌词请求前后检查取消；`run_online_play_worker` 音频就绪后若已取消不再发起媒体请求、不写封面、不发 `PlayMedia`（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`play_media_cancellation_skips_remaining_cover_and_lyrics_requests`；未在真实在线音源切歌场景实测）。
- [FIX-105] 搜索页直接调用 `runtime.search` 没有重试，瞬时失败直接放弃该来源 → 搜索 worker 改用 `retry_gateway_call_for`，复用 405/406/429/-460/5xx/超时瞬时分类与 700/1800ms 退避（可取消），业务错误不重试（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`gateway_retry_handles_transient_failures_and_never_retries_business_errors`、`search_worker_streams...`；慢源真实延迟未压测）。
- [FIX-106] `run_online_album_lookup_worker` 先下载封面再 `albumSongs`，封面慢或超时延后曲目 → lookup worker 不再下载封面，解析出专辑后立即返回曲目并发 `AlbumLookup`；后台线程随后用独立 `download_online_album_cover` 下载缓存，成功后发 `OnlineTaskResult::AlbumCover`，`apply_online_album_cover` 回填 `online_album_info`/艺术家专辑卡/专辑详情封面；封面失败或取消不影响曲目（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`online_album_lookup_resolves_title_and_tracks_through_one_gateway` 断言有 `cover_url` 但 `cover_path=None`、`online_album_tracks_show_before_cover_backfill`；未用真实慢封面/超时接口实测）。
- [FIX-107] 搜索结果跨源直接累加无去重 → 新增 `lilt/lilt-backend/src/online_search.rs`：同 `plugin_id + remote_id` 只保留首个；跨插件/不同 remote id 全部保留；按归一化歌名+歌手统计相似组，`OnlineTrackRow` 新增 `group_label`（如“同曲 · 3 个版本”）仅作展示提示，不删除不同录音版本；`lilt-ui` 在线行在紧凑标题栏与宽标题列下以次要字号显示该提示（影响范围：`lilt/lilt-backend/src/{online_search.rs,lib.rs}`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、预览 `vibe_images/sulafat-online-search-grouping-preview.png`；验证口径：`search_results_dedupe_within_a_plugin_and_group_similar_songs_without_dropping_versions`、`search_worker_streams...`；workspace 测试与 `bern check --target windows/android` 通过；**预览为静态模拟渲染图，随 2027-01-02 提交并入，未原生截图**）。
- [FIX-108] 在线专辑解析按标题 → 标题+艺术家，真实插件采样发现标题优先会选错同名专辑 → 用已安装 `sulafat.netease` 0.2.2 + `sulafat.bilibili` 0.1.1 实测（10 专辑 + 10 本地补全样本，报告 `.tmp/query-eval-report.md`）：`标题 艺术家` 优先目标选中 9/10（标题优先 8/10，a08 选到同名另一张 Reol 专辑），耗时均值 1144ms vs 1240ms；本地补全保持 `标题 艺术家` 优先（首查 10/10 第 1 位、均值 1070ms；标题优先 9/10，`45/Shinedown` 掉到第 88 位、3 页 4791ms vs 1158ms）；`sulafat.bilibili` 的 `search` 只处理 songs/artists，`types=["albums"]` 返回空，顺序无解 → 新增 `online_album_search_queries` 改为标题+艺术家 → 标题回退；**保持单任务内网关串行，不启用有界并发**（在线专辑单网关无收益；后续若做建议每 lookup 最多 2 个网关任务 + 宿主有界池，当前未压测）（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：`online_album_lookup_tries_title_and_artist_before_title_only`、真实插件采样报告；未原生实测）。

本轮整体验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 `duplicate` 告警）、离线 `cargo test --locked --offline --workspace` **264 passed / 6 ignored**（backend 176 + 2 ignored、lua 72 + 2 ignored + 2 live ignored）、`bern check --target windows`/`--target android`（56 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；**未构建/启动原生应用或 Android 真机/Linux 实测；UI 预览 `vibe_images/sulafat-online-search-grouping-preview.png` 为静态模拟渲染图（随本次提交并入）；AGENTS/TODO 与代码已随 2027-01-02 提交并入**。

## 2027-01-02 在线查找第一批正确性修复（单测与静态检查通过，未原生实测）

**新增功能**
- 无。

**修复**
- [FIX-097] 本地曲目补全只缺封面时在首个网关后即停止、封面+歌词都缺时拿到歌词就停止，后续网关还会重复请求已满足的封面，且候选网关会因缺少 `lyrics` 能力而排除可提供封面的搜索源 → `lookup_local_media_worker` 改为按封面/歌词/翻译的未满足需求逐个网关继续，已满足项不再传入后续网关；`local_media_gateway_fit` 按封面搜索能力与歌词能力分别筛选候选源（映射直取歌词允许无搜索能力）；纯音乐与带翻译结果分别视为对应需求完成（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `local_media_gateway_fit_keeps_cover_only_sources_when_lyrics_are_also_missing`、`local_media_cover_only_lookup_tries_later_gateways`、`local_media_cover_lookup_continues_after_lyrics_are_found` 单测，随本轮离线 workspace **240 passed / 6 ignored** 通过；未用真实插件/原生应用复测封面回退）。
- [FIX-098] 艺术家查询中 `artistSongs` 任一页失败后直接 `continue`，跳过该网关的 `artistAlbums` → 歌曲与专辑改为独立尝试，歌曲失败仍拉取专辑，并保留失败前已取得的歌曲分页（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `artist_online_worker_keeps_albums_when_song_pages_fail`，随本轮 workspace 测试通过；未连接真实网关）。
- [FIX-099] 艺术家与在线专辑查询失败后 `artist_online_requested`/`online_album_requested` 仍保留，重新进入同一页面被直接拦回、无法重试 → 新增 `artist_online_failed`/`online_album_failed`，仅艺术家在无作品且来源报错或来源数为 0、在线专辑在加载失败或线程启动失败时置真；`open_artist`/`open_album` 在失败状态下清空对应 requested 以允许显式重查，普通 `rebuild_view`/`build_*_detail` 不自动重试，成功结果清除失败标记（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `failed_artist_and_album_lookups_retry_when_explicitly_reopened`，随本轮 workspace 测试通过；未原生实测点击重试）。
- [FIX-100] 搜索与在线播放共用 `Snapshot.online_status`，搜索结果、播放加载/播放中/失败文案互相覆盖，账户页也显示该混合状态 → 拆分为 `online_search_status`（搜索与清空输入）和 `online_play_status`（在线播放解析、失败与播放状态）；搜索页与账户页显示搜索状态，诊断输出分别列出两字段（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `online_search_and_play_status_stay_independent`，`cargo fmt --all --check`/clippy/workspace 测试通过；未原生界面实测）。
- [FIX-101] 在线查找/播放 worker panic、线程启动失败或插件重载/关闭 Lua 时可能缺少终态或残留 `lyrics_lookup_busy` → 搜索、艺术家、在线专辑解析/取曲、本地补全和在线播放使用 `catch_worker_panic` 把 unwind 转为失败结果（播放区分 `PlayAudio`/`PlayMedia` 两阶段）；本地补全线程启动失败不再置 busy；`scan_plugins` 与 `set_lua(false)` 通过 `invalidate_lyrics_lookup_state` 清理 busy 并写说明（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `worker_panics_become_failed_results`、`lyrics_lookup_invalidation_clears_busy_once`，随本轮 workspace 测试通过；未原生注入 panic 或线程启动失败实测）。

本轮整体验证：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 `duplicate` 告警）、离线 `cargo test --locked --offline --workspace` **240 passed / 6 ignored**（backend 167 passed / 2 ignored）、`git diff --check` 通过；**未构建/启动原生应用，未 Android/Linux/真实插件联网实测**。

## 2027-01-02 独立更新模块与 Lua 插件版本化更新（UI 预览待用户确认）

**新增功能**
- [FEAT-062] 应用与 Lua 插件更新策略耦合、检查更新只提示下载 → 新增独立更新模块 `lilt/lilt-backend/src/update.rs` 与 `build.rs`（从 `lilt/Bern.toml` 注入应用版本）；`SettingsSection::Updates` + 状态/命令：`set_app_update_auto_check`（默认开，24 小时最多自动检查一次，手动检查立即执行）、`set_app_update_auto_download`（默认关=手动模式）、`check_app_update`/`download_app_update`/`install_app_update`/`open_app_update_page`、`set_plugin_update_auto_check`（默认开）/`set_plugin_update_auto_update`（默认关）/`check_plugin_updates`/`update_installed_plugins`/`open_plugin_update_page`；两套策略独立持久化（`Persist.update`，缺省自动检查开、自动下载/自动更新关）。启动自动检查只在线程中读取版本，每 24 小时最多一次，失败静默回退、不弹窗、不阻塞启动/播放；手动模式展示版本、Release Notes、仓库/发布页地址；自动模式后台下载并校验 `.sha256`（下载后与安装前各校验一次 SHA-256），安装前仍需用户确认（仅 Windows 支持应用内下载与 `open_path` 启动 setup.exe；Android/Linux 仅跳转官方更新渠道）；UI 新增设置→更新页（软件更新 + Lua 插件更新两张卡片）与设置总览入口，关于页不显示任何更新入口或状态（更新只在 设置→更新）；`LILT_DISABLE_UPDATE_CHECK=1` 可禁用自动检查（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/build.rs`、`lilt/lilt-backend/src/update.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/crates/lilt-lua/src/http.rs`、`lilt/crates/lilt-lua/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-updates-settings-preview.png`、`vibe_images/sulafat-updates-settings-auto-preview.png`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（仅上游 duplicate 告警）、离线 `cargo test --locked --offline --workspace` **232 passed / 6 ignored**（backend 159 passed / 2 ignored）、Android target `cargo check`、`bern check --target windows`/`--target android`（56 components / 3 windows）与 Windows release 构建通过；live 探针（需 Fake-IP 放行）`fetch_latest_release` 成功、Windows setup 资产 6,403,584 字节下载并 SHA-256 校验通过；隔离 Windows 实例：关闭 Fake-IP 时启动自动检查静默失败且记录 last check 时间，开启 Fake-IP 后手动检查得到“已是最新版本。”；**未实际运行下载的安装包/APK 完成安装（安装入口只测到文件校验与命令返回），未 Android 真机/Linux 验证；未实现 Ed25519 元数据签名（当前依赖固定 HTTPS 仓库 + SHA-256 校验，签名密钥/CI 签名留待后续）；UI 预览中 0.4.3-beta.1 为隔离数据模拟，预览待用户确认，未提交**）。
- [FEAT-063] 插件商店直接覆盖解压目录、无版本保留/回滚，且无法检查已安装插件版本 → 新增 `lilt-backend/src/plugin_versions.rs`：商店安装先写入 `<plugins>/<id>/versions/.staging-*`，校验通过后改为 `versions/<version>/` 并原子写 `current` 指针，`previous` 保留上一版本；首次覆盖旧扁平插件前把旧包迁移到 `versions/legacy`（不混入指针文件）；扫描优先加载 `current` 指向的版本，加载/describe 失败时在已尝试目录保护下原子回滚到 `previous` 并写 `plugin_note`；卸载删除整个容器；商店刷新/已安装版本检查/自动更新均基于同一版本比较，更新全部在单个后台 worker 顺序执行；`plugin_updates` 行与独立开关展示在设置→更新页（影响范围：`lilt/lilt-backend/src/plugin_versions.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `pointer_switch_keeps_previous_version_and_rolls_back`、`legacy_flat_plugin_is_migrated_and_restored_on_rollback`、`failed_publication_leaves_active_pointer_unchanged`、`same_version_reinstall_gets_a_fresh_directory` 单测；隔离 Windows 实例实测旧版 `sulafat.netease` 0.0.1 扁平目录→检查显示“可更新到 v0.2.2”→更新后 `versions/{legacy,0.2.2}`、`current=0.2.2`、`previous=legacy`；破坏 0.2.2 的 `entry.lua` 重启后 `plugin_note` 记录回滚、`current=legacy`、插件以 0.0.1 正常加载；**未 Android 真机/Linux 验证，未提交**）。

- [FEAT-064] Android 若沿用桌面自下载/自安装会撞上 Android 8+ 未知来源授权、OEM 安全防护与后续 Developer Verification，且音乐播放器不适合申请 `REQUEST_INSTALL_PACKAGES` → 按发行渠道从编译期保守分流：`update::DistributionChannel { GooglePlay, ThirdPartyStore, DirectApk }` 由 `LILT_DISTRIBUTION_CHANNEL`（默认 direct-apk；可设 google-play / third-party-store）与 `LILT_ANDROID_STORE_URL` 在 `build.rs` 固化；`app_update_download_supported_for` 仅 Windows 为真，Android/Linux 不自动下载 APK、不提供应用内安装（`download_app_update`/`install_app_update` 显式拒绝）、不申请 `REQUEST_INSTALL_PACKAGES`、不做 OEM 安装器适配；`open_app_update_page` 仅由 backend 经平台桥 `bern::platform::open_https` 跳转官方渠道（Google Play 商店页 / 配置的第三方商店页 / GitHub Release 页）；快照新增 `app_update_source_label`，设置→更新页在 Android/Linux 隐藏“自动下载并安装”开关并显示渠道说明；更新页文案收敛为用户向短句（移除后端/24 小时/SHA-256/版本目录/回滚等实现细节，技术说明只留在 AGENTS/TODO）；Android 自动检查保留且失败静默；Developer Verification 注册（applicationId + 签名证书 SHA-256）与 Play App Signing 密钥规划列入 TODO（影响范围：`lilt/lilt-backend/src/update.rs`、`lilt/lilt-backend/build.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`AGENTS.md`、`TODO.md`；验证口径：新增 `distribution_channel_maps_to_official_update_source`、`only_windows_uses_in_app_download_and_installer_handoff` 单测，离线 **232 passed / 6 ignored**、fmt/clippy/deny、Android target `cargo check`、双端 `bern check` 与 Windows release 构建通过；**未 Android 真机验证渠道跳转，未注册 Developer Verification，未在 Play/第三方商店上架**）。

**修复**
- [FIX-094] 插件商店把本地版本高于商店版本也显示为“可更新到 vX” → 抽出 `update::compare_versions`（数值化 SemVer 预发布比较，支持 `beta.10 > beta.2`），`refresh_store_rows` 与 `refresh_plugin_update_rows` 按比较结果区分“可更新 / 已是最新 / 本地高于仓库 / 无法比较”（影响范围：`lilt/lilt-backend/src/update.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：`update::tests::version_comparison_orders_prereleases_numerically`；隔离实例插件更新行更新前 `installed_version=0.0.1 / latest_version=0.2.2 / updatable=true`，更新后 `0.2.2 / 0.2.2 / updatable=false`）。
- [FIX-095] 自动检查失败后重启应用仍显示“已是最新版本。”，把失败误报为已是最新 → `init_update_state` 仅在成功记录过发布版本（`last_app_version` 非空）时才显示“已是最新版本。”；只有检查时间戳、没有版本记录时保持“尚未检查更新。”，并新增 `update::initial_app_update_status` 与单测 `failed_automatic_check_is_not_reported_as_up_to_date`（影响范围：`lilt/lilt-backend/src/update.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：离线 workspace **232 passed / 6 ignored**、fmt/clippy/deny 通过；真实用户数据 `last_app_version` 为空时重启显示“尚未检查更新。”）。
- [FIX-096] 关于页仍显示“更新设置/检查更新”和更新状态，与 设置→更新 重复且容易看到旧状态 → 删除关于页的更新按钮与状态行，关于页只保留版本、平台与错误日志导出；更新入口只在设置总览与设置→更新页（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`bern check --target windows/android`、Windows release 构建与隔离实例“关于”页截图确认无更新区；未 Android/Linux 实机）。


## 2027-01-01 艺术家分名可点、单艺人页匹配与在线专辑封面（用户已确认并提交）

**新增功能**
- [FEAT-061] 艺术家页在线专辑卡片始终无封面、只有本地专辑卡有封面（用户本地“张杰 / HOYO-MiX”合作只有两张本地专辑，看到“只有前两张封面”），在线专辑详情页也无封面 → `OnlineArtistAlbum` 保存网关返回的 `coverUrl`（仅 https）与本地缓存路径；`online_album_from_item` 解析 `coverUrl/cover_url/picUrl` 并读取 `covers/online_album_<hash>.<ext>`（键为 plugin_id+remote_id 哈希）；`run_artist_online_worker` 结束后在后台逐张下载并保存封面（≤4 MiB），每 4 张发送 `OnlineTaskResult::ArtistAlbumCovers` 批量唤醒；`handle_online_task` 只接受当前 generation 的事件，回填 `artist_online_albums`、`online_album_info` 与已打开在线专辑详情的 `detail_cover/detail_has_cover`；`online_album_card` 与在线专辑详情优先使用缓存封面；`run_online_album_lookup_worker` 解析到在线专辑后也下载其封面（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 workspace **218 passed / 4 ignored**、fmt/clippy/deny、Windows release 构建通过；真实 `sulafat.netease` live 探针：张杰 878 首/170 张专辑、HOYO-MiX 1000 首/172 张专辑，全部返回 coverUrl，4 张封面下载缓存成功；隔离实例打开张杰艺术家页截图中 170 张在线专辑已回填 158 张封面（后台继续），前 6 张卡片均显示封面；**未在 Android 真机/Linux 验证；全量封面下载完成耗时未测量；UI 预览已由用户确认（2027-01-01）并随本次提交纳入**）。

**修复**
- [FIX-093] 正在播放/专辑详情把“张杰 / HOYO-MiX”整串当作一个艺术家链接（点后合并两人作品；单艺人页又只按完整 group key 匹配本地曲目，合作曲不进个人页） → `Snapshot` 新增 `current_artist_parts`/`detail_artist_parts`（`ArtistCreditPart { id,text,artist,clickable }`），后端按显式分隔符（`, ， 、 / ／ & ＆ ; ； | ｜`）与空格规则拆成逐名可点段和不可点分隔符；空格规则在纯汉字多段之外新增“两段中英混排”（`张杰 HOYO-MiX`→张杰、HOYO-MiX；`Taylor Swift`、`周杰伦 Jay Chou`、`星野 源`、`宇多田 ヒカル` 不拆）；`lilt-ui` 的正在播放三种信息区与专辑详情两种布局改为 Flow+ForEach：每个名字一个 `Button(variant: infolink)`，分隔符为 secondary 文本，动作以该单名调用 `open_artist`；`build_artist_detail`、`album_entries` 过滤与 `ensure_artist_online` 联动提示改用 `artist_credit_matches`（group key 相等或 `artist_name_match_score > 0`），使单艺人页包含其参与的合作曲但不会混入其他艺人；`artist_search_queries` 复用同一空格规则；新增 `single_artist_page_includes_collaborations_without_mixing_other_artists` 并扩展 artist 查询/credit/匹配单测（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-now-playing-artist-links-preview.png`、`vibe_images/sulafat-artist-online-album-covers-preview.png`；验证口径：离线 workspace **218 passed / 4 ignored**、fmt/clippy/deny、Windows release 构建通过；隔离实例原生：正在播放页“经过”的 `ui inspect` 出现 `now_info.now_open_artist[artist-credit-0]`（查看艺术家：张杰）与 `[artist-credit-2]`（查看艺术家：HOYO-MiX）；点击张杰后 `artist_name=张杰`、本地 3 首（不眠之夜/经过/逆态度）、在线 878 首/170 张，点击 HOYO-MiX 后本地 3 首（不眠之夜/经过/No Ceiling）、在线 1000 首/172 张，均未混入对方独唱曲；专辑详情 `detail_artist_parts=[张杰]/[HOYO-MiX]` 且生成两个 `album_detail_page.album_open_artist[...]` 目标；**UI 预览已由用户确认（2027-01-01）并随本次提交纳入；未在 Android 真机/Linux 验证**）。

## 2027-01-01 修复 Android 首页标题竖排（用户已确认并提交）

**新增功能**
- 无。

**修复**
- [FIX-092] Android 真机首页“首页”标题被折成竖排、刷新按钮紧贴标题，而 `vibe_images/sulafat-android-native-*` 预览正常 → 根因是 Bern 0.7.4 Compose 运行时的 `BernAdaptive` 固定为 `BoxWithConstraints(Modifier.fillMaxWidth())`，作为首页页头 `Row` 的未加权子项会吃掉整行宽度；左侧标题被折进 `weight(1f)` 的 `Box` 后份额为 0，文字按单字换行。修复为页头不再用 `Adaptive`，改为按 `window.compact` 直接选择 `IconButton`（id `home_rescan_compact`）或 `Button`（id `home_rescan`），紧凑端只渲染固定宽度的图标按钮（影响范围：`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-android-home-header-fix-preview.png`；验证口径：`bern eject --target android` 生成 `HomePage.kt` 确认行内为 `Box(Modifier.weight(1f))` + 直接条件按钮、无 `BernAdaptive`；用 release 证书 `7abfdce0...` 重打包 versionCode `402203` 的 APK，经 adb 覆盖安装到 Redmi K70 真机并重启，原生截图确认标题“首页”横排、刷新按钮位于右上角；该 APK 复用修改前同源码构建的 Rust 引擎 `libbern_app.so`，仅重编 Kotlin，**未跑单元测试/clippy/deny；`cargo fmt --all --check` 与 `git diff --check` 通过；UI 预览已由用户确认（2027-01-01）并随本次提交纳入**）。

## 2027-01-01 在线歌单曲目进入播放队列

**新增功能**
- 无。

**修复**
- [FIX-091] 播放或点选在线（远程）歌单曲目时只把当前单曲写入 `AutoQueue`，歌单其余曲目不进入播放队列，上一首/下一首与自动续播无法在歌单内切换 → `RemotePlaylistTrack::to_track` 生成 `TrackOrigin::Remote` 队列项；`play_remote_playlist` 先整单替换队列（`QueueOrigin::PlaylistPlayback`，从第 1 首开始），远程歌单页点选行从被点行索引开始；`load_track` 对 `Remote` 队列项调用 `online_song_for_queue_track` 并经 Lua 网关在线解析；`apply_online_audio` 仅在当前队列项不是匹配的远端条目时才回退单曲 `AutoQueue`；队列持久化保留 `Remote` 条目（单次在线缓存曲目仍不持久化），重启后通过缓存远端歌单/条目重建网关请求；自动下一首、上一首、移除当前项后续播与切音质沿用队列当前位置（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `remote_playlist_playback_queues_all_songs_and_advances_through_them`、`clicking_a_remote_playlist_row_queues_the_playlist_at_that_song`、`resolving_audio_keeps_a_remote_playlist_queue_and_limits_single_tracks`、`remote_playlist_queueing_requires_lua_and_leaves_a_local_queue_untouched`，离线 `cargo test --locked --offline --workspace` **217 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过（仅上游 duplicate 告警）；Windows `bern build --target windows --release` 通过；短路径隔离实例以夹具远端歌单原生验证：点选第 2 行后 `queue_count=3 首`、队列 3 首且第 2 行 active，`next-track` 后 active 移到第 3 行，重启实例后队列仍为 3 首且 active 保持第 3 行，再次 `next-track` 回到第 1 行并重新发起网关解析；**夹具未实现真实取流，未验证真实在线音频连续播放/自动续播与缓存；未 Android/Linux 实测；已提交（2027-01-01）**）。

## 2027-01-01 二维码登录改用 EAPI 并区分 8821 风控

**新增功能**
- 无。

**修复**
- [FIX-090] 网易云扫码确认后返回 `8821`（需要行为验证码验证/风控），应用却显示“二维码已失效”；同时插件二维码 key 与轮询使用明文 `web` 接口，而参考实现 `SPlayer-Dev/ncm-api-rs`、`MFC-Creations/NeteaseCloudMusicApi` 默认走 EAPI → `sulafat-plugins/plugins/sulafat.netease/ncm/account.lua` 的 `qr_key`/`qr_check` 改用 `eapi` 加密请求（保留 800/801/802/803/8821 允许码）；`QrEvent::Check(8821)` 改为 `error` 状态并提示“需要行为验证码验证（触发风控），请改用 Cookie 登录或稍后重试”，不自动换码；PC 与手机的已安装插件副本均已同步（影响范围：`../sulafat-plugins/plugins/sulafat.netease/ncm/account.lua`、`lilt/lilt-backend/src/lib.rs`；验证口径：PC 原生实例更新插件后生成二维码，用户用网易云 App 扫码确认，`lilt state` 返回 `online_logged_in=true`、`qr_state=idle`（真实账号扫码登录成功，未再出现 8821）；GitHub issue chaunsin/netease-cloud-music#26 确认 8821 为风控行为验证码，风控仍可能发生，届时可使用现有 Cookie 登录；**Android 新 APK 尚未复验本次 EAPI 扫码，插件改动未提交**）。

## 2027-01-01 加固二维码登录状态机（后台过期自动换码与会话闭环）

**新增功能**
- 无。

**修复**
- [FIX-089] 二维码登录状态机评审发现：`Retrying` 后缺少恢复事件；150 次轮询后伪造 `Check(800)` 把无法确认误判为过期；任意未知状态码都进入过期并自动无限换码；终态可被延迟事件回退；`803` 后账号会话刷新失败只写 feedback 且可能重复刷新；旧 generation worker 会删除新二维码文件 → 新增 `QrEvent::Recovered` 在首次有效响应后恢复“等待扫码/已扫码”提示；轮询改用 `Instant` 绝对截止，超时发 `QrEvent::PollTimeout` 进入 `unavailable`（“暂时无法确认登录状态，请检查网络后刷新二维码”）且不自动换码；`800` 才进入过期并自动换码，`8821` 单独显示“二维码已失效”不再自动换码，其他未知码进入带代码的错误状态；自动换码仅在设置→账户页、最多 3 次、两次间隔≥5 秒，健康 801/802 或手动刷新/重新进入账户页时重置；终态 success/expired/error 不被同 generation 的旧事件覆盖，`scanned` 不回退到 `waiting`；`803` 通过 `qr_session_refreshing` 防重复刷新，`Session` 返回 Err/None 时把状态改为“登录成功但读取账号失败”；`clear_qr_image()` 统一同步 `qr_has_image`；worker 在 qrKey/qrUrl/写 PNG 前后检查 generation，只清理比当前 generation 更旧的 `login_qr_*.png`，取消等待拆成 100ms 可中断切片；QR 检查错误区分瞬时网络/限流/5xx 与 400/70/401 等业务终态（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `qr_state_machine_recovers_from_retry_and_never_rolls_back_terminal_states`、`qr_check_error_classification_keeps_business_errors_fatal`、`qr_poll_without_any_server_answer_reports_timeout_not_expiry`、`qr_success_refresh_runs_once_and_reports_account_read_failure`，离线 `cargo test --locked --offline --workspace` **213 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 通过；APK 已重新构建并通过 release 签名校验（versionCode 402203）覆盖安装到真机（20:43:51），真机确认可启动并生成二维码；**自动换码跨 5 分钟后台的完整真机等待未完成复验，未跑 cargo deny，未提交**）。

## 2027-01-01 修复 Android 锁屏/后台期间二维码轮询一次失败即中止

**新增功能**
- 无。

**修复**
- [FIX-088] Android 真机（Redmi K70 / 23113RKC6C，已装 0.4.2-beta3）在账户页生成二维码后锁屏约 2 分钟再唤醒，界面变为“扫码登录失败：上游请求失败”、二维码作废 → 真机复现：19:49 刷新后生成 `login_qr_14.png` 并显示“等待扫码”（`state.json` 中 `sulafat.netease`/`sulafat.bilibili` 联网授权均为 true，故不是权限问题），随后让屏幕熄灭，19:52 唤醒即复现该报错；根因是 `run_qr_login_worker` 对 `qrCheck` 的任意 `Err` 或 `{error}` 都立即发送 `QrEvent::Error` 并退出轮询，息屏/后台时的一次瞬时网络失败直接作废二维码。修复为轮询错误继续下一次（保留二维码与 generation），连续 2 次失败时发送新增的 `QrEvent::Retrying`，仅把 `qr_status` 改为“网络不稳定，正在重试…”并在下一次正常状态恢复；轮询间隔抽成 `QR_POLL_INTERVAL`（测试 10ms / 正式 2s）；新增 `qr_poll_survives_transient_check_failures_until_success` 模拟前两次检查失败后 802/803 仍成功登录（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **208 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 通过；真机复现旧版问题并确认二维码可生成/联网授权正常；**修复后未构建或安装新的 Android APK，未在真机验证锁屏恢复，未在 PC 重测；已提交（2027-01-01）**）。

## 2027-01-01 修复艺术家页多艺人查询并接入在线艺术家头像（用户已确认并提交）

**新增功能**
- [FEAT-060] 艺术家页头部始终显示固定 ♪ 占位、不显示艺术家头像（网易云 `ncm/model.lua` 的 `artist()` 与哔哩哔哩 `bili/models.lua` 的 `artist_row()/artist_detail()` 都已输出 `coverUrl`，Lua 已提供；Sulafat 只是没接） → `Snapshot` 新增 `artist_cover: MediaSource`/`has_artist_cover`；后端在 artists 搜索匹配时同时取所选 artist 的 `coverUrl`（仅 https），用 `runtime.download_media`（≤4 MiB）下载并原子写入 `covers/artist_online_<hash>.<ext>`（键为规范化艺术家名的 64 位哈希），在线结果回填后更新快照；`build_artist_detail` 在 Lua 开启时优先加载该缓存，否则回退本地匹配曲目的 384px 封面；`clear_online_results`、`ensure_artist_online` 重载与关闭 Lua 时清除；`lilt-ui` 的 `artist_detail_page` 头部改为可选项 `Image(84×84, fit cover, corner 13)`，无头像保留原 ♪ 占位（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-artist-avatar-preview.png`（用户已确认）；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **208 passed / 4 ignored**、`cargo deny --offline check` 通过（仅上游 duplicate 告警）；`bern check --target windows` 与 Windows release 构建通过；真实 `sulafat.netease`+`sulafat.bilibili` 插件 live 探针（本地映射歌曲 3347184129）下载头像 67,576 字节；隔离实例（临时改生成物 bundle_id 以避开用户运行中的实例）原生实测 `open_artist("雨良 雨衣")` 后 `has_artist_cover=true`、`在线 487 首歌曲 · 154 张专辑`，截图确认头部头像；**头像 UI 预览已由用户确认（2027-01-01）并随本次提交纳入；未在 Android 真机/Linux 实测；用户安装版仍是 beta3 旧构建，未重新安装**）。

**修复**
- [FIX-087] 艺术家页把空格分隔的合作艺人（本地 FLAC 标签 `雨良 雨衣`）当成一个名字查询在线来源，网易云/哔哩哔哩 artists 搜索都返回空，状态显示“未找到匹配的艺术家” → `artist_search_queries` 在整串查询之外，仅当空白拆出的 2–4 段全部是 ≥2 字的纯汉字名时追加分段查询（`雨良 雨衣`→`雨良`、`雨衣`；`Taylor Swift`/`星野 源`/`宇多田 ヒカル` 不拆）；艺术家在线 worker 先用该艺术家本地匹配曲目的 `local_online_links`（最多 3 条）调用通用 `song` 详情，取回网关真实艺人名（本例为 `雨良 Amala`、`雨衣`），仅保留与本地 credit 匹配的名字作为查询；取不到或无联动时回退 `artist_search_queries`。原因：网易云按整串 `雨良 雨衣` 搜索无结果，单拆 `雨良` 会命中同名无关艺人 99824667，而 `local_online_links → song 3347184129` 的真实 credit `雨良 Amala / 雨衣` 才能稳定匹配 59372743/97136660；`Taylor Swift` 等含空格单名不受影响（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `artist_online_worker_prefers_linked_remote_artist_names` 并扩展 `artist_name_matching_and_queries_are_conservative`，离线 workspace 测试 **208 passed / 4 ignored**、fmt/clippy/deny、Windows `bern check`/release 构建通过；真实 `sulafat.netease` live 探针 `雨良 雨衣` 返回 487 首/154 张并含 `愛 Love U (feat. 雨衣)`；隔离实例原生打开艺术家页 `artist_meta=1 首歌曲 · 1 张专辑 · 在线 487 首歌曲 · 154 张专辑`、`artist_online_status=在线来源返回 487 首歌曲 · 154 张专辑`、在线歌曲第 10 行是该曲（`雨良 Amala / 雨衣`）；**哔哩哔哩 live 探针返回“当前歌曲或音质不可用”（该来源 artistSongs 受限，与本查询修复无关），未在已登录账号验证；未 Android/Linux 实测；已随本次提交纳入**）。

## 2027-01-01 修复后端单测污染真实用户状态与二维码登录联网授权提示

**新增功能**
- 无。

**修复**
- [FIX-085] 后端单元测试会经 `apply_remote_playlist_sync` 等路径调用 `save_persist()`，默认 `data_dir()` 解析到开发者真实的 `%LOCALAPPDATA%\Lilt`，2027-01-01 19:28 本机实测真实 `state.json` 被写成仅含 `test.remote.alpha`/`test.remote.beta` 夹具遥控歌单的 2 KB 文件（原 1.6 MB 状态中的收藏、在线喜欢缓存与本地-在线链接丢失） → `#[cfg(test)]` 下 `resolve_data_dir()` 固定返回 `%TEMP%\lilt-test-data-<pid>`，`cache_root()` 在该模式下固定使用测试目录内的 `cache/`，显式设置 `LILT_DATA_DIR` 时仍优先；新增 `unit_tests_never_use_the_real_user_data_directory` 回归测试（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **207 passed / 6 ignored**、`cargo fmt --all --check` 通过；修复后重跑测试确认真实 `state.json` 的大小与修改时间不变；**已丢失的旧状态数据无法由本修复恢复**）。
- [FIX-086] 插件运行时因未获联网授权被清空网络白名单时，`qrKey` 经插件包装后只剩无 code 的请求失败，二维码登录显示“扫码登录失败：上游请求失败”，无法看出是权限问题 → `start_qr_login_internal` 在启动 worker 前检查所选登录插件的 `plugin_network_grants`：授权缺失时提示“尚未获得联网权限”、显式拒绝时提示“联网权限已关闭，请在 设置 → Lua 插件 中开启后重试”，并重新打开该插件的联网授权弹窗（`open_plugin_consent`）；新增 `qr_login_without_network_grant_reopens_consent_instead_of_upstream_error` 覆盖缺失与拒绝两种状态（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线测试与 fmt 通过；修复后用真实数据目录经 CLI `lilt start-qr-login` 验证二维码生成成功、`qr_state=waiting` 且二维码写入 `%LOCALAPPDATA%\Lilt\qr`，`sulafat.netease`/`sulafat.bilibili` 均 `network_allowed=true`；`cargo clippy --locked --offline --workspace -- -D warnings` 通过；`cargo deny --offline check` 因 DSH 沙箱无法对 `.tools/cargo/advisory-dbs/db.lock` 取锁而未完成（非策略失败）；**未在 Android 真机复验；已提交（2027-01-01）**）。

## 2027-01-01 移除不属于本项目的 Lazer 网易云导入脚本

**新增功能**
- 无。

**修复**
- [FIX-084] 仓库仍保留从本机 Lazer 复制闭源 `lazer.netease` 到 Sulafat 插件目录的 `scripts/install-lazer-netease.ps1`，Windows 打包脚本还会把它复制进发行包 `tools/`，文档也把它描述为后备导入方式 → 删除该脚本；`scripts/build-windows-beta.ps1` 移除空的 `tools/` 目录创建与该脚本的 `Copy-Item`；`docs/PLUGINS-NETEASE.md`、`docs/LAZER-LUA-REFERENCE.md` 与 `AGENTS.md` 当前事实去掉导入脚本/回退表述，明确该闭源插件不属于本项目、不提供导入或安装入口；`docs/HISTORY.md` 作为历史记录保留不改（影响范围：`scripts/install-lazer-netease.ps1`（删除）、`scripts/build-windows-beta.ps1`、`docs/PLUGINS-NETEASE.md`、`docs/LAZER-LUA-REFERENCE.md`、`AGENTS.md`、`TODO.md`；验证口径：仅删除脚本与打包/文档清理，未改 Rust 代码，未重跑 cargo 构建测试；打包脚本通过 PowerShell 语法解析与 BOM 检查，全仓库搜索确认无 `install-lazer-netease`、`lazer.netease` 的当前功能引用（历史归档除外））。

## 2027-01-01 记录 Bern 0.8.1 / target-lexicon 0.13.6 依赖更新待评估入 TODO

**新增功能**
- 无。

**修复**
- [FIX-083] Cargo 提示 `bern-ffi`/`bern-adapter-cli` 0.7.4（可用 0.8.1）与 `target-lexicon` 0.13.5（可用 0.13.6），查得的更新日志只留在对话、未进入任务清单 → 在 `TODO.md` 新增「2027-01-01 依赖更新待评估（未开始）」小节：Bern 0.7.4 → 0.8.1（0.8.0：`Menu` 动态子节点、`Button`/`IconButton` 按住连发 `repeat`、`auto_focus` 与统一 `Esc`/IME 分发、无边框多实例 `utility` 悬浮窗、`Window(keep_screen_on:)`、`WebPage(init_script:)`、统一 Tooltip 与 `ScrollView(clip:)`、`photo`/`save_video`/剪贴板图像/Android `install_packages` 与 TV 支持、`bern-protocol` 多文件模块与多 trait 合并、胶水依赖精确 `=x.y.z`；0.8.1：七端 `Stack` 悬停 `scale`/`shadow`、Windows 凭据改 DPAPI 加密文件并自动迁移旧 Credential Manager；`bern-adapter-cli` 自身 0.7.4→0.8.1 无源码变更）与升级需同步的固定点及补丁锚点风险；target-lexicon 0.13.5 → 0.13.6（非 Sulafat 直接依赖，不在 `lilt/Cargo.lock` 与 `packaging/windows/{glue,tools}-Cargo.lock`；仅新增 `Arm64_32`/`arm64_32-apple-watchos`、z/OS 与 `Hyperlight` 三元组）；两项均标 `[ ]` 未开始（影响范围：`TODO.md`、`AGENTS.md`；验证口径：仅文档更新，未改代码、未跑构建测试；升级未实施，更新日志来自 Bern GitHub Release notes、crates.io API 与 target-lexicon `v0.13.5...v0.13.6` 对比）。

## 2027-01-01 发布 v0.4.2-beta3

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-beta3`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两个板块，内容按自 `v0.4.2-beta2` 起的 commit 生成，汇总 `FEAT-057`/`FEAT-058`/`FEAT-059` 与 `FIX-076`–`FIX-082`；tag 名使用 `v0.4.2-beta3`，与上一枚 `v0.4.2-beta2` 保持同一命名规则；另恢复 `scripts/build-windows-beta.ps1` 的 UTF-8 BOM；CI 产物待 tag 推送后构建）。

**修复**
- 无（验证口径：发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **204 passed / 4 ignored**、`cargo deny --offline check` 均通过；`git diff --check` 通过；未重跑本地打包、`bern check` 与原生/真机测试）。

## 2027-01-01 清理 artifacts 测试截图，仅保留产品展示

**新增功能**
- 无。

**修复**
- [FIX-082] `artifacts/` 混入测试/验证截图，仓库体积增大且与产品展示用途混淆 → 删除已提交的 `artifacts/lyrics-status-20270101/`、`artifacts/native-now-playing-credits-20270101/`、`artifacts/native-now-playing-rework-20270101/` 与本地忽略的 `artifacts/native-now-playing-20261227/`；保留 README 使用的产品展示图 `artifacts/native-recommendations-20261227/home.png`；新增 `artifacts/README.md` 明确该目录只放产品展示图；更新 AGENTS.md 完成口径与当前事实、移除已删除截图的文档引用，清理 `.gitignore` 过期规则，并同步 TODO.md / `docs/UI-UX-PLAN.md`（影响范围：`artifacts/`、`AGENTS.md`、`TODO.md`、`docs/UI-UX-PLAN.md`、`.gitignore`；验证口径：仅文件与文档整理，未改代码，未重跑构建测试；**已推送的历史提交仍保留这些截图对象，未改写历史，如需彻底缩小克隆体积需另行改写历史**）。

## 2027-01-01 统一三端曲库分类目录、区分纯音乐歌词状态并加固解码池补丁

**新增功能**
- [FEAT-058] Windows/Linux 曲库根目录与 Android 分类目录布局不一致（桌面只有 `Sulafat Downloads/` 且 `.lrc` 与音频同目录） → 桌面扫描时在曲库根目录创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`；本地下载写入 `Sulafat Download/`，下载歌词与本地曲目在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过、临时文件原子替换），桌面日志导出从应用目录移入曲库根 `Logs/`；旧 `Sulafat Downloads/` 在扫描时安全合并（`.lrc` 去 `Lyrics/`，其余去 `Sulafat Download/`；同内容去重、不同内容编号 `(2)`、不覆盖，旧目录清空后移除）；桌面与 Android SAF 扫描都能从 `Lyrics/` 按音频 stem、去编号 stem、元数据 `歌手 - 歌名` 关联同名 LRC（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `local_layout_migrates_legacy_downloads_without_overwriting`、`scan_folder_reads_lyrics_from_category_folder`、`saf_scan_reads_lyrics_category_folder` 单测并更新下载目标/歌词写入单测，离线 **204 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、Android aarch64 `cargo check`、`bern check --target windows/android`、Windows release 构建通过；用户退出本机应用后，短路径隔离实例原生实测：扫描夹具曲库时自动创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`，旧 `Sulafat Downloads/` 被移除，音频移入 `Sulafat Download/`、LRC 移入 `Lyrics/`，`Local Music/` 内新增 40 秒 WAV 被扫描；播放迁移后的 `01 夜曲 - 周杰伦.wav` 后 `has_lyrics=true`、`lyric_source=Lyrics 文件夹`、2 行歌词（验证截图仅本地保留，不提交）；**未在真实用户曲库执行迁移（避免改动个人文件），未在 Linux 实测**）。
- [FEAT-059] 正在播放页空歌词区固定显示“暂无歌词 / 正在使用本地歌词与在线歌词源查找匹配内容”，纯音乐与“在线源未找到”无法区分 → `Snapshot` 新增 `lyrics_lookup_busy`/`lyrics_instrumental`；本地在线补全与在线曲目歌词获取按真实状态显示：查找中“正在查找歌词”、纯音乐“纯音乐 / 请欣赏~”、未找到“未找到歌词 + 具体 lyric_note”；`interpret_online_lyrics` 识别 Lua `lyrics` 候选的 `pureMusic` 标记并把纯音乐作为明确结果缓存（不再当失败/继续回退），`OnlineLyric` 新增 `instrumental`；`sulafat.netease` 在 `pureMusic`/`nolyric`（含回退接口）返回 `{ { pureMusic = true } }`，`sulafat.bilibili` 在 LRCLIB 仅命中 instrumental 时返回 `{ pureMusic = true }`（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`../sulafat-plugins/plugins/sulafat.netease/ncm/catalog.lua`、`../sulafat-plugins/plugins/sulafat.bilibili/bili/lyrics.lua`、`../sulafat-plugins/AGENTS.md`、预览 `vibe_images/sulafat-now-playing-lyrics-status-preview.png`；验证口径：新增 `online_lyrics_pure_music_marker_is_distinct_from_missing`、`local_media_lookup_reports_pure_music_instead_of_failure`、`applying_pure_music_clears_busy_and_marks_instrumental` 单测，离线 **204 passed / 4 ignored**、fmt/clippy/deny、Android `cargo check`、`bern check --target windows/android`、Windows release 构建通过；用户退出本机应用后，短路径隔离实例原生实测 3 种空歌词状态：无在线网关时 `lyrics_lookup_busy=false`、`lyrics_instrumental=false`、`lyric_note=本地文件中没有找到逐行歌词。`，界面显示“未找到歌词 / 本地文件中没有找到逐行歌词。”；启用带 2.5 秒延迟的 local fixture 插件（`search` 返回匹配歌曲、`lyrics` 返回 `{ pureMusic = true }`）播放无词曲目，查找期间 `lyrics_lookup_busy=true` 且界面显示“正在查找歌词 / 正在使用本地歌词与在线歌词源查找匹配内容”，约 7 秒后变为 `lyrics_lookup_busy=false`、`lyrics_instrumental=true`、`lyric_note=Pure Fixture 标记这首歌为纯音乐，没有歌词。` 且界面显示“纯音乐 / 请欣赏~”，`lyrics/online_local_*.json` 缓存生成（验证截图仅本地保留，不提交）；**UI 变更与预览已确认并提交（e515ffb）；插件仓库改动已提交（c8ed3e8），但用户已安装的插件副本未更新；未用真实在线纯音乐曲目实测；未在 Android 真机/Linux 实测**）。

**修复**
- [FIX-080] Android 设备升级后同时出现 `Sulafat Download`（beta2 新下载）与 `Sulafat Downloads`（旧目录名遗留）两个文件夹；设备取证 `/sdcard/.Sulafat` 下新目录 3 首新文件、旧目录 2 首 12-30/31 旧文件，现有“复用已有文件夹”逻辑本身正常、重复来自旧版目录名 → `scripts/patch-android-runtime.py` 的 `exportPath` 补丁新增 legacy 合并：导出 `Sulafat Download` 时把旧 `Sulafat Downloads` 内文件用 `moveDocument` 移入新目录（同名先 `renameDocument` 编号、不覆盖），旧目录为空后用 `deleteDocument` 移除，失败则保留旧目录不丢文件；`ensure_saf_layout`/下载/歌词导出仍沿用精确名称复用逻辑（影响范围：`scripts/patch-android-runtime.py`；验证口径：对当前生成文件与模拟“全新生成”文件各运行补丁两次幂等、`python -m py_compile`、Gradle `:app:compileDebugKotlin` 成功、`bern check --target android` 通过；**用户取消了设备端手动合并，未改动手机文件；需安装含该运行时补丁的新 APK 后由应用自动迁移，未真机验证**）。
- [FIX-081] FIX-079 的 WinUI 解码池补丁审查加固：`ReleaseSlotLocked` 的循环原先用 `auto const& sig` 引用 deque 元素，虽只在 erase 前使用，但对象生命周期依赖隐式约定；`best` 只保存 `size_t` 索引（删除更靠后的 stale waiter 不影响它，删除当前项不会成为 best，`continue` 不递增索引正好检查移入的下一项），`next` 通过 `std::move` 接管 shared_ptr、`cancelled` 拷贝保活，3 处调用（`ReleaseSlot`/`FinishAcquire`/`AbandonWait`）都在同一 `State::lock` 下执行 → 循环改为 `auto sig = state.waiters[index]` 的 shared_ptr 拷贝，`cancelled.push_back(std::move(sig))` 明确保活；`scripts/patch-winui-runtime.py` 改为 fail-closed：锚点出现 0 次或多次都失败，已含 marker 时必须完整匹配预期函数体否则失败且不写入，PCH marker 更新为 `-lilt-decodepool-shared-owner`（影响范围：`scripts/patch-winui-runtime.py`；验证口径：`patch_one` 负例（锚点缺失/重复、marker 残留但函数体改变）均失败且不写文件、正例幂等，Bern 重新生成运行时后构建期自动应用新补丁，Windows release 构建成功并重建 PCH，生成运行时含 `auto sig = state.waiters[index]`；**未做旧版并发压力复现与长期稳定性测试**）。

## 2027-01-01 修复 WinUI 图片解码池释放槽位崩溃

**新增功能**
- 无。

**修复**
- [FIX-079] Sulafat Windows 16:25:42 发生 APPCRASH：`lilt.exe` 访问冲突 `0xc0000005`、模块内偏移 `0xbaa832`，WER 报告已落盘；符号化命中 `bern::islands::B::DecodePool::ReleaseSlotLocked`（生成的 `bern_ui_widgets.inl:7038` 的 `next->granted.store`），崩溃前正在批量生成封面缩略图 → Bern 0.7.4 WinUI 生成运行时在遍历 `std::deque` 等待者时保存迭代器 `best`，随后 `waiters.erase(it)` 删除中间的 stale waiter 会使 `best` 失效，后面的 `std::move(*best)` 与 `next->granted.store` 变成释放后使用；改为用 `hasBest`/`best` 索引遍历与删除，不再跨 `erase` 持有 `deque` 迭代器。补丁加入 `scripts/patch-winui-runtime.py`，构建期由 `scripts/windows-cargo-shim.rs` 应用；PCH marker 改为 `-lilt-decodepool-index` 触发一次性 PCH 重编译（影响范围：`scripts/patch-winui-runtime.py`、`lilt/target/bern/windows/app/runtime/bern_ui_widgets.inl`（生成物，不直接提交）、`AGENTS.md`、`TODO.md`；验证口径：补丁脚本在当前生成运行时上应用成功且再次运行幂等，`bern build --target windows --release` 成功且日志显示补丁与 PCH 重编译、生成的运行时含 `decode pool index selection`，安装目录 `lilt.exe` 16:31 更新并重启运行正常；**未做旧版并发压力复现，未做长期稳定性测试**）。

## 2027-01-01 修复歌词/翻译补全、收藏网关隔离、文件关联缩略图并新增曲目右键操作

**新增功能**
- [FEAT-057] 本地曲目缺少“在资源管理器中打开”和“删除此文件”操作，删除需在确认后进入系统回收站 → 新增协议命令 `reveal_track_file`（`lilt-core` 转发；后端通过 `bern::platform::reveal_path` 定位本地文件）与 `delete_track_file`（复用 `trash::move_to_trash` 移入系统回收站，并同步清理曲库、打开列表、播放队列、本地喜欢/喜欢时间/在线映射、歌词缓存，保存状态与队列；非本地文件或缺失文件返回错误）；曲目右键菜单与行“更多操作”菜单新增“在资源管理器中打开”“删除此文件”，删除前弹出原生确认框（Alert），在线曲目禁用；确认框文案说明会从曲库、播放队列和本地喜欢中移除（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`vibe_images/sulafat-track-menu-preview.png`、`vibe_images/sulafat-track-delete-confirm-preview.png`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **198 passed / 4 ignored**、`cargo deny --offline check`、Android 目标 `cargo check`、Windows `bern check` 与 release 构建通过；隔离实例实测 `reveal_track_file` 成功打开资源管理器并定位文件、`delete_track_file` 将测试副本 `2184.flac` 移入回收站且曲库/队列剩 1 首并给出成功反馈；菜单与确认框预览已生成，**UI 变更待用户确认**；未在 Android/Linux 实测，未在真实用户曲库执行删除）。

**修复**
- [FIX-076] 本地曲目缺歌词时只选第一个启用网关且不用已有 `local_online_links`，已有原词但缺翻译时也不补翻译；下载歌词只写原文 → 本地媒体补全改为优先使用映射插件与 `remote_id` 直接取歌词，缺失或失败后按启用顺序回退其余网关；本地已有原词、存在有效映射但缺翻译时以“需要翻译”模式查找，只接受含翻译的结果并按时间戳 ≤1s 合并到原词（不覆盖已有翻译、原文和来源；缓存命中也在进入播放页时合并）；下载歌曲的 LRC 在网关返回 `translation` 时合并为原词+翻译同时间戳的标准 LRC，SAF 导出同样带翻译；成功后更新 `lyric_note` 不再停在“正在查找”（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 5 个后端单测覆盖网关顺序、翻译合并、LRC 导出、链接直取与跳过无翻译网关，离线测试 **198 passed / 4 ignored**、fmt/clippy/deny 通过；Windows release 隔离实例真实 `sulafat.netease` 插件实测：启用哔哩哔哩时带网易云映射的 `Asking for It` 约 2 秒进入 `has_lyrics=true` 且 `has_lyrics_translation=true`；内嵌 67 行英文原词、无翻译无封面的版本约 8 秒补出中文翻译并补上封面；**Android 新 APK 未构建/未真机安装，真机仍为旧构建；未用真实 B 站账号验证**）。
- [FIX-077] 收藏同步只取当前 `account_gateway`，若选中视频平台且声明 `favorites-as-playlists` 则普通音乐源收藏同步被跳过，旧视频平台收藏仍可能留在“我喜欢”；Android 真机安装的 `sulafat.bilibili` 为 v0.1.0，能力列表没有 `favorites-as-playlists`，`online_favorites` 中存在 885 条哔哩哔哩记录 → `favorite_gateways` 改为遍历所有启用且声明普通 `favorites` 的网关，并显式排除 `favorites-as-playlists`；`favorites_as_playlists_gateways_stay_out_of_my_likes_sync` 单测改为验证选中视频平台时仍返回普通音乐网关、旧记录由 `prune_online_favorites_sources` 清理（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线测试 **198 passed / 4 ignored**、fmt/clippy/deny 通过；桌面状态仅网易云收藏、Android 真机已核对状态与插件清单；**Android 真机仍需把 `sulafat.bilibili` 从 v0.1.0 升级到仓库 v0.1.1 并重新加载/安装新 APK 后才能真正隐藏视频平台收藏并同步普通音乐源；未在真机安装验证**）。
- [FIX-078] 将默认打开方式设为 Sulafat 后，资源管理器仍显示关联应用图标而非媒体缩略图；本应用 ProgID `dev.lilt.player.file` 没有缩略图 ShellEx → Windows 上首次初始化时为该 ProgID 注册系统媒体缩略图处理器（`ShellEx\{e357fccd-a995-4576-b01f-234630154e96}` 与 `{BB2E617C-0920-11d1-9A0B-00C04FC2D6C1}` 指向 `{9DBD2C50-62AD-11D0-B806-00C04FD706EC}`，并写 `PerceivedType=audio`），只写 HKCU 当前用户本应用键，不改默认关联；缺失时发送 `SHChangeNotify(SHCNE_ASSOCCHANGED)`。验证：Windows release 隔离实例启动后注册表出现两个 ShellEx 键；用 `IShellItemImageFactory` 256px 取临时 FLAC 副本缩略图为内嵌专辑封面；**Windows 11 资源管理器“详细信息”视图不显示缩略图（系统限制，实测仍显示关联应用图标），只有大/中图标等视图使用缩略图；未实现自定义图标处理器，未在用户真实资源管理器视图切换验证**。

## 2027-01-01 发布 v0.4.2-beta2

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-beta2`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两个板块，内容按自 `v0.4.2-beta1` 起的 commit 生成，汇总 `FEAT-055`/`FEAT-056` 与 `FIX-071`/`FIX-072`/`FIX-073`/`FIX-074`；tag 名使用 `v0.4.2-beta2`，与上一枚 `v0.4.2-beta1` 保持同一命名规则，避免应用内更新比较误判；CI 产物待 tag 推送后构建）。

**修复**
- 无（验证口径：发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo deny --offline check` 均通过；`git diff --check` 通过；未重跑本地打包、`bern check` 与原生/真机测试）。

## 2027-01-01 补归档 2026-12-28 历史并恢复 AGENTS 截断

**新增功能**
- 无。

**修复**
- [FIX-075] 提交 `40d0160` 把 `AGENTS.md` 在 `2026-12-29 发布 v0.4.1-alpha.7` 条目中途截断，丢失 2026-12-28 历史记录与 AGENTS 当前事实章节（架构、构建、验证基线等），且 `docs/HISTORY.md` 未同步 → 从 `72733ed` 恢复 `2026-12-29 发布 v0.4.1-alpha.7` 完整条目及第 1–9 节当前事实（并重新应用 Bern 0.7.4 当前事实更新），把被删的 10 个 `2026-12-28` 历史章节补归档到 `docs/HISTORY.md`，同步 AGENTS 顶部与第 9 节的归档切点为 `2026-12-28` 及更早，并同步 `TODO.md`（影响范围：`AGENTS.md`、`docs/HISTORY.md`、`TODO.md`；验证口径：文档变更，核对 10 个 `2026-12-28` 标题均可从 HISTORY 检索、AGENTS 第 1–9 节与完整 alpha.7 条目存在且无截断，`git diff --check` 通过；未跑构建/测试）。

## 2027-01-01 升级 Bern 0.7.1 → 0.7.4

**新增功能**
- 无。

**修复**
- [FIX-074] 项目固定 Bern 0.7.1，glue、vendored GTK 与 Windows lockfile 都锁定在旧版本，且 0.7.1 CLI 与 caret 依赖存在升级漂移风险 → 全量升级到 Bern 0.7.4：`lilt/Cargo.toml` 改为 `bern = "=0.7.4"` 并同步 `lilt/Cargo.lock` 与 `packaging/windows/{glue,tools}-Cargo.lock`；CI `BERN_VERSION`/步骤名与本地 `.tools/bern-cli/bern.exe` 升到 0.7.4；`scripts/linux-cargo-wrapper.sh` 的 glue 固定规则改为 `=0.7.4`；`lilt/vendor/bern-gtk` 升级到 0.7.4 并保留 `LazyGrid`/`LazyRow` 的 dispose 修复、回归测试与 `tests/faulty_server` 夹具；脚本与当前文档里的版本说明同步到 0.7.4（影响范围：`lilt/Cargo.toml`、`lilt/Cargo.lock`、`packaging/windows/{glue,tools}-Cargo.lock`、`.github/workflows/multiplatform-beta.yml`、`scripts/linux-cargo-wrapper.sh`、`scripts/build-windows-beta.ps1`、`scripts/patch-android-runtime.py`、`scripts/patch-android-version.py`、`scripts/patch-winui-runtime.py`、`lilt/vendor/bern-gtk/**`、`lilt/Bern.toml`、`lilt/deny.toml`、`docs/BETA-RELEASE.md`、`docs/ARCHITECTURE.md`、`AGENTS.md`、`TODO.md`；验证口径：隔离副本使用 crates.io 真实 Bern 0.7.4 完成依赖解析（仅 9 个 Bern crate 变化）、`cargo check --workspace --offline`、`cargo test --workspace --offline` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、Android target `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`、`bern check --target windows/android/linux`（56 components / 3 windows，0.7.4 CLI）通过；隔离副本内 `bern build --target windows`（0.7.4 生成的 xaml-islands debug 应用，复用本机 SDK/NuGet 缓存）构建成功；隔离副本 `bern eject --target android` 生成物上的 runtime/顶栏/圆角菜单/Popover 补丁与 versionCode 补丁均成功且幂等（`0.4.2-beta1` → 402201）；旧 Windows lockfile 对新 `^0.7.4` 清单在 `--locked` 下不兼容的问题已通过重新生成解决；本工作树 `cargo test`/clippy/deny/fmt 与三端 `bern check` 通过；**`lilt/vendor/bern-gtk` 只完成 manifest/rustfmt 校验，未做 Linux 编译或运行；未构建 Android APK/Gradle，未在 Android 真机/模拟器验证；未在 Windows 启动 0.7.4 新应用做运行时冒烟（随后已在播放页任务中经 0.7.4 release 构建并原生冒烟）；已随播放页改动同批提交（2027-01-01）**）。

## 2027-01-01 播放页二级菜单圆角（用户已确认并提交，2027-01-01）

**新增功能**
- 无。

**修复**
- [FIX-073] 播放页二级菜单在 Windows 上仍是直角卡片、Android 的 Material 3 菜单只有 4dp 圆角，与页面 14–16 圆角不一致，且选中项与弹层缺少强调色/透明感 → 循环模式与音质菜单由原生 `Menu` 改为 `PopoverButton`（自绘菜单行：`Button.menurow` 静息透明、悬停/按下使用主题浅色反馈；选中行使用强调色 0.16 透明度底色 + 强调色文字/图标/勾选标记），新增草稿 `now_mode_open`/`now_quality_open`，模式或音质变化后由 `Watch` 自动收起；移除 `PopoverButton` 的不透明背景覆盖，Windows 构建期由 cargo shim 在 Bern 生成后、MSBuild 编译前调用 `scripts/patch-winui-runtime.py`：给生成的 `FlyoutPresenter` 样式补 12 圆角（Bern 0.7.4 的 `PresenterTheme` 只查 `Application.Resources`、找不到合并字典里的默认样式，系统 XAML 把弹层画成直角；`MenuFlyoutPresenter` 模板不响应 `CornerRadius`，所以页面菜单改用 `PopoverButton`），并改写 `MakePopover()` 的系统 XAML material 分支，直接使用 `surface.raised` 的 alpha 204 半透明 `SolidColorBrush`（`InAppAcrylic(dark)` 在本系统 XAML 运行时实测回退为不透明画刷），使弹层成为可透出页面/封面的半透明圆角卡片；给生成 `build.bat` 的 PCH KEY 追加固定后缀 `-lilt-translucent-popovers`，首次重建 PCH、后续复用；`scripts/windows-cargo-shim.rs` 由 `scripts/build-windows-beta.ps1` 与 Windows CI 步骤编译并前置到 PATH（`LILT_REAL_CARGO` 指向真实 cargo）；Android 由 `scripts/patch-android-runtime.py` 将生成的 `BernViews.kt` `BernMenu` DropdownMenu 与 `BernFeatures.kt` `BernPopoverButton` 的 Surface/DropdownMenu 改为 `RoundedCornerShape(14.dp)`，并给 `containerColor` 使用 `surfaceContainer.copy(alpha = 0.88f)`；Linux 无需改动，libadwaita 1.7.6 的 `popover > contents` 已是 15px 圆角（WSL Debian 包 CSS 核对，Linux 仍使用原生主题背景，未加透明处理）。（影响范围：`lilt/lilt-ui/src/lib.rs`、`scripts/patch-winui-runtime.py`、`scripts/windows-cargo-shim.rs`、`scripts/patch-android-runtime.py`、`scripts/build-windows-beta.ps1`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`、`vibe_images/sulafat-now-playing-{mode-menu,quality-menu,volume-popover}-preview.png`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo deny --offline check`、`bern check --target windows`/`--target android`（56 components / 3 windows）通过；Windows `bern build --target windows --release`（Bern 0.7.4 CLI，经 shim 自动注入补丁）成功，隔离实例 1850×1150 原生截图确认循环模式、音质、音量弹层为半透明圆角卡片（可透出封面/页面）、选中项有强调色底色与强调色文字/图标/勾选、菜单行静息透明，`u... (line truncated to 2000 chars)

## 2027-01-01 播放页视觉、控制区与三态进度条重做（用户已确认并提交，2027-01-01）

**新增功能**
- [FEAT-055] 正在播放页的专辑标签无法打开在线专辑（在线歌曲只有专辑标题与艺术家，`open_album` 只查本地/已加载艺术家专辑）→ `lilt-lua` 新增 `search_albums`（`search` + `types: ["albums"]`）；`lilt-backend` 新增严格匹配专辑标题与艺术家的 `pick_online_album` 和 `run_online_album_lookup_worker`（同一网关内先按标题解析远程专辑，再调用 `albumSongs` 拉曲目），`open_album` 对当前在线曲目回退到带占位 id 的在线专辑页并异步加载，`OnlineTaskResult::AlbumLookup`/`apply_online_album_lookup` 回填远端 id、曲目和错误状态，在线专辑封面/曲目复用既有缓存与 `play_online_track`；未知专辑仍返回 `unknown_album`（影响范围：`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `online_album_picker_requires_exact_title_and_matching_artist`、`online_album_lookup_resolves_title_and_tracks_through_one_gateway`、`current_online_album_link_opens_online_album_page` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；**未用真实网易云/哔哩哔哩账号或真实在线曲目实测专辑解析与播放，仅用通用 Lua 夹具网关验证**）。
- [FEAT-056] 进度条无法区分已播放、已缓冲与尚未缓存，且原生细线控件的触控热区和拖动反馈不足 → `now_seek_bar` 自绘同一条三态轨道：原生 Slider 以 `opacity: 0` 叠在上层保留真实指针/触控热区、焦点与无障碍，底层用 1000×80 基尺度的 `ScaleBox`、`seektrack` 轨道（`control.track`，圆角 12）、`seekplayed`/`seekbuffered` 两个主题强调色段（缓冲段透明度 0.42）和 `seekthumb` 胶囊滑块绘制；`Snapshot` 新增 `seek_preview_active`、`seek_position`、`seek_played_width`、`seek_buffered_width`、`seek_thumb_x/y/width/height`，命令新增 `preview_seek(f64)`、`seek_from_bar(f64)`（供草稿绑定的滑块拖动预览与松手提交）；`preview_seek` 通过 500ms 内两次样本确认真实拖动并忽略播放同步回显/挂载首帧，拖动期间冻结进度并显示格式化时间，松手由 `seek` 提交并清空预览，滑块由 28×64 放大到 36×80、y 8→0；`StreamGate` 记录总字节，后端用下载字节计算缓冲比例；桌面与紧凑布局共用 `now_seek_bar`，紧凑行高 48，Android 保留 Material3 Slider 的原生触控热区（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/crates/lilt-audio/src/lib.rs`；验证口径：新增 `seek_preview_splits_played_buffered_and_uncached_segments` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（54 components / 3 windows）通过；Windows release 1850×1150 隔离实例原生实测：鼠标拖动时预览时间显示为 3:08、`seek_preview_active=true`、滑块放大到 36×80、松手后进度跳到 3:08 且恢复 28×64，静止播放与页面重挂载后进度持续前进；**未在 Android 真机/模拟器验证自绘条、触控热区与拖动动画，未用真实在线流验证三段缓冲的原生显示（在线未缓存段在当前原生截图中未出现，仅单测与预览图中的示意条覆盖），未在 Linux 实测**）。

**修复**
- [FIX-072] 正在播放页信息层级与操作语义混乱：艺术家是带底色的标签、专辑字号更小且在另一行；上一曲/播放/下一曲、循环、队列、音量全部挤在一行且权重相同，进度条下还显示“列表循环”；顶部四宫格图标语义不清；音质“音质 极高 ▾”像设置页文本；无歌词区是三行左对齐的调试式说明 → 艺术家/专辑改为 `Flow` 同一行、相同 body 字号（桌面/大屏/紧凑分别为 19/26/17）、同强调色常规字重、静止无底色，既有 `Button.infolink` 仅悬停/按下显示反馈，专辑文字绑定在线/本地 `open_album`；播放控制拆为核心三键（桌面高 48/64/48、字号 24/26/24；紧凑 44/60/44、字号 22/24/22）、辅助循环菜单与队列（高 34、字号 16）、右侧独立音量弹出层（高 34），删除底部模式文字；循环按钮改为 `now_mode_menu`（列表循环/单曲循环/随机播放/顺序播放四项、当前项勾选、顺序播放时整体透明度 0.45），新增直接选模式的 `set_play_mode` 命令（保留 `cycle_mode`）；移除 `now_open_album` 四宫格图标（专辑标题已是入口）；音质菜单去掉“音质”前缀并包入 `qualitychip` 半透明描边胶囊；无歌词区在歌词列内垂直/水平居中显示“暂无歌词”和一行简短说明，移除 `lyric_note` 与第三行开发者说明（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`vibe_images/sulafat-now-playing-{rework,seek,mode-menu}-preview.png`；验证口径：新增 `set_play_mode_selects_the_requested_mode_without_cycling` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（54 components / 3 windows）通过；Windows release 隔离实例启动 `Last To Fall` 夹具后原生截图确认艺术家/专辑同行同字号、三组控制层级、音质胶囊、信息/喜欢两枚操作图标、居中空歌词和原生模式菜单；`ui activate` 切换模式后状态 `play_mode` 与勾选项一致；预览图 `vibe_images/sulafat-now-playing-rework-preview.png`、`vibe_images/sulafat-now-playing-seek-preview.png`、`vibe_images/sulafat-now-playing-mode-menu-preview.png` **主界面与二级菜单圆角均已由用户确认（2027-01-01）并提交**；未在 Android 真机/模拟器验证紧凑端视觉与模式菜单，未在 Linux 实测）。

## 2027-01-01 修复 B 站 AAC/M4A 容器声道缺失被误判为 0 声道

**新增功能**
- 无。

**修复**
- [FIX-071] B 站 DASH `audio/mp4`（AAC-LC）经 Symphonia 探测时 `codec_params.channels=None`，宿主 `Playback::open_inner` 把未知声道当成 0 声道拒绝，点播后约 1.4 秒报 `unsupported audio: 0-channel audio is not supported (mono/stereo only)` 并清理缓存，实际解码器可输出双声道 → `lilt-audio` 新增 `validate_channel_count`：只拒绝明确的非 1/2 声道，`channels=None` 时放行并在每个解码包后用实际 `SignalSpec` 声道数复核；`lilt-backend` 的 `AudioEvent::Error` 分支在当前为在线曲目时同步更新 `online_status`，不再残留“正在播放…缓存”；新增 AAC M4A 夹具 `lilt/fixtures/music/04 aac sample.m4a` 与单测 `decodes_aac_m4a_when_container_omits_channel_count`、`explicit_non_mono_stereo_channel_counts_are_rejected`（影响范围：`lilt/crates/lilt-audio/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/fixtures/music/04 aac sample.m4a`、`AGENTS.md`、`TODO.md`；验证口径：修复前新单测复现 0-channel 失败，修复后 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、离线 `cargo test --locked --offline --workspace` **188 passed / 4 ignored** 通过；用 `HEAD + 本次修复` 的干净工作树通过 `bern check --target windows` 并构建 Windows release，安装到本机后用 `lilt` CLI 实测 `sulafat.bilibili:song:BV1BZbSzZEGT` 约 **1.66 秒**进入 `playing=true`，恢复音量后进度正常推进（0:27），6,201,843 字节缓存保留；**Android/Linux 实机未验证；在线错误状态文案未单独注入失败复测**）。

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
- [FEAT-054] Android 浏览页与正在播放页视觉割裂、播放页控件悬在上方、空歌词提示占位 → 完成紧凑端统一与正在播放改版：全站共用画布与 `16`/`14` 圆角与 1px 描边，迷你条与五等分标签栏合并为贴底播放台（无悬浮卡片/阴影，选中态统一为强调色胶囊且不改变布局）；手机页头收敛为“标题 + 一行摘要”（首页/搜索/音乐库/歌单/设置）；搜索分类改为强调色胶囊按钮，专辑/艺术家改 2 列（艺术家紧凑为竖排头像卡），单页结果隐藏翻页条，音乐库紧凑列表去掉表头；正在播放紧凑页回到统一画布（仅桌面保留整屏模糊封面氛围），移除音量键与重复曲目行；大封面（280dp）下新增 4 行歌词预览（当前行 + 后 3 行；`Snapshot.lyric_preview` 由 `sync_lyrics_inner` 按当前行截取，`has_lyrics_translation`/`has_lyrics_romanization` 标记轨道可用性），曲目信息与工具行下移到进度条上方，进度与播放控件贴底；右上角 `…` 改为 `PopoverButton`（session `now_more_open`）收纳 封面/歌词、翻译、罗马音、歌曲信息，其中「翻译」「罗马音」仅在当前歌词存在对应轨道时出现（文案不再用“翻译显示”），选择后通过 `Watch` 自动收起；无歌词时只显示大封面与曲目信息，不再显示三段空歌词提示；歌词解析新增 `romanization`/`romanLyric`/`romaji`/`rlyric` 轨道（按时间戳 ≤1s 对齐，`LyricLine.romanization`），新增持久化 `lyrics_hide_translation`（默认 false=显示翻译）/`lyrics_show_romanization`（默认 false）与命令 `set_lyrics_translation`/`set_lyrics_romanization`，翻译/罗马音开关作用于桌面/紧凑/大字阶歌词与预览行；Android 主窗口通过构建期运行时补丁跳过 Bern 自动顶栏，并在 Android 目标给运行时 palette 追加 `surface.canvas` 等角色，使状态栏/Scaffold 与画布同色（桌面窗口参数与标题栏不变）（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`scripts/patch-android-runtime.py`、`AGENTS.md`、`TODO.md`、`docs/UI-UX-PLAN.md` 与 `vibe_images/sulafat-android-*` 预览；验证口径：`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（backend 115、lua 57；新增 `lyric_preview_keeps_current_and_next_line_with_source_flags` 并扩展罗马音解析断言）、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、`bern check --target windows`/`--target android`（52 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 临时以 412dp 窗口/紧凑断点构建隔离实例（8 张真实专辑 + 1 首带封面与 LRC 的 Shinedown 测试曲），原生截图核对首页四组推荐、搜索（竖排艺术家卡）、音乐库、歌单、设置、正在播放四行歌词预览、翻译开关、无歌词仅大封面、深色外观；`ui inspect` 核对 `…` 弹出层只在有翻译时列出「翻译」、无罗马音时不出现「罗马音」；原生预览 `vibe_images/sulafat-android-native-{... (line truncated to 2000 chars)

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

## 1. 硬约束与文档职责

- **唯一正式主线是 `lilt/`**：Rust 引擎 + Bern 0.7.4 生成的原生界面（WinUI 3 / XAML Islands），交付为不携带 Node.js、Chromium 或 WebView 的原生单二进制应用。
- 禁止用 Electron、Tauri/WebView2、PWA、Node 本地服务或 HTML 前端壳替代原生主线；旧 Node + Edge/Chrome 预览（原 `legacy-desktop/`）已移除，**不要重新接回构建或交付**。
- `.tools/` 是未入库的本工作区工具链（Rust / Cargo registry / Bern CLI / 短临时目录），是本地构建依赖，**不要删除**。实际工作区根目录是 `C:\Users\houmu\Documents\deepseek-harness\Player`（不是文档旧称“播放器”）。
- **路径长度硬约束（约 100 字节）**：启动/调试/打包原生应用时，**不要**把可执行文件、生成的 CLI、`LILT_DATA_DIR`、夹具库或 `TEMP`/`TMP` 放在长路径下。Bern IPC 套接字位于 `%TEMP%\bern-<16hex>\`，路径超过约 100 字节会导致实例启动后立即退出（exit 0、无控制通道）、`os error 10013` 或 CLI 报 `no running engine was found`；这不是应用崩溃。运行原生应用时统一把 stage、夹具和 `TEMP`/`TMP` 放到短 ASCII 目录（例如 `%LOCALAPPDATA%\Temp\sv`），启动后用随包 `bin\lilt.exe state` 确认实例存活。控件的套接字路径还追加 `\bern-<16hex>\<14hex>.windows.sock`，自定义 `BERN_IPC_DIR` / 短临时目录自身必须 ≤50 字节。
- **不要夸大能力**：Lua 支持只是 Lazer Lua API v1 的一个子集；Luau（mlua）不等价于 Lazer 使用的 Lua 5.3，不能称为“完整 Lazer 兼容”。只有经过真实原生构建、控件/UIA 操作或实测指标的项才可标 `[x]`；没做或没验证的写 `[~]`/`[ ]`，假设不得写成事实。
- **平台只保留通用接口，具体平台实现交给 Lua 插件**：登录（含二维码/Cookie）、收藏、歌词、取流、搜索等能力由插件 `describe` 声明与通用 operation 驱动；平台侧不得硬编码某个音乐平台的协议、URL 或网关优先级。新增能力先扩展通用接口与插件声明，再由各平台 Lua 插件实现。
- **闭源插件 `lazer.netease`（License: Private）不属于本项目，不得复制进仓库或打进发行 ZIP**；仓库不提供该插件的导入脚本、安装入口或回退支持，只维护 clean-room 的 `sulafat.netease`。
- **文档分工**：
  - `README.md`：人类向，只写项目级、相对稳定的定位与特点。不写当前测试版的特定环境与前提、某个 beta 才有的界面细节、版本验证摘要、工程实现、测试边界、发行产物或构建命令。
  - `AGENTS.md`（本文件）：AI 向的工程事实、能力/边界、构建测试基线与重启指引。
  - `TODO.md`：AI 向的任务列表（`[x]` 已实测、`[~]` 部分实现或缺验证、`[ ]` 未做）。
  - `docs/BETA-RELEASE.md`：当前版本验收记录；`docs/HISTORY.md`：历史逐轮记录归档（不默认加载）。

## 2. 当前版本基线（v0.4.3-alpha.2，2027-01-02）

- 当前发行标签：`v0.4.3-alpha.2`（`lilt/Bern.toml` 应用版本 `0.4.3-alpha.2`，验收见 `docs/BETA-RELEASE.md`）；历史版本序列：`v0.4.3-alpha.1`、`v0.4.2-beta3`、`v0.4.2-beta2`、`v0.4.2-beta1`、`v0.4.2-alpha.3`、`v0.4.2-alpha.1`、`v0.4.1-alpha.8`、`v0.4.1-alpha.7`、`v0.4.1-alpha.6`、`v0.4.1-alpha.5`、`v0.4.1-alpha.4`、`v0.4.1-alpha.3`、`v0.4.1-alpha.2`、`v0.4.1-alpha`、`v0.3.4-rc1`、`v0.3.3`、`v0.3.2-beta.2`、`v0.3.2-beta.1`、`v0.3.1`、`v0.3.0-beta.6`。平台：Windows x64、Linux x86_64/arm64、Android arm64；工具链：rustc 1.100.1 / cargo 1.100.1 / Bern 0.7.4。
- 当前能力摘要：本地曲库扫描与两级缩略图、专辑聚类/分页、队列分页与拖拽排序、全量歌词跟随、歌词三层视觉状态（FEAT-029）、确定性每日专辑推荐（FEAT-030，四类板块补齐）与播放队列意图/持久化（FEAT-031）、本地缺失封面/歌词自动在线补全（FEAT-034）、系统“打开方式”/外部文件直接播放、Android SAF 媒体库与下载/导出文件夹选择（无所有文件访问权限）、音频输出流断开自动重建、Lua 插件管理（启用开关、卸载、网络授权、商店哈希校验、控制台）、外部 `sulafat.netease`/`sulafat.bilibili` 插件、在线播放边下边播与完整缓存秒开（FEAT-027）、在线流缓存治理/运行时可调配额与清理（FEAT-032/033）、按 Lua 来源分组的远程歌单同步与按需曲目缓存（FEAT-053）、远程歌单整单进入播放队列并在重启后保留（FIX-091）、按来源收起远程歌单并记住折叠状态（FEAT-067）、Windows/Linux/Android 直连固定 IP + rustls HTTPS 与平台代理传输（FEAT-028/FIX-040）、显式 Fake-IP 策略与存储设置、导出错误日志到 SAF、独立更新模块（FEAT-062/063：应用与 Lua 插件两套独立更新策略、默认自动检查且每 24 小时最多一次、手动安装/自动下载需确认、SHA-256 校验、插件版本目录原子切换与启动失败回滚）、缓存治理（FEAT-068/069/070、FIX-109/110/112/113/114/115：缩略图内存层与容量/磁盘 LRU、缓存目录迁移、内嵌封面 7 天孤儿回收、在线原图 128 MiB LRU 与缺失重拉、SHA-256 键与元数据索引）。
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
│  ├─ lilt-ui/                Sulafat 设计的 Bern 原生界面（56 个组件 / 3 个窗口）
│  └─ crates/                 lilt-domain / lilt-audio / lilt-lua（Lazer 风格运行时）
├─ examples/plugins/          Lua 插件示例（manifest.json + entry.lua）与接入边界说明
├─ docs/                      架构、当前版本验收、历史归档、Lua 参考、UI 规划、网易云插件文档
├─ artifacts/                 产品展示图（只放 README/发行页展示用图；不放测试截图）
├─ licenses/                  Bern 与 Fluent 图标许可
└─ .github/workflows/         多平台 CI 构建与发布
```

### 3.2 共享后端、Snapshot 与事件

- `lilt-backend` 持有曲库/队列/播放/歌单/推荐/流缓存/Lua 运行时等全部可变状态；`lilt-core` 只做 Bern 协议适配。持久化仍是 Backend 独占写入的 `state.json`，**没有 SQLite**。
- `lilt-protocol` 的状态类型为 `#[state] Snapshot`，含 `backend_revision: i64`；适配层在命令或 `wake` 后拉取新快照并生成 `BackendEvent::SnapshotPublished { revision }`。CLI `state` 外层 `revision` 是 Bern 自身快照发布计数；`values.backend_revision` 是共享后端的权威修订号（首次 `wake` 初始化持久化、音频 worker 与扫描计划，初始 `backend_revision` 可比 Bern 外层高一位）。前后端仍在同一原生进程内，事件是进程内日志。
- **系统“打开方式”/外部文件（FEAT-016）**：`lilt/Bern.toml` 的 `[[app.opens]]` 声明 `.flac/.mp3/.wav/.ogg/.oga/.m4a/.aac`；Windows 由 `setup.exe` 写入 `OpenWithProgids`/`Capabilities\FileAssociations` 与右键菜单。引擎在 `LiltEngine::wake()` 调 `bern::files::take_opened()`，经 `bern::files::file_path()` 转本地路径后调 `Backend::open_files`（只接受 `AUDIO_EXTENSIONS` 中存在的文件，加入会话 `opened_tracks`、替换队列并播放、跳转正在播放页）；`file:` 之外的 URL（如 Android `content:`）被忽略。

### 3.3 Lua 插件运行时（Lazer 风格子集）

- **清单/包**：Lazer schema 1 风格字段；**目录加载**，校验文件类型/数量（256）/大小（8 MiB 总量、2 MiB 单文件）/路径（200 字符）/软链接；允许包内 Lua 模块与文本资源；**不含 ZIP 安装器**。
- **运行时**：入口只执行一次，返回 `{ call = function(operation, args) ... end }`；每插件独立 Luau VM；默认 250,000 预算单位（每回调 interrupt 计 1）+ 40s 墙钟 + 64 MiB 内存，超时后惰性重建 VM 并保留 storage/log；数据边界拒绝函数、非法键、NaN、超深嵌套与超表。FIX-102 起同一 data_dir 的多个 VM（后台 worker）共享进程内存储状态与锁，读/写/清空在锁内重读 `storage.json` 并合并（唯一临时文件原子替换），新 VM 可见最新登录值；`data_dir=None` 保持独立内存。
- **宿主限流（FEAT-065）**：`rate_limit.rs` 按 `manifest.id` 限制并发（默认 4）与令牌桶速率（容量 16、8 次/秒，单次有界等待 2000ms，`LILT_PLUGIN_HTTP_*` 环境变量可覆盖），接入 `host.http`、`PluginRuntime::download_media` 与 `download_media_stream_for_plugin`；指标 `PluginRateLimitMetrics { total_requests, rate_limit_waits, rate_limit_rejections, upstream_429_responses }` 经 `plugin_rate_limit_snapshot()` 暴露并写入诊断 `[host_rate_limit]`；限流拒绝为 `PluginError::Network("plugin request rate limited…")`，已进入阻塞传输的请求无法瞬时中断。
- **离线 host**：`json/url/log/info/resource/storage/cookie/now/random_hex/sleep` 与 `crypto`（md5、sha1、sha256、hmac、AES-128/192/256 CBC+ECB + PKCS7、`rsa_modpow`、base64、xor、zlib）。
- **受限网络 host**：`host.http` 仅 `https://`，按 manifest `permissions.network` 匹配 host+port 白名单，敏感头（Cookie/Authorization/X-Api-Key 等）仅发往首个显式网络主机所属 registrable domain，跨域剥离；公网后缀表覆盖常见 gTLD/两级 ccTLD 与免费托管域；DNS 一次解析并校验全部地址（默认拒绝非公网，Fake-IP 采用显式策略：存储页开关放行 198.18.0.0/15，或 `LILT_FAKE_IP_POLICY=deny|configured|allow_all` + `LILT_FAKE_IP_RANGES` 配置 CIDR；回环/私网/链路本地/CGNAT 始终拒绝）；直连时用已验证的固定 IP 建 TCP + rustls（Windows 系统 ROOT 证书库 / Android 系统 cacerts / Linux 系统 CA bundle），以原始域名做 SNI 与主机名校验；Windows/Android 检测到静态系统代理/PAC 时走 WinHTTP/HttpURLConnection（代理端解析域名，仍执行白名单、URL 校验与本地地址预检）；禁自动重定向；请求体 2 MiB / 响应体 8 MiB；过滤头并拒绝 CRLF 注入；单次 40s 预算 + 30s 接收超时。`download_media` 是仅后端可用的受限下载入口（持久缓存准入上限 48 MiB、传输硬上限 512 MiB，下载流式写文件），支持流式回调 `download_media_stream_for_plugin(plugin_id, …)`（旧 `download_media_stream` 不限额兼容）；`app_https_get` 仅访问应用固定域名（`api.github.com`/`raw.githubusercontent.com`），同样执行 DNS 预检。
- **仍未实现**：ZIP 安装器、socket/WebSocket/timer/player/UI/data 授权、`host.add_setting`、KRC 解密；`search/lyrics/stream` 之外的写入类 provider 操作未接 UI。`scan_plugins` 在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`。
- 参考取证与差距见 [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。

### 3.4 网易云/哔哩哔哩等外部插件接入

- **外部 clean-room 网关（不随 Sulafat 分发）**：`sulafat.netease`（provider `netease`，v0.2.1）与 `sulafat.bilibili`（provider `bilibili`，v0.1.1）位于独立仓库 `houmu05/sulafat-plugins`，本机工作区同级目录 `../sulafat-plugins`。Sulafat 仓库不内嵌/自动安装任何插件；用户把插件文件夹复制到 `%LOCALAPPDATA%\Lilt\plugins\`（或 `LILT_DATA_DIR/plugins/...`）后，在设置→Lua 插件启用总开关、重载并打开单插件开关。平台侧不硬编码平台协议/网关优先级：登录方式与能力按插件 `describe.providers[].auth` 声明，经 `gateway_supports_auth`/`account_gateway_index` 选择，多网关时账户页提供“登录平台”胶囊（FEAT-013/024）。插件商店经 GitHub tree/raw 列表安装（路径/扩展名/大小/ID 校验+原子替换）。`sulafat.bilibili` v0.1.1 声明 `favorites-as-playlists`：默认收藏夹与自定义收藏夹都通过 `playlists`/`playlistSongs` 作为远程歌单，默认收藏夹保留原名且不再进入「我喜欢」。
- **闭源 Lazer 插件**：`lazer.netease` 1.3.8 为闭源 `Private`，不属于本项目，不得入库、不得进发行 ZIP；仓库不提供其导入脚本、安装入口或回退选择，发行包不再含 `tools/install-lazer-netease.ps1`。
- **音质与会员**：`sulafat.netease` 的 `describe()` 暴露 `qualities = { levels, labels, default: "exhigh", caps: { free: "higher", vip: "lossless", svip: "hires" } }`；会员由 `vip_info_v2` 按 `expireTime > now` 判定（`vipType=110` 黑胶 VIP 兜底），stream 请求封顶并按 cap→低逐级回退，`freeTrialInfo` 返回错误码 70。应用协议 `OnlineQuality`（Standard/Higher/Exhigh/Lossless/Hires）→ `Snapshot.online_quality` + `set_online_quality`，默认 `Exhigh`，设置→音频 `online_quality_picker`。
- **应用侧边界**：搜索页经插件搜索；只把规范化后的标题/歌手/专辑/时长/来源写入 `Snapshot.online_tracks`；播放走插件 `stream` + `<cache>/streams/<provider>/` 缓存（FEAT-032 治理；缓存上限可在设置→存储调整并清理）；在线封面缓存 `<cache>/covers/online_<id>.jpg` 并走色板提取；在线歌词取候选 `lrc` 交 `parse_lrc`。搜索状态与在线播放状态分别存于 `Snapshot.online_search_status` / `online_play_status`。在线搜索逐网关回传（`SearchGateway`/`SearchFinished`，按网关顺序累积），每网关 405/429/5xx/超时退避重试且可取消（FEAT-066/FIX-105）；同插件重复结果按 `plugin_id + remote_id` 去重，跨来源/不同 remote id 保留并用 `OnlineTrackRow.group_label` 提示相似组（FIX-107）；搜索/艺术家/本地补全/在线专辑 worker 均可取消，`clear_online_results`/切歌会取消令牌，搜索/艺术家/本地补全由 `FlightQueue` 单作用域 single-flight 限制为单 runner（FIX-103）；播放附属媒体获取在封面/歌词阶段检查取消，切歌后不再请求或写封面（FIX-104）。在线专辑解析按标题+艺术家 → 标题回退（真实插件采样 FIX-108），曲目先回填、封面由 `download_online_album_cover` 单独后台下载并经 `AlbumCover` 事件回填（FIX-106）。在线喜欢改为进入“我喜欢”页或会话刷新时按需同步（100/页翻页、页间 400ms、限流退避重试）；声明 `favorites-as-playlists` 的网关不参与该同步或本地喜欢写回，其旧在线喜欢缓存会在下次同步时清理，未声明能力的来源保持原行为（`sulafat.bilibili` v0.1.1 已声明）。本地曲目缺封面/歌词/翻译时经插件严格匹配（仅歌曲类搜索，精确标题优先、歌手冲突或时长差 >10s 拒绝）自动补全并缓存到 `<cache>/covers/online_local_*` 与 `<cache>/lyrics/online_local_*.json`，关闭 Lua 后隐藏；FIX-097 起按未满足需求逐个网关继续，后续网关只请求仍未满足且自身能提供的项。艺术家/在线专辑来源失败后，仅显式重新进入页面会重试（普通重建不重试）；查找 worker 的 panic 与线程启动失败会回传失败终态，插件重载/关闭 Lua 会清理 `lyrics_lookup_busy`。设置→账户页含二维码登录主卡片（`start_qr_login`/`cancel_qr_login`，约 2 秒轮询，状态 801/802/803/800/8821）、Cookie 备用卡片、检查会话/退出；`online_login` 只把 Cookie 转发给插件隔离 storage，不进入 Snapshot/事件/日志；`loginPassword/loginCaptcha/sendCaptcha/exportCookie` 已在插件内实现但未接界面。关闭 Lua/重载插件/切回本地搜索会清空在线结果；磁盘插件 storage 保留。
- **艺术家页在线聚合（FEAT-052）**：`open_artist(artist)` 打开艺术家页后，本地歌曲/专辑按 `artist_group_key` 匹配，同时后台对每个已启用的 search-capable 网关执行 `search`（`types: ["artists"]`）→ `artistSongs`/`artistAlbums` 分页（每页 100、各最多 10 页）→ 在线专辑卡点击后 `open_album` 走 `albumSongs` 分页；结果存入快照 `artist_online_status/has_artist_online_tracks/artist_online_tracks/has_artist_online_albums/artist_online_albums/detail_is_online/detail_online_status/has_detail_online_tracks/detail_online_tracks`，`AlbumCard` 新增 `online/source` 字段；在线歌曲播放沿用 `play_online_track`（按 `online_songs`→`artist_online_songs`→`online_album_songs` 查找）；搜索/插件重载/关闭 Lua 时由 `clear_online_results` 一并失效；艺术家页 UI 为横向滚动专辑条 + 本地/在线歌曲区（FEAT-052，用户已确认，`a291db8`）。

### 3.5 界面实现要点

- 播放模式：协议 `PlaybackMode` 写入 `Snapshot.play_mode`；`Shuffle → shuffle`、`RepeatOne → repeat.1`、`RepeatAll → repeat`、`Sequence → list.bullet`；默认模式 target 保留 `bar_mode`/`now_mode`/`settings_cycle_mode`，其他模式带后缀。圆角：`Button`/`IconButton` 基础 10，导航 11、卡片/设置 16、紧凑行 8、圆形播放 22。
- 动态强调色：解码当前封面→主色 HSL 归一化（饱和度 0.45–0.82、亮度 0.54–0.70）→ `accent`/`on_accent` 色板 → `WindowSet(palette:)`；无封面回退品牌 `#F0646C`。
- 布局档位：`[layouts] compact_below = 900`、`expanded_below = 1800`；桌面 `min_width: 1360`（恒走 expanded）、`min_height: 640`。compact（手机/窄窗）走 `mobile_shell`：页面滚动区 + 圆角迷你播放条 `mini_bar` + 悬浮 Dock `tab_bar` + `queue_sheet`（`BottomSheet`），各页有 compact 变体；FEAT-023 移动端改版含正在播放顶栏封面/歌词切换（`now_lyrics_view`、`now_show_lyrics`/`now_show_cover`）。medium 为 80px 图标导航栏。**compact 只有 `bern check` 编译校验，无真机实拍**。
- **正在播放页**：仅 `Page::NowPlaying` 时全幅主内容区，封面 `blur: 72` 铺底 + `surface.canvas` 0.72 遮罩 + `accent` 0.07 薄染；expanded 左列 400 宽封面/信息/控制，右列 600 宽大字歌词；medium/compact 为单列；无当前曲分支也保留 `ScrollView`。底栏 `bar_open_now` 封面入口进入正在播放页。
- **歌词（FEAT-029，预览已确认）**：`LyricLine.distance`（0 当前、±1 上下句、其余）、`set_lyrics_browsing(browsing)`/`follow_lyrics()`；后端手动滚动暂停跟随、结束 3 秒冷却后自动恢复并重新居中；UI 整行按层级 `opacity` 平滑过渡（1.0/0.75/0.42），当前行 secondary/accent 双层交叉淡入 + `lit` 逐字填充；四个 `ScrollView` 使用 `scroll_to`/`scroll_key`/`anchor: 0.5`/`browsing` 平滑居中。
- **空歌词状态（FEAT-059，已确认并提交）**：`Snapshot.lyrics_lookup_busy` 表示当前曲目缺词且本地/在线补全仍在进行；`Snapshot.lyrics_instrumental` 表示歌词源通过 Lua `lyrics` 候选的 `pureMusic: true` 明确标记纯音乐（`OnlineLyric.instrumental` 随本地歌词缓存 JSON 持久化）。正在播放页空歌词区按“查找中（正在查找歌词）→ 纯音乐（请欣赏~）→ 未找到歌词（副标题显示具体 `lyric_note`）”显示，不再固定写“正在查找”；compact 布局仍只显示封面。`sulafat.netease` 的 `pureMusic`/`nolyric` 与 `sulafat.bilibili` 的 LRCLIB `instrumental` 已改为返回 `{ pureMusic = true }`，需更新已安装插件副本后生效。
- **首页推荐（FEAT-030）**：四张封面拼图式推荐卡片（近期常听/重温经典/你的收藏/探索发现），`play_recommendation_group(category)` 播放该组专辑并记 `QueueOrigin::Recommendation`；旧 Hero 与每日推荐 8 首已移除（Hero 字段保留在协议/后端）。
- **设置与关于页**：设置总览两列卡片 + 分组页；外观页含外观模式、无边框窗口开关 `borderless_window_toggle`、退出最小化 `minimize_on_exit_toggle`（Android 隐藏）；音频页音量/在线音质/播放模式/音频输出；存储页目录选择（Android 为 SAF 文件夹选择 `pick_folder` + `rescan_folder_android`，另可设 SAF「下载与缓存导出文件夹」供下载与日志导出；桌面输入路径）+ 在线缓存上限 Picker/占用文案/清理在线缓存 + Fake-IP 代理开关；Lua 插件页含总开关、每插件开关/网络授权按钮/卸载、插件商店（Git blob SHA-1 校验）与 Lua 控制台（`/help`、`/clear`、`/logs`，输入上限 64 KiB）；关于页仅保留标题、版本、平台行与导出错误日志（Android 写入 SAF 文件夹），不显示更新入口或状态；设置→更新页（`SettingsSection::Updates`）由软件更新与 Lua 插件更新两张独立卡片组成（`app_update_*`/`plugin_update_*` 状态与四个开关、检查/下载/安装/更新按钮、Release Notes 与仓库链接），更新逻辑全部在 `lilt-backend/src/update.rs`/`plugin_versions.rs`，UI 只发命令。无边框窗口 `chrome: borderless` + `window_titlebar` + 窗口控制（最小化/最大化/关闭）与 `exit_prompt` 询问窗；正在播放页本地曲目隐藏下载按钮，列表行尾部收藏/更多按钮使用固定宽度列。
- 搜索框 `TextInput` 仍是 Bern 原生默认小圆角（Bern 0.7.4 仍无圆角属性，用户选择保持跨平台一致）。
- **DSL 坑（Bern 0.7.1）**：`width: fill` 仅 Button 支持（Column/Row 报错）、`ScrollView` 没有 `height`（用 `Stack(height:)` 包）、元素语法是 `{ children } => action`、同一控件在 `Adaptive` 两个分支可复用 id 但普通 `if` 分支内不可、`pick:` 必须绑定 `MediaSource` 会话草稿字段、行内 `Switch` 需 `label_hidden: true`（Android 上否则渲染全宽行）、图标必须在 WinUI 图标集内（`terminal` 不存在，用 `keyboard`）、flyout 最小宽度 240 DIP。

### 3.6 数据目录与环境变量

- 数据目录：桌面 `%LOCALAPPDATA%\Lilt`；非 Windows 依次 `XDG_DATA_HOME/lilt`、`$HOME/.local/share/lilt`、`.lilt-data`；Android `external_files_dir()/lilt`；`LILT_DATA_DIR` 始终优先并重定向整个目录；`LILT_LIBRARY_DIR` 覆盖默认音乐文件夹，非 Android 默认音乐文件夹按 `XDG_MUSIC_DIR` → `user-dirs.dirs` 的 `XDG_MUSIC_DIR` → `$HOME/Music` 解析并优先已存在目录（Linux 本地化目录与 Flatpak `xdg-music` 授权）。
- 目录内容：`state.json`（收藏/加入与收藏时间/最近播放/歌单/远程歌单与来源状态 `remote_playlists`/`remote_playlist_sources`/已收起的远程歌单来源 `collapsed_remote_playlist_sources`/音量/外观/在线音质/播放模式/队列 `queue_tracks/queue_origins/queue_current/play_mode/queue_touched_at`/上次扫描文件夹/插件开关与网络授权/账户网关/退出最小化/无边框窗口/在线缓存上限 `cache_limit_mb`/缩略图缓存上限 `thumb_cache_limit_mb`/Android SAF 下载文件夹 `download_folder`/Fake-IP 开关 `allow_fake_ip`/保留重复哈希 `kept_duplicate_hashes` 等；临时文件同步后原子替换，解析失败备份 `state.json.corrupt-*`）、`recommendation.json`（确定性每日推荐与曝光历史，不写 SQLite）、`diagnostics.report.txt`（导出错误日志；Android 成功导出到 SAF 时删除应用目录临时副本）、`plugins/`、`plugin_data/<id>/storage.json`、`lua.enabled`。
- **可再生缓存目录（FIX-056/FIX-112）**：`cache_root()` 优先 `bern::storage::cache_dir()`（Android 为应用内部 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`、Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`），`LILT_DATA_DIR` 重定向时落在 `<data>/cache`；其中含 `streams/<provider>/<request-key>.<variant-key>.<suffix>` + sidecar `.meta`（FEAT-032/033：SHA-256 稳定键、状态 Writing/Complete/Invalid、默认配额桌面 512 MiB / Android 256 MiB 可在设置调整（256 MB–4 GB）、LRU、租约、取消、启动恢复清理，跳过 `streams/saf`）、`spool/<provider>/<nonce>.<suffix>`（非持久化临时）、`streams/saf/`（Android SAF 播放缓存）、`covers/`（FIX-112 迁入；原图：`<64位hex SHA-256>.<ext>` 内嵌封面（FIX-115；旧 16 位 hex 文件由孤儿账本在 7 天后回收）、`online_<id>.<ext>`、`online_local_<64hex>.<ext>`、`artist_online_<64hex>.<ext>`、`online_album_<64hex>.<ext>`；在线原图由 FEAT-070/FIX-114 的 `covers/cover-index.json` 索引与独立 128 MiB LRU（96 MiB 触发/80 MiB 目标，`LILT_ONLINE_COVER_CACHE_LIMIT_MB` 可覆盖）管理，当前视图/播放封面保护，缺失按 60 秒冷却重拉；`covers/cover-orphans.json` 记录内嵌封面孤儿首次发现时间，默认 7 天后回收）、`covers/thumbs/{384,768}/<key>.png`（FIX-109/110：默认磁盘容量 64 MiB、48 MiB 触发、40 MiB 清理目标，按最近使用时间淘汰，设置→存储可选 32/64/128/256 MB，`LILT_THUMB_CACHE_LIMIT_MB` 可覆盖；另有 16 MiB 内存 LRU（低水位 8 MiB），经 `lilt-thumb:` served URL 供 `Image` 内存解码）、`lyrics/online_local_<64hex>.json`（FIX-112 迁入，FIX-115 键改为长度前缀 SHA-256；本地曲目在线补全歌词）。启动时 `migrate_legacy_cache_dirs` 删除旧 `<data>/streams`、`spool`、`covers`、`lyrics`（FIX-112 不迁移旧缓存；内嵌封面由扫描重建、在线封面/歌词联网重新拉取）；缓存文件被系统清理后 lookup/prepare/clear/LRU 会回收失效条目并归零账目。
- **Android SAF**：通过系统文件夹选择器（`content://.../tree/...`，自动 `takePersistableUriPermission`）选择媒体库，无需 `all_files_access`/`MANAGE_EXTERNAL_STORAGE`：`LiltDraft.picked_folder: MediaSource` 经 `Button(pick:, files: "folder")` 返回，动作 `scan_document(folder: MediaSource)` 进入 `begin_scan`；tree URI 持久化在 `state.json` 的 `library_folder`；扫描用 `bern::files::walk` + `bern::files::open` 交给 lofty，播放时 `materialize_document` 流式复制到 `<cache>/streams/saf/<hash>.<ext>`；SAF 下载导出暂不支持。设置/首页文案用快照 `platform_label` 与运行时 `data_dir`。
- **曲库分类目录（FEAT-058/FIX-080）**：桌面（Windows/Linux）与 Android SAF 的曲库根目录统一创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`；桌面在线下载写入 `Sulafat Download/`，下载歌词与本地曲目在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过；桌面原子写、Android SAF 导出），日志导出写 `Logs/`；旧 `Sulafat Downloads/`（旧版目录名）自动安全合并（桌面在扫描时；Android 由 `scripts/patch-android-runtime.py` 的 `exportPath` 补丁在导出 `Sulafat Download` 时用 `DocumentContract.moveDocument`），同内容去重、异内容编号 `(2)`、不覆盖，旧目录清空后移除；桌面与 Android SAF 扫描都会从 `Lyrics/` 按音频 stem、去编号 stem、元数据名称关联 LRC（不再只认同目录同名）。
- Lua `storage` 按插件隔离、1 MiB 上限；未声明 permission 时读静默、写报错。

### 3.7 许可证

- **项目许可**：除 `licenses/` 与其它另有声明的第三方材料外，Sulafat / 天琴原创代码与文档采用 **GPL-3.0-or-later**（SPDX 统一写 `GPL-3.0-or-later`，不要写成 `GPL-3.0`/`GPL-3.0+`/`GPL-3.0-only`）。根 `LICENSE` 是 GNU GPL v3 官方全文（35,149 字节）。
- `lilt/Cargo.toml` `[workspace.package]` 设 `license = "GPL-3.0-or-later"`，7 个自有成员包继承并保持 `publish = false`；Bern 0.7.1 的 `Bern.toml` schema 没有 `license` 字段，不要往 `[app]` 塞未知键。
- 第三方保持原许可（`licenses/*`、`THIRD-PARTY-NOTICES.md` 等）；闭源 `lazer.netease` 不复制进仓库或发行包。

## 4. 当前本地能力

- **本地曲库**：扫描“音乐”文件夹或任意文件夹，支持 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；读取标题、艺术家、专辑、时长、采样率、位深、曲目号与年份；中文拼音全拼/首字母搜索；分页（50 首/页、专辑与艺术家 30 张/页）；两级缩略图 384/768px 后台缓存（默认磁盘 64 MiB、48 MiB 触发/40 MiB 目标 LRU，16 MiB 内存层低水位 8 MiB，容量可在设置→存储调整，2～4 个解码 worker）；同大小文件按 SHA-256 检测内容相同的重复歌曲并在设置→存储保留或移入回收站。
- **本地封面与歌词**：内嵌封面缓存、同名 `.lrc`/内嵌歌词（多时间戳、逐字标签清理、UTF-8/UTF-16 BOM）；三层视觉状态与居中滚动跟随（FEAT-029）。
- **推荐与队列**：确定性每日 8 张专辑推荐（四类各 2 张，本地行为评分 + 队列意图，`recommendation.json` 持久化）；队列来源 `QueueOrigin` 与跨会话持久化（FEAT-030/031）。
- **我喜欢与最近播放**：收藏持久化、最近播放去重、完整播放度记录。
- **在线能力**：外部插件提供搜索/歌词/取流/音质选择/二维码与 Cookie 登录；边下边播（约 10 秒预缓冲）与完整缓存秒开 + FEAT-032 流缓存治理；Linux HTTPS / Android JNI HTTPS。
- **Lua 插件**：设置→Lua 插件含启用开关、重载、网络授权、商店、控制台、卸载；示例在 [`examples/plugins`](examples/plugins)。

## 5. 当前边界与未验证（v0.4.3-alpha.2）

- **在线能力依赖外部插件**：应用默认不随包分发任何在线插件；纯本地模式不发起在线请求；本地与在线结果未做统一来源去重/排序（在线搜索内部才做同插件 remote_id 去重与相似组提示）；写入类操作（歌单增删改/收藏/评论/推荐等）仍只暴露给插件，未接 UI，界面只接公开搜索、歌词、取流、登录与远程歌单只读同步。2027-01-02 第二、三批已接入共享存储、宿主插件级限流/指标、取消令牌与 `FlightQueue` 单 runner、逐网关搜索回传/重试、专辑曲目/封面解耦、搜索去重分组与真实插件查询顺序采样（FEAT-065/066、FIX-102..108），**仅单测、静态检查与 mock 预览验证，未原生窗口/Android/Linux 实测**；UI 分组提示预览 `vibe_images/sulafat-online-search-grouping-preview.png` 为静态模拟渲染图（随 2027-01-02 提交并入）；阻塞中的 HTTP 请求无法瞬时中断（取消在下一个检查点生效，仍受平台超时约束）；限流拒绝未用真实 HTTP 429 端到端验证；真实采样显示 `sulafat.bilibili` 的 `search` 不支持 `types=["albums"]`，其在线专辑解析无解（属外部插件）；本地补全与艺术家/专辑网关仍是单任务内串行，未启用有界并发。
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
- **发行**：Windows `setup.exe` 未签名（SmartScreen 可能提示）；应用内更新已实现自动检查（默认开，24 小时最多一次）与自动后台下载（默认关，需用户开启），下载/安装前均校验 SHA-256，安装包启动仍需用户在设置→更新页确认（仅 Windows 下载并 `open_path` 启动 setup.exe；Android 按编译期分发渠道仅跳转 Google Play / 第三方商店 / GitHub Release，不自动下载 APK、不申请 `REQUEST_INSTALL_PACKAGES`、不做 OEM 安装器适配；Linux 仅跳转发布页）；未实现 Ed25519 发布元数据签名；Android 自 v0.3.2 release 签名，旧 debug 包升级需卸载重装。
- **性能与 UI 限制**：首次扫描逐个解析标签，无曲库索引缓存与进度百分比；列表未虚拟化；本地无歌词歌曲在线歌词查找与插件商店未做全量真实联网回归；多个历史 UI 变更仅编译/模拟验证（见 `TODO.md`）。
- **打包冒烟**：`artifacts/release/` 未入库可清理；打包脚本冒烟前需 `TEMP`/`TMP` 为短合法 Windows 路径且本机无运行中的 Sulafat 实例（Bern 单实例互斥锁全局 `Local\Bern.dev.lilt.player`）。
- **本轮新增未验证（FEAT-058/059、FIX-080/081）**：桌面目录迁移、`Lyrics/` 扫描关联与 3 种空歌词状态已在短路径隔离实例原生实测（用户退出本机应用后进行；验证截图仅本地保留，不提交），但 `Local Music` 新增曲目、日志导出到 `Logs/` 与真实用户曲库迁移未单独实测，真实在线纯音乐源（网易云/哔哩哔哩）未实测（用 local fixture 插件返回 `pureMusic`）；UI 预览已确认（`vibe_images/` 被忽略，不随仓库分发）；Android 旧目录自动合并只做了补丁脚本的全新/旧文件两条路径模拟与 Gradle Kotlin 编译，**未构建/安装新 APK，用户已取消设备端手动合并，手机文件未改动**；`../sulafat-plugins` 的 `pureMusic` 改动已提交（c8ed3e8），但用户已安装的插件副本（`%LOCALAPPDATA%\Lilt\plugins`）未更新；FIX-081 补丁加固未做并发压力复现；未在 Linux 实测。

## 6. 构建、运行与调试

### 6.1 环境与一键打包

环境：Rust 1.100.1、Bern 0.7.4 CLI、MSVC 生成工具；工作区工具链在 `.tools/`（未入库），脚本自动优先使用。本地 registry 缓存完整时保持离线（`CARGO_NET_OFFLINE=true`）。

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\Player"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

- 脚本默认版本标签 `0.4.3-alpha.2`（应用版本从 `lilt/Bern.toml` 读取）：Rust 单元测试 → `bern check --target windows` → `bern build --target windows --release` → 组装便携目录 → 隔离数据目录冒烟（3 首 WAV 夹具、进度推进、暂停/继续、随机模式、Lua 启停、截图）→ ZIP + `.sha256`。同名发布拒绝覆盖；改 `-Version` 或先清理旧产物。**脚本含中文字面量，必须保持 UTF-8 with BOM 与 CRLF**；不能用 Git Bash 默认 `/tmp` 作 `TEMP`（需传短 Windows 路径如 `TEMP='C:\Users\houmu\s3' TMP='C:\Users\houmu\s3'`）。

### 6.1a 跨平台 GitHub Actions 构建

- 公开仓库 `github.com/houmu05/sulafat`；工作流 `.github/workflows/multiplatform-beta.yml`（`workflow_dispatch` 或 `v*` tag 触发）。`release` job 汇总产物生成 `SHA256SUMS.txt` 并创建/更新预发布 `v<version>`。
- **Android STL**：`lilt/Bern.toml` `[targets.android]` 必须保持 `cxx_runtime = true`，否则 `libbern_app.so` 缺少 `libc++_shared.so` 启动崩溃；Android CI 解包 APK 用 NDK `llvm-readelf -d` 检查 DT_NEEDED 闭包。
- **Bern glue 版本锁定（FIX-074）**：CLI 固定 0.7.4，`lilt/Cargo.toml` 使用 `bern = "=0.7.4"`；glue Cargo.toml 的 `^0.7.4` 由 cargo wrapper 改为 `=0.7.4`（不要改 `--manifest-path` 斜杠）；Linux 与 Android 的 wrapper 现统一调用 `scripts/linux-cargo-wrapper.sh`，其中 Linux GTK app 清单（Bern `modules::configure` 会重写为 `[dependencies.bern-gtk]` 分表格式）会追加 `[patch.crates-io] bern-gtk = { path = "<repo>/lilt/vendor/bern-gtk" }`（修复 FIX-054/FIX-063），Linux 构建步骤显式把 shim 置于 `PATH` 最前并断言补丁已写入；本地 Linux 构建需使用同一脚本作为 cargo shim 或设置 `LILT_REAL_CARGO`。Windows 在 `bern check/package` 前复制仓库内 `packaging/windows/{glue,tools}-Cargo.lock`（`bern* v0.7.4`）。升级 Bern 时 CLI、`BERN_VERSION`、lockfile 与 `lilt/vendor/bern-gtk` 一起改。
- **Android versionCode（FIX-070）**：Bern 0.7.4 原生 `version_code()` 仍忽略预发布后缀（`0.4.2-alpha.3`/`0.4.2-beta1` 都是 402），不能用于预发布升级；`scripts/linux-cargo-wrapper.sh` 在 Android glue 编译时调用 `scripts/patch-android-version.py` 重写 `target/bern/android/project/app/build.gradle.kts`（该工程在 `bern package` 阶段才生成，CI 在 `bern package` 后 `--check` 并用 `aapt2 dump badging` 断言 APK），不要手工改生成工程。新增预发布/稳定版本时脚本会按 `versionName` 自动算码；本地通过 Gradle 直接打包也必须经过该脚本，否则仍是 402。
- **release job 的 gh**：`cd upload` 后无 `.git`，需 `GH_REPO` 或 `gh release ... -R "$REPO"`。
- 工具链：CI 从 `AimesSoft/Bern` v0.7.4 下载 CLI；Rust `1.100.1`；Gradle 9.5.0（AGP 9.3.3 要求，wrapper 9.4.0 失败）、JDK 21、Android SDK `platforms;android-37.0`、`build-tools;37.0.0`、`ndk;29.0.14206865`。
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

- CLI 细节：内置命令 `state`、`ui …`、`window …`、`catalog`、`sessions`；协议命令带命名空间 `lilt ...`。`state` 输出 `{revision, values}`；`ui inspect` 的 `target` 是真实挂载控件语义标识。`bern check` 编译基线 56 components / 3 windows（windows 与 android 相同）。
- 应用 exe 与生成 CLI 都要从短 ASCII 目录运行；控制套接字路径限制见 §1。`cargo test --locked --offline -p …` 可用（本地 registry 缓存完整时）；`cargo fmt --all`。
- 演示请自备本地曲库（旧演示库已移除）；打包冒烟自建 3 首 WAV 夹具，不触碰个人曲库/个人状态目录。

### 6.3 当前发行产物（v0.4.3-alpha.2）

- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.3-alpha.2>（prerelease，CI 产物待 tag 推送后构建）；验收与限制见 `docs/BETA-RELEASE.md`。
- 资产：Windows x64 `setup.exe` 与便携 ZIP；Linux x86_64/arm64 `.deb`/`.flatpak`/`.tar.gz`；Android arm64 APK；每个文件附 `.sha256` 与 `SHA256SUMS.txt`。
- 本地 `artifacts/release/` 只是临时暂存（未入库、可清理）；发行以 GitHub Release 与 CI 产物为准。

## 7. 测试与验证口径

- 当前基线（v0.4.3-alpha.2；2027-01-02 FEAT-070/FIX-113–115 后）：离线 `cargo test --locked --offline --workspace` **301 passed / 6 ignored**（audio 7、backend 213 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0 并注明原因；仅上游 duplicate 告警）通过；`bern check --target windows` / `--target android`（56 components / 3 windows）通过；缩略图缓存（FEAT-068/069、FIX-109/110）、FIX-111 喜欢同步去重、FIX-112 缓存目录迁移与 FEAT-070/FIX-113–115 封面缓存治理仅单测/静态检查，**未构建原生应用，未在 Android/Linux 真机验证 served 图片、淘汰/设置切换、cacheDir 写入与备份排除、扫描完整态、7 天孤儿账本、在线封面重拉/离线降级与旧键清理；UI 预览 `vibe_images/sulafat-storage-thumbnail-cache-preview.png` 为历史静态模拟渲染图（待用户确认）**。Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`：`CC_aarch64_linux_android`/`CXX_aarch64_linux_android` 指向 `aarch64-linux-android28-clang.cmd`、`AR_aarch64_linux_android=llvm-ar.exe`、`CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` 同 clang wrapper）为此前记录的通过状态，本轮未重跑；Windows release 重构建（Bern 0.7.4 CLI，经 shim 注入 FIX-081 新版解码池补丁并重建 PCH）成功；本机 Windows 构建时若 PATH 含畸形条目（如带未闭合引号的 `C:\Program Files\dotnet"`）会使 `vcvarsall.bat` 解析失败（`\Windows was unexpected at this time.`），用清理后的 PATH 可构建，与代码无关。Windows release 隔离实例验证播放页重做、三态进度条拖动、二级菜单圆角/半透明与音量弹层（见 FEAT-055/056、FIX-072/073/074）；FIX-091 用隔离夹具远端歌单原生验证队列整单入队、切歌与重启恢复（真实取流未验证）；FEAT-067 只做单测/双端 Bern 检查/Android Rust check 与静态模拟预览，**未构建或启动原生窗口实点收起/展开**。Windows live HTTPS 冒烟与真实在线账号歌单同步保持为未验证/历史记录。
- 真实插件 live 测试：`LILT_NETEASE_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_netease -- --ignored --nocapture`；`LILT_BILIBILI_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`；网络/Schannel 需要正常权限进程。测试**不得打印 Cookie、完整签名 URL 或请求头**；不要读取 Lazer 的 `lua_plugin_data`。
- 完成口径：没有原生构建、真实控件/UIA 操作、包体/内存实测，不写“已完成”；未验证项写进 `TODO.md` 与 §5。`artifacts/` 只放产品展示图（README/发行页展示用），**不要放测试/验证截图**；本地验证截图放忽略目录（如 `.tmp/`、`.tools/tmp/`、`vibe_images/`）且不要提交。冒烟与测试使用独立临时数据目录和短 ASCII 路径。
- 许可证核验口径：`LICENSE` 为 GPLv3 官方文本（35,149 字节，SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`），`cargo metadata --no-deps` 中 7 个 workspace 包许可均为 `GPL-3.0-or-later`。历史验证细节见 `docs/HISTORY.md`。

## 8. 上下文重启后的第一件事

1. 先读本文件、[`TODO.md`](TODO.md)、当前 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；需要时再读 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)、[`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)、[`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)、[`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。**不要默认读取 `docs/HISTORY.md`**（仅在需要追溯旧变更时检索）。
2. 在 `lilt/` 设置 `.tools` 工具链环境（§6.2），先跑 `cargo test --locked --offline --workspace`（基线 301 passed / 6 ignored），再按需 `bern check --target windows` / `--target android`（56 components / 3 windows）与 `bern build --target windows --release`。`scripts/build-windows-beta.ps1` 默认标签 `0.4.3-alpha.2`，同名发布会拒绝覆盖；脚本必须保持 UTF-8 with BOM。
3. 开发调试：按 §6.2；应用与 CLI 从短 ASCII 目录运行，启动用 `UseShellExecute=false`；TEMP/TMP 不要过长。不要删除 `.tools/`。
4. **下一步**：源码主线仍是 `lilt/` Rust + Bern 原生单二进制（无 WebView/Chromium/Node）；不把 Lua 子集称为“完整 Lazer 兼容”，闭源插件源码严禁打进包。当前任务见 [`TODO.md`](TODO.md)（含等待用户决定外观 DPI 与播放引擎方向、Android 真机验证、真实账号联网回归等）。

## 9. 文档与历史归档索引

- [`TODO.md`](TODO.md)：当前任务清单、下一步与已确认产品边界。
- [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)：当前 `v0.4.3-alpha.2` 发布的变更、CI/产物、已知限制。
- [`docs/HISTORY.md`](docs/HISTORY.md)：`2026-12-28` 及更早的逐轮更新记录、旧工作树说明、历史实测基线与 TODO 历史（不默认加载）。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：共享后端架构设计记录（早期时点细节，当前状态以本文件为准）。
- [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)：Lazer Lua API v1 取证、差距与当前子集边界。
- [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)：颜色、圆角层级、字阶、布局、交互原则与路线图。
- [`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)：网易云插件来源/授权、安装、host 依赖、界面/播放接入与安全边界。
- [`docs/ADR-001-DAEMON.md`](docs/ADR-001-DAEMON.md)：Backend Daemon ADR（Phase 1 状态）。
- Repo Wiki 生成计划：`.qoder/repowiki/wiki_plan.yaml`（本地未入库）；本地尚未生成可列出的 Repo Wiki 页面，需在 Qoder 知识中心重新生成。
