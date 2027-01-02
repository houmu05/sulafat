# 历史记录归档（Sulafat / 天琴）

> 本文件汇集自 AGENTS.md 与 TODO.md 的逐轮更新记录（最近一次补归档：2027-01-02）、旧工作树说明与历史实测基线，仅作检索参考，**不默认加载**；当前事实、边界与测试基线一律以 [`AGENTS.md`](AGENTS.md)、[`TODO.md`](TODO.md) 与 [`BETA-RELEASE.md`](BETA-RELEASE.md) 为准。

---

## 一、AGENTS.md 逐轮更新记录（2026-12-28 补归档）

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

---

## 二、AGENTS.md 2026-12-25 工作树记录（历史）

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

---

## 三、AGENTS.md 历史实测基线（0.3.0-beta.3 / 0.2.0-beta.1）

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

---

## 四、TODO.md 历史记录（2026-12-24 至 2026-12-27）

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

## 2026-12-27 歌词三层视觉状态、居中平滑滚动与手动滚动暂停跟随（预览已确认）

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

## 2026-12-27 移动端 compact 界面适配（已确认）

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

## 2026-12-27 侧栏主导航调整（已确认）

- [~] **[FEAT-021] 放大 Sulafat 品牌并把“我喜欢 / 专辑 / 艺术家”移到左侧主菜单**：侧栏品牌 `font_size: 30`；`sidebar`/`nav_rail` 新增“我喜欢、专辑、艺术家”一级入口并用 `set_library_tab` 直达；音乐库主入口固定 `Tracks`；各入口独立高亮；桌面音乐库页移除二级分类 Picker，标题随 `library_tab` 显示；移动端 compact 保留顶部分类 Picker。预览图 `vibe_images/sulafat-sidebar-library-nav-preview.png`（原生实拍，**待用户确认**）。验证：离线测试 **107 passed / 2 ignored**、`cargo fmt --all --check`、双端 `bern check` **48 components / 3 windows**、Windows release 构建通过；隔离实例实测点击 `sidebar.nav_favorites` 生效、选中态与标题正确；**未在 Android 真机/模拟器复核**。

## 2026-12-27 无边框窗口自绘集成顶栏（已确认）

- [~] **[FEAT-020] 无边框窗口自绘集成顶栏**：`main_borderless` 改为 `chrome: borderless`，新增 `window_titlebar`（`WindowDragArea` + 主内容列顶部 56px 集成条，右侧简洁线框最小化/最大化/还原/关闭图标，扁平 `winctl` 样式）；侧栏 `sidebar`/`nav_rail` 与品牌区保持原样；协议/后端新增 `Snapshot.window_maximized`、`window_minimize()`/`window_toggle_maximize()`/`window_close_main()` 与 Windows `native_window` 控制（`borderless_window_supported` 仅 Windows）。预览图 `vibe_images/sulafat-borderless-integrated-preview.png`（原生实拍，**待用户确认**）。验证：离线测试 **107 passed / 2 ignored**（backend 45）、`cargo fmt --all --check`、`bern check --target windows` **48 components / 3 windows**、Windows release 构建通过；隔离实例实测最大化/还原状态与图标切换、最小化/激活恢复、自定义关闭触发退出询问；**未真实鼠标拖动/边缘缩放验证**。

## 2026-12-27 退出时最小化（已确认）

- [~] **[FEAT-019] 退出时最小化 / 首次退出询问 / 设置可改**：协议新增 `Snapshot.exit_minimize`/`exit_choice_pending`/`tray_supported` 与 `set_exit_minimize(enabled)`、`cancel_exit_prompt()`；`Persist.exit_minimize: Option<bool>` 持久化（`None` 待询问）；后端新增 `start_window_watcher`（120ms 轮询窗口状态唤醒）、`sync_exit_prompt`：首次待选择时关闭主窗口后打开 `exit_prompt` 询问窗，选“最小化到系统托盘”驻留托盘、选“直接退出”隐藏托盘后延迟关闭询问窗退出、取消恢复主窗口；UI 新增 `StatusItem(shown: exit_choice_pending || exit_minimize)`、`exit_prompt` 工具窗与 `exit_prompt_page`、外观设置 `minimize_on_exit_toggle` 开关行（Android 隐藏）；预览图 `vibe_images/sulafat-exit-minimize-preview.png`、`vibe_images/sulafat-window-options-preview.png`（原生实拍，**界面待用户确认**）。验证：离线 `cargo test --workspace` **107 passed / 2 ignored**（backend 45）、`cargo fmt --all --check`、双端 `bern check` **44 components / 3 windows**、Windows release 构建通过；隔离实例原生实测首次关闭弹询问窗、取消恢复、最小化驻留托盘、直接退出、重启持久化，以及 FEAT-018 无边框切换与托盘恢复联动均通过；**未验证真实鼠标点击托盘图标/右键菜单与询问窗标题栏关闭按钮**。

## 2026-12-27 无边框窗口开关（已确认）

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

---

## 五、AGENTS.md 逐轮更新记录（2026-12-29 至 2027-01-02 补归档）

> 以下为 2027-01-02 工作区整理时自 AGENTS.md 迁出的逐轮记录（保持原顺序：新→旧；当前未提交轮次 FIX-116–118 仍留在 AGENTS.md），更改 ID、正文与验证口径未作改动。

## 2027-01-02 发布 v0.4.3-alpha.2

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

---

## 六、TODO.md 历史记录（2026-12-28 至 2027-01-02 补归档）

> 以下为 2027-01-02 工作区整理时自 TODO.md 迁出的逐轮记录与旧“已发布基线”段（保持原顺序：新→旧），更改 ID 与验证口径未作改动。

## 2027-01-02 发布 v0.4.3-alpha.2（发布准备）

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
