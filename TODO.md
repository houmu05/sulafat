# Sulafat / 天琴 — 原生主线 TODO

> 主线：`lilt/`（Rust + Bern 0.7.4，Windows x64 / Linux / Android 原生应用）。
> 旧 Node + Edge/Chrome 预览（`legacy-desktop/`）已移除，不再扩展或交付。图例：`[x]` 已实测；`[~]` 部分实现或缺验证；`[ ]` 未做。
> 当前版本验收见 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；工程实现、边界与测试基线在 [`AGENTS.md`](AGENTS.md)；更早的逐轮记录与历史任务清单归档在 [`docs/HISTORY.md`](docs/HISTORY.md)（不默认加载）。`README.md` 只保留给人类看的项目介绍与特点。

## 2027-01-02 v0.4.3-beta.1 测试版发布（已发布；CI 全平台成功）

- [x] **版本与发布说明**：沿用 `0.4.3` 周期进入 `beta.1`；`lilt/Bern.toml`、`.github/workflows/multiplatform-beta.yml` 默认版本与发布说明、`scripts/build-windows-beta.ps1` 默认标签已升至 `0.4.3-beta.1`，`docs/BETA-RELEASE.md` 改为 beta.1 记录；Android `versionCode` 按脚本规则为 **403201**（高于 alpha.2 的 403102）；发布说明只列「功能更新：无」与「Bug 修复」FIX-116/117/118/120/121。已提交 `5dfe3c3`、推送 main 并推送 tag。
- [x] **UI 预览确认（FIX-120）**：用户已确认方案 A（只统一高度与样式、宽度随文字）；静态预览 `vibe_images/sulafat-android-upgrade-quality-button-preview.png`、`vibe_images/sulafat-android-upgrade-quality-confirm-preview.png` 为基于 19:44 实际截图合成的非实机图，界面实现复用 `qualitychip` + `plain` capsule Button。
- [x] **发布 beta**：tag `v0.4.3-beta.1` 已推送并发布；GitHub Actions run `53298861307` 全平台成功（含 release job），Release 已创建（2027-01-02 20:58 Asia/Shanghai）；已复核 Android APK `versionCode=403201`、`versionName=0.4.3-beta.1`、SHA-256 与发布 `.sha256` 一致；`docs/BETA-RELEASE.md` 已回填状态。

## 2027-01-02 首个正式版前：下载音质升级与更新路径加固（单测/静态检查通过；原生/真机未验证；UI 预览待确认）

- [~] **[FIX-120] 已下载音质记录与低音质→高音质升级**：`LocalOnlineLink` 新增 `actual_quality`/`requested_quality`（serde 默认兼容旧 state）；`Snapshot.current_upgrade_available` 与 `current_downloaded` 按 selected rank 计算，插件降级（实际低于请求，如免费账号）时按请求音质判定“已满足”，避免反复提示升级的死循环；低音质已知记录在选中更高音质时重新显示“升级音质”，新文件下载成功后才移除旧低音质文件（桌面 `remove_duplicate_file` 走系统回收站，Android SAF 删除前由 UI 弹出不可恢复确认）；旧记录无音质字段（rank 0）允许重新下载一次但**不会自动删除旧文件**（旧链接也可能是收藏同步建立的用户原始本地文件关联，避免 Android 永久删除误伤）；`set_online_quality`/下载完成/加载/删除后刷新两个字段。UI 三处按钮（桌面/堆叠/紧凑）复用 `qualitychip` 容器与 `plain` capsule Button（与音质胶囊同高、同底色、同 accent 色且居中），Android 确认弹窗已改，**用户已确认方案 A 并随 `5dfe3c3` 提交**。验证：新增 3 个并改写 1 个后端单测（低音质升级、高→低仍隐藏、不同插件隔离、旧文件缺失、替换候选排除未知/更高/其他插件、旧无音质记录保留、降级封顶不循环）；仅单测、fmt/clippy/deny 与双端 `bern check`，**未做真实插件在线下载、未构建运行原生窗口、未构建 APK 或真机验证**。
- [~] **[FIX-121] 更新包远端文件名路径穿越加固**：`parse_release_info` 与 `update_download_path` 只接受单个安全路径段（非空、≤128 字节、仅 ASCII 字母数字与 `.-_+`、不以 `.` 开头或结尾），拒绝 `v1.0.0-../../..` 这类 tag 预发布段或含 `../`、绝对路径、盘符的资产名；下载、状态恢复和安装前取路径均改为 `Option`，非法值直接拒绝并提示。验证：新增 2 个单测覆盖恶意 release/资产过滤与路径拒绝；仅单测/静态检查，**未做真实更新下载**。注意：这是防御性加固，更新元数据 Ed25519 签名与安装包代码签名仍未实现（见 D 段）。
- [x] **UI 预览确认（FIX-120）**：用户已确认方案 A（只统一高度与样式、宽度随文字）；静态模拟预览 `vibe_images/sulafat-android-upgrade-quality-button-preview.png` 与 `vibe_images/sulafat-android-upgrade-quality-confirm-preview.png` 为基于实际截图合成的非实机图，界面实现复用 `qualitychip` + `plain` capsule Button；原生实际渲染/真机截图仍待补。

