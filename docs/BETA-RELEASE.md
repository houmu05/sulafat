# Sulafat / 天琴 0.4.1-alpha.5 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.5`
- 应用版本：`0.4.1-alpha.5`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-27（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.5 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.5>
- 上一份验收记录：[BETA-RELEASE-0.4.1-alpha.4.md](BETA-RELEASE-0.4.1-alpha.4.md)

## 1. 本轮变更（自 v0.4.1-alpha.4 起，更改 ID）

### 新增功能

- `[FEAT-026]` 打开“我喜欢”按 15 秒节流重试在线喜欢同步；`host.info().features` 在 Android 同步声明 `http`。
- `[FEAT-027]` 在线播放边下边播：`lilt-lua` 流式响应回调与 `download_media_stream`、`lilt-audio` `StreamGate`/`GrowingSource`/`load_stream`，约 10 秒预缓冲后开播并继续写完整缓存，已有完整缓存命中秒开。
- `[FEAT-028]` Linux HTTPS 传输（rustls 0.23 + ring，系统 CA，HTTP/1.1，Content-Length/chunked，无重定向），检查更新/下载/流式播放可在 Linux 工作。
- `[FEAT-029]` 歌词三层视觉权重、居中平滑滚动与手动滚动暂停跟随（协议 `LyricLine.distance`、`set_lyrics_browsing`/`follow_lyrics`）。
- `[FEAT-030]` 本地行为驱动 + 确定性每日 8 张专辑推荐（独立 `recommendation.json`，四类推荐面板与推荐卡片播放）。
- `[FEAT-031]` 播放队列短期意图信号（`QueueOrigin`）与本地队列跨会话持久化（顺序/当前索引/播放模式）。
- `[FEAT-032]` 在线流式缓存治理 V1：SHA-256 稳定 Request/Variant Key、sidecar `.meta`（`Writing/Complete/Invalid`）、真实后缀稳定路径、Windows/Unix 原子替换、快速命中与 resolve 后精确匹配、配额预留/LRU/剩余空间保护、RAII 活动租约、取消令牌与 `Running→Committing` 提交仲裁、独立 `<data>/spool/` 会话 Spool、启动后台恢复与旧 `.done` 缓存清理（跳过 `streams/saf`），插件 `stream` 可选 `cachePolicy`。

### 修复问题

- `[FIX-029]` Android SAF 媒体库下载不再直接报不支持：先暂存下载，再通过 `bern::platform::export_path` 写入授权目录。
- `[FIX-030]` Android 音频输出设备断开（AAudio `DeviceNotAvailable`）自动重建输出流并按播放位置续播，不再误报播放失败。
- `[FIX-031]` Linux 请求重复发送 `User-Agent` 导致 Bilibili 搜索返回空结果；仅插件未提供时追加默认 UA。
- `[FIX-032]` 旧在线缓存无限增长/切歌不停止下载且可能提交 `.done`/降级实际音质缓存冒充高音质请求/完整缓存播放可被清理；改用缓存治理并修复音质双路径匹配、取消、租约与旧缓存迁移清理。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **151 passed / 4 ignored**（audio 5、backend 85、core 4、domain 5、lua 52 + 2 ignored + 2 live ignored）。
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`。
- `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core` 通过。
- 缓存模块单测覆盖键规范化、Windows 原子替换、音质匹配/降级精确复用、恢复校验与旧/孤儿文件清理且保留 `saf`、配额预留/LRU/租约保护、空间不足/探针失败回退 Spool、取消/提交竞态、会话 Spool 与同键并发、`no-store` 拒绝提交、`cachePolicy` 解析、`last_access` 落盘与磁盘空间查询（Windows 实测读取当前卷）。

## 3. CI 与发行产物

- 推送 tag `v0.4.1-alpha.5` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- 本版发布前未重新执行 Windows 本地打包与隔离冒烟；产物由 GitHub Actions 构建。
- 未在原生窗口/真实在线音源实测首播预缓冲、缓存秒开、切歌取消、插件禁用、配额驱逐后的播放行为；未在 Windows/Linux 实测打开文件期间租约释放与删除时序，未在 Android 真机验证 `statvfs`、文件句柄、SAF 导出与音频设备恢复；未真机验证真实响应 `cachePolicy`/`no-store` 与真实账号登录态。
- 在线缓存跨会话 Range/ETag 续传（V1.1）、任意分块读取与下一首预取未实现；当前增长文件架构下 `session`/`no_store` 策略仍会写临时 Spool，不承诺零落盘。
- 歌词视觉状态、每日推荐与队列恢复仅通过单测/静态预览/历史隔离实例验证，本轮未做完整原生人工回归；Android 真机仍缺验证。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
