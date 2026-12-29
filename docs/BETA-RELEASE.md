# Sulafat / 天琴 0.4.1-alpha.8 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.8`
- 应用版本：`0.4.1-alpha.8`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-29（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.8 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.8>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.1-alpha.7 起，更改 ID）

### 新增功能

- 无。

### 修复问题

- `[FIX-056]` 在线流缓存保存在应用数据目录，Android 备份会把无损缓存整包打包（实测 215 MB 备份）→ `cache_root()` 改用平台缓存目录（Android 系统 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`；Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`；`LILT_DATA_DIR` 覆盖时落在 `<data>/cache`），`streams/`、`spool/`、`streams/saf/` 全部迁入；启动清理旧 `<data>/streams`、`<data>/spool`；系统清缓存后 lookup/prepare/clear/LRU 自动回收失效条目并归还占用账目。
- `[FIX-057]` 单曲 48 MiB 同时充当持久缓存准入上限与传输硬上限，长曲/Hi-Res 超过 48 MiB 播放与下载直接失败 → 拆为 `PERSISTENT_TRACK_MAX_BYTES`（48 MiB，持久缓存准入/配额预留）与 `ONLINE_STREAM_TRANSFER_MAX_BYTES`（512 MiB，传输硬上限）；已知超限曲目改走 `SessionSpool`，大小未知时写入超过持久上限后标记不可提交并在播放结束后清理；首缓冲上限与下载到曲库同步使用 512 MiB。
- `[FIX-058]` 断点续传只校验 206 与 `Content-Range` 起始偏移，远端内容变化时可能拼接新旧字节 → 首次响应记录 ETag/Last-Modified/Content-Length，续传带 `If-Range`（强 ETag 优先，弱 ETag 回退 Last-Modified，无校验器拒绝续传），续传响应必须为 206 且校验器与 `Content-Range` 起止/总长一致，完成后校验已写字节数；不一致或返回 200 直接失败，不截断/覆盖正在解码的文件。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **169 passed / 4 ignored**（audio 5、backend 98、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）。
- `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0）。
- Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`）通过。
- 双端 `bern check` 与 Windows release 重构建本轮未重跑；新增/修改项已如实标注未验证边界。

## 3. CI 与发行产物

- 推送 tag `v0.4.1-alpha.8` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- FIX-056 未在 Android 真机验证新缓存路径、系统备份排除与旧目录清理，未重新生成 Android 备份确认体积；已导出的旧备份不会自动缩小。
- FIX-057 未用真实长曲/Hi-Res 实测流式播放与 spool 清理，未在 Android 真机验证。
- FIX-058 未做断流注入或真实 CDN 续传回归，未在 Android/Linux 实测；无可用 ETag/Last-Modified 的资源在网络中断时会直接失败而非冒险续传。
- 在线缓存 P1/P2 待办（动态配额、低存储主动 trim、低资源运行时预算、设置页文案、跨音质聚合淘汰、访问时间写回等）已记入 [`TODO.md`](../TODO.md)（FIX-059），尚未实现。
- 本次发布为版本/文档与发布说明更新，未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