## 2027-01-02 工作区整理与历史归档

- [x] **[FIX-119] 工作区文档归档**：把 AGENTS.md 除当前未提交轮次（FIX-116–118）外的 53 个旧轮次块、TODO.md 除当前轮次外的 61 个旧轮次块与“已发布基线（v0.4.1-alpha.5，2026-12-27）”段迁入 `docs/HISTORY.md` 新增的第五、六节；修正误留的 `+##` 标题并更新归档说明；移除末尾悬空的「在线缓存 P1 / P2（未开始）」标题，刷新当前任务里过期的发行版本、Bern 版本评估时点与 Android 真机现状。验证：迁移前后逐块比对与 FIX/FEAT 编号计数一致、`git diff --check` 通过；仅文档整理，未改代码或运行构建测试。

## 2027-01-02 Android 通知压低、已下载隐藏与 SAF 重复删除（Android 真机验证；UI 预览待确认）

- [~] **[FIX-116] Android 通知/提示音抢占焦点时压低到 30% 而不是暂停**：Bern Android 运行时把非通话/铃声模式下的 `AUDIOFOCUS_LOSS_TRANSIENT`/`AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK` 改为经新 JNI `BernNative.liltAudioFocus(Boolean)` 通知引擎，`lilt-core` 在 `wake` 中调用 `Backend::set_audio_ducked`，实际输出乘 0.3（用户音量/快照/持久化值不变）；`AUDIOFOCUS_GAIN`、释放、暂停/停止时还原；`AudioManager` 为通话/铃声模式时仍暂停。验证：新增 `ducking_lowers_output_without_changing_the_saved_volume`；workspace **303 passed / 6 ignored**、fmt/clippy/deny、双端 `bern check`、Windows/Android cargo check 通过；Android release APK 导出 JNI 并覆盖安装到 Redmi K70；真机用户确认带提示音通知时音乐继续播放，但抓到的 QQ 通知未产生 `MediaFocusControl` 焦点请求（`dumpsys audio` 无 `USAGE_NOTIFICATION`/`handleLoss`），**30% 压低量未做声学测量或 -2/-3 回调日志验证**。
- [x] **[FIX-117] 已下载的在线歌曲隐藏下载按钮并拒绝重复下载**：`Snapshot.current_downloaded`；后端按 `local_online_links` 同 `plugin_id + remote_id` 且本地文件仍存在判定，在加载当前曲目/下载完成/扫描/删除后刷新；`download_current` 返回 `already_downloaded`；`lilt-ui` 桌面/堆叠/紧凑三处下载按钮仅在 `current_online && !current_downloaded` 时显示。验证：新增 `downloaded_online_track_hides_download_button_and_refuses_duplicate`（同源命中、不同插件不命中、文件删除后失效）；Android 真机在线播放 Bilibili“恭喜发财，原旋律且押韵的英文版！”时正在播放页只显示“无损”与喜欢按钮、无下载按钮。
- [~] **[FIX-120] 已下载音质记录与低音质→高音质升级（FIX-117 后续）**：本轮已实现，详见顶部 2027-01-02 记录；仅单测/静态检查，未做真实插件下载、原生窗口与 Android 真机验证，UI 预览待确认。
- [x] **[FIX-118] Android SAF 重复歌曲两步确认删除**：新增 Android `trash::delete_saf_document`（`ndk_context` + JNI `DocumentsContract.deleteDocument`）；`remove_duplicates` 对 SAF URI 走删除、本地文件仍用系统回收站；Android 启用移除并清理被移除文件的 `local_online_links`，提示“已删除 N 个重复文件。”，摘要/明细改为“可删除（可能无法恢复）”；UI 按钮“移除重复项”，Android 两步确认（“移除重复文件？”→“确认永久删除重复文件？”→“永久删除”），桌面保留原回收站确认。验证：Android cargo check、APK 构建/安装；真机 SAF `.Sulafat/Sulafat Download` 两份相同 16 KB 测试 WAV 被识别为 1 组 1 个重复，两步确认后 `(1).wav` 删除、未编号 WAV 保留并提示“已删除 1 个重复文件。”，随后删除保留测试文件并重扫；现有“恭喜发财 (1).m4a”/未编号文件未动；最终包已确认包含新文案字符串。
- [ ] **Android 入耳检测/耳机恢复（仅取证，未改代码）**：Baseus Bowie M2s Pro 真机日志：四次取下均收到 AVRCP `MEDIA_PAUSE` 并暂停；前三次重新佩戴收到 `MEDIA_PLAY` 后 Sulafat 均恢复 `PLAYING`；第四次 18:34:04 暂停后到 18:34:29 手动恢复前没有 `MEDIA_PLAY`、`ACTION_AUDIO_BECOMING_NOISY` 或音频路由变化。失败周期是耳机/系统未发送恢复事件，待换另一副耳机或检查 Baseus 入耳检测设置后复测。
- [~] **UI 预览确认**：`vibe_images/sulafat-android-download-hidden-preview.png`、`vibe_images/sulafat-android-saf-dedupe-confirm1-preview.png`、`vibe_images/sulafat-android-saf-dedupe-confirm2-preview.png` 为 19:37 构建的实际 Android 截图（最终包仅改摘要/明细文案）；FIX-120 的静态模拟预览已由用户确认方案 A，相关改动已随 `5dfe3c3` 提交；FIX-120 的实际原生/真机截图仍待补。

