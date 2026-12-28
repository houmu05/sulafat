# Sulafat / 天琴 — 原生主线 TODO

> 主线：`lilt/`（Rust + Bern 0.7.1，Windows x64 / Linux / Android 原生应用）。
> 旧 Node + Edge/Chrome 预览（`legacy-desktop/`）已移除，不再扩展或交付。图例：`[x]` 已实测；`[~]` 部分实现或缺验证；`[ ]` 未做。
> 当前版本验收见 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；工程实现、边界与测试基线在 [`AGENTS.md`](AGENTS.md)；更早的逐轮记录与历史任务清单归档在 [`docs/HISTORY.md`](docs/HISTORY.md)（不默认加载）。`README.md` 只保留给人类看的项目介绍与特点。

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
- [ ] 本地歌曲自动补全封面与歌词（保守匹配、拒绝翻唱/钢琴版、本机缓存；关闭插件后隐藏匹配媒体）。
- [ ] 在线歌词/封面来源回退（如第三方源）的 Rust 原生 HTTP 客户端、限流/超时/重试/取消与缓存；保持「关掉插件 = 纯本地播放器」：中止在途请求、清空在线列表并断言零请求。
- [~] Lua 插件宿主超时/并发：单次 call 有预算/墙钟与 VM 重建，但 `scan_plugins` 仍在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`，无独立 worker/崩溃隔离。
- [~] 流缓存 V1 仅单测与编译验证，待原生窗口/真实在线音源实机复核（首播、缓存秒开、切歌取消、配额驱逐、租约释放删除时序、Android `statvfs`）；仍缺队列内在线曲目跨重启续播与 V1.1 连续前缀 Range/ETag 续传。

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
- [~] 缩略图缓存清理策略（LRU）；启动/空闲/连续播放后的 Working Set 与 Private 曲线仍为单点读数，需设内存/包体门禁。
- [x] 队列、来源、当前索引与播放模式跨重启持久化（FEAT-031）；`state.json` 已保存收藏/时间/最近播放/歌单/音量/外观偏好/上次扫描文件夹/在线音质/插件开关与授权/账户网关/退出最小化/无边框窗口。
- [ ] 设置持久化补全：当前页/分页与推荐权重重启后不保留（按需增加）；补充重启持久化回归单测。
- [ ] 播放格式矩阵（M4A/AAC/OGG/Opus 实听）、音频设备切换/独占/错误恢复；`seek` 边界与循环模式在结尾处的行为。
- [ ] 全库扫描时同时重建多份 `album_entries` 的性能优化；艺术家分组每页重建；缓存派生列表。

### D. 发行工程

- [x] 跨平台 CI（`.github/workflows/multiplatform-beta.yml`）：Windows x64 setup/zip、Linux x86_64/arm64 deb/flatpak/tar.gz、Android arm64 APK（v0.3.2 起 release 签名）；最新 `v0.4.1-alpha.5` 已发布。
- [ ] MSI 安装器：当前用 Bern 原生 `setup.exe`（`installer = "exe"`）；MSI 此前在中文路径工作区因 makecab DDF 编码与 MSI 1631 失败，需在 ASCII 构建目录复查。
- [ ] 在另一台干净 Windows 机器与 Android 真机安装运行验证（当前仅开发机隔离数据目录+夹具库与 CI 构建）。
- [ ] Windows 代码签名与 SmartScreen；自动更新器（当前仅检查更新并显示提示）。
- [ ] 将页面/冒烟测试进一步自动化；若脚本或产品再改，重跑 `scripts\build-windows-beta.ps1` 并更新 `docs/BETA-RELEASE.md` 的校验和/大小/结果。

### E. 等待用户决定

- [ ] **外观 DPI 缩放**：Bern 0.7.1 无运行时 UI 缩放/字号缩放 API，系统 DPI 已自动跟随；是否接受仅“跟随系统”或改用分页/重载方案。
- [ ] **播放引擎**：当前为本机 Rust 引擎（Symphonia 解码 + rubato 重采样 + cpal 输出），在线插件解析后走同一引擎；是否更换。

## 上下文重启后的第一件事

完整重启指引（阅读顺序、构建/调试环境、短 ASCII 路径与 TEMP 限制、live 测试、下一步）见 [`AGENTS.md`](AGENTS.md) §6–§8。重启时先读 AGENTS.md、本文件与当前 `docs/BETA-RELEASE.md`；不要默认读 `docs/HISTORY.md`。

- 工具链环境按 `AGENTS.md` §6.2 设置；当前测试基线 **151 passed / 4 ignored**、`bern check` 双端 **49 components / 3 windows**（最近一次于 FEAT-030 轮验证）、Windows release 构建通过（详见 `AGENTS.md` §7）。
- 应用 exe 与 CLI 都从短 ASCII 目录运行；不要删除 `.tools/`；旧 `legacy-desktop/` 已移除，不要重新接回构建或交付。