## 当前任务

### A. 在线能力与插件

- [x] 外部 Lua 插件接入（`sulafat.netease` / `sulafat.bilibili` 独立仓库）：公开搜索、歌词、取流、按会员等级封顶的音质选择、Mock/Gateway 多平台登录选择、受限 HTTPS `host.http`（Windows WinHTTP / Android JNI / Linux rustls）、网络授权弹窗、插件商店、插件卸载、Lua 控制台。
- [x] 在线播放边下边播（约 10 秒预缓冲）与完整缓存秒开（FEAT-027）；在线流缓存治理 V1（FEAT-032：稳定键、sidecar、配额、LRU、租约、取消、Spool、恢复清理）。
- [~] **真实账号与联网回归**：真实 VIP/SVIP 音质提升与会员识别仅有离线单测/探针；真实扫码登录、插件商店下载安装、检查更新、本地无歌词歌曲的在线歌词查找未做全量真实联网回归；写入类操作（歌单/收藏/评论/推荐/一起听等）未接 UI。
- [ ] **视频平台收藏夹不进入我喜欢（Android 真机剩余）**：后端 `favorite_gateways` 过滤与单测已完成（FIX-077），但 Android 真机部分尚未完成：构建/安装新 APK、把 `sulafat.bilibili` 从 v0.1.0 升级到 v0.1.1、重新加载插件，验证默认收藏夹不进入“我喜欢”且普通音乐源红心同步正常（自 `docs/HISTORY.md` 恢复）。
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
- [ ] **打开方式关联后曲目显示封面（详细信息视图）**：Windows 11 资源管理器“详细信息”视图不支持缩略图，仍显示关联应用图标；已注册 ShellEx 仅让大/中图标等视图使用内嵌封面（FIX-078），未实现自定义图标处理器；如要详细信息列表也显示封面，需要另案设计 Shell 图标处理器并实测（自 `docs/HISTORY.md` 恢复）。

### C. 引擎、持久化与性能

- [ ] 曲库索引缓存（按 mtime/大小增量）——当前每次启动都重新解析标签；扫描取消与进度百分比。
- [x] 封面两级持久化缩略图（384/768px，2 个后台 Worker 有界调度、当前/相邻页优先、切页取消）与专辑聚类/分页；原图不再进入列表 UI。
- [~] 缩略图缓存清理策略（LRU）：已由 FIX-109/110 与 FEAT-068 实现（磁盘默认容量 64 MiB、48 MiB 触发/40 MiB 目标，16 MiB 内存层低水位 8 MiB，容量可在设置→存储调整，2～4 个解码 worker）；未原生/真机实测，UI 预览待确认；启动/空闲/连续播放后的 Working Set 与 Private 曲线仍为单点读数，需设内存/包体门禁。
- [x] 队列、来源、当前索引与播放模式跨重启持久化（FEAT-031）；`state.json` 已保存收藏/时间/最近播放/歌单/音量/外观偏好/上次扫描文件夹/在线音质/插件开关与授权/账户网关/退出最小化/无边框窗口。
- [ ] 设置持久化补全：当前页/分页与推荐权重重启后不保留（按需增加）；补充重启持久化回归单测。
- [ ] 播放格式矩阵（M4A/AAC/OGG/Opus 实听）、音频设备切换/独占/错误恢复；`seek` 边界与循环模式在结尾处的行为。
- [ ] 全库扫描时同时重建多份 `album_entries` 的性能优化；艺术家分组每页重建；缓存派生列表。
- [ ] **P3 内嵌封面按需重新提取**：`IndexedTrack.cover` 是 `PathBuf`，只有扫描时调用 `cache_cover`，缓存缺失时无法从音频标签重新提取，因此不能对仍被引用的内嵌封面做硬容量淘汰；后续改为可重新解析的 `CoverKey`/按需提取后才能进入真正容量管理。当前孤儿回收/在线 LRU 不依赖它（自 `docs/HISTORY.md` 恢复）。

### D. 发行工程

- [x] 跨平台 CI（`.github/workflows/multiplatform-beta.yml`）：Windows x64 setup/zip、Linux x86_64/arm64 deb/flatpak/tar.gz、Android arm64 APK（v0.3.2 起 release 签名）；`v0.4.2-beta1` 已由 CI run #53077044947 全流程构建发布；最新 `v0.4.3-beta.1` 已发布（版本与发布说明提交 `5dfe3c3`，tag `v0.4.3-beta.1`；CI run `53298861307` 全平台成功；发布说明、发布资产与验收见 `docs/BETA-RELEASE.md`）。
- [~] Windows 安装器：保持/恢复 Bern 原生 `setup.exe`（`lilt/Bern.toml` `installer = "exe"`），Windows 工作流产出/上传 `Sulafat-<version>-windows-x64-setup.exe` 并保留便携 ZIP（撤销 FEAT-037 的 MSI 切换，FIX-062）；本机已产出过 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`；最新 `0.4.3-beta.1` 已由 CI run `53298861307` 成功构建 `Sulafat-0.4.3-beta.1-windows-x64-setup.exe` 与便携 ZIP；本机安装测试仍待验证（见 GitHub Release 与 `docs/BETA-RELEASE.md`）。
- [ ] 在另一台干净 Windows 机器安装运行验证（当前仅开发机隔离数据目录+夹具库与 CI 构建）；Android 真机已在本机 Redmi K70 覆盖安装验证（见顶部当前轮次），仍需其他机型/干净环境复测。
- [ ] Windows 代码签名与 SmartScreen；更新元数据 Ed25519 签名（自动检查/后台下载/确认安装与 SHA-256 校验已实现，见 2027-01-02 FEAT-062）。
- [ ] **Android Developer Verification 注册**：在 Android Developer Console 为非 Play 分发注册 applicationId `dev.lilt.player`、开发者身份与 APK 签名证书 SHA-256 指纹（release 证书 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`）；开源仓库注册流程待评估；未注册时认证设备上可能需要一次性 Advanced Flow（自 `docs/HISTORY.md` 恢复）。
- [ ] **Android 签名与 Play App Signing 规划**：保持 applicationId 与签名证书稳定、`versionCode` 通过 `scripts/patch-android-version.py` 单调递增；若未来上架 Google Play，需规划 Google Play App Signing 上传密钥与应用签名密钥差异，并改用 Play In-App Updates/商店跳转而非 `REQUEST_INSTALL_PACKAGES` 自更新（自 `docs/HISTORY.md` 恢复）。
- [ ] **Android 更新渠道真机验证**：分别以 `LILT_DISTRIBUTION_CHANNEL=direct-apk` / `google-play` / `third-party-store`（配 `LILT_ANDROID_STORE_URL`）构建 APK，在真机验证“前往官方更新渠道”打开正确页面、自动检查静默失败不弹窗、Android 版不出现自动下载开关与安装按钮；未开始（自 `docs/HISTORY.md` 恢复）。
- [ ] 将页面/冒烟测试进一步自动化；若脚本或产品再改，重跑 `scripts\build-windows-beta.ps1` 并更新 `docs/BETA-RELEASE.md` 的校验和/大小/结果。

### E. 等待用户决定

- [ ] **外观 DPI 缩放**：2026-12-27 在 Bern 0.7.1 上评估无运行时 UI 缩放/字号缩放 API（升级 0.7.4 后未复核），系统 DPI 已自动跟随；是否接受仅“跟随系统”或改用分页/重载方案。
- [ ] **播放引擎**：当前为本机 Rust 引擎（Symphonia 解码 + rubato 重采样 + cpal 输出），在线插件解析后走同一引擎；是否更换。

### F. 依赖升级待评估（自 docs/HISTORY.md 恢复）

- [ ] **评估 Bern 0.7.4 → 0.8.1（未开始）**：Cargo 提示 `bern-ffi` / `bern-adapter-cli` 0.7.4（可用 0.8.1）。0.8.0 新增 `Menu` 动态子节点、`Button`/`IconButton` 按住连发 `repeat`、`auto_focus` 与统一 `Esc`/IME 分发、无边框多实例 `utility` 悬浮窗、`Window(keep_screen_on:)`、`WebPage(init_script:)`、统一 Tooltip 与 `ScrollView(clip:)`、`photo`/`save_video`/剪贴板图像/Android `install_packages` 与 TV 支持、`bern-protocol` 多文件模块与多 trait 合并、胶水依赖精确 `=x.y.z`；0.8.1 七端 `Stack` 悬停 `scale`/`shadow` 统一、Windows 凭据改 DPAPI 加密文件并迁移旧 Credential Manager 条目；`bern-adapter-cli` 自身 0.7.4→0.8.1 无源码变更。升级需同步 `lilt/Cargo.toml`、`lilt/Cargo.lock`、`packaging/windows/{glue,tools}-Cargo.lock`、本地 `.tools/bern-cli`、CI `BERN_VERSION`、`scripts/linux-cargo-wrapper.sh` 的固定规则（0.8 起 Bern 自律锁定，sed 可能需调整）；风险是 `scripts/patch-winui-runtime.py`、`scripts/patch-android-runtime.py`、`scripts/patch-android-version.py` 与 vendored `bern-gtk` 的锚点按 0.7.4 编写，需逐项验证。**不混入本次 beta，先单独评估再决定是否升级。**
- [ ] **target-lexicon 0.13.5 → 0.13.6（非 Sulafat 直接依赖）**：Cargo 提示 `target-lexicon v0.13.5 (available: v0.13.6)`；`lilt/Cargo.lock` 与 `packaging/windows/{glue,tools}-Cargo.lock` 均不含该 crate，来源应为工具链或其他工程。0.13.6 仅新增目标三元组（Arm64_32/watchOS、z/OS、Hyperlight 等），暂不处理，待工具链升级时复核。
