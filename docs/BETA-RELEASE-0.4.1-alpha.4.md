# Sulafat / 天琴 0.4.1-alpha.4 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.4`
- 应用版本：`0.4.1-alpha.4`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-27（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.4 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.4>
- 上一份验收记录：[BETA-RELEASE-0.4.1-alpha.3.md](BETA-RELEASE-0.4.1-alpha.3.md)

## 1. 本轮变更（自 v0.4.1-alpha.3 起，更改 ID）

### 新增功能

- `[FEAT-016]` 系统“打开方式”/外部音频文件直接播放（`[[app.opens]]` + `LiltEngine::wake` 消费 `take_opened()`）。
- `[FEAT-017]` Android SAF 媒体库文件夹选择（移除所有文件访问权限；扫描与播放缓存走 `bern::files`，未真机验证）。
- `[FEAT-018]`/`[FEAT-019]`/`[FEAT-020]`/`[FEAT-021]` 无边框窗口开关与自绘集成顶栏、退出时最小化到系统托盘（首次退出询问、设置可改）、侧栏补充“我喜欢/专辑/艺术家”入口。
- `[FEAT-022]` 哔哩哔哩 Lua 网关 `sulafat.bilibili`（外部插件仓库，含 WBI 签名、DASH 取流、字幕/LRCLIB 歌词、QR/Cookie 登录）与可选联网测试 `live_bilibili.rs`。
- `[FEAT-023]`/`[FEAT-024]` 移动端 compact 界面适配（悬浮 Tab Dock、迷你播放条、紧凑搜索/歌单/正在播放布局）与多插件登录平台选择（`select_online_gateway`、设置→账户平台胶囊）。
- `[FEAT-025]` 接入 `lilt/deny.toml` 与 `cargo deny`/`cargo audit` 依赖审计流程。

### 修复问题

- `[FIX-020]` 二维码 Reed-Solomon 纠错码系数方向写反导致扫码器拒识。
- `[FIX-021]` 相同艺术家不同标签写法被拆成多个条目（按归一化词集合合并）。
- `[FIX-022]`–`[FIX-025]` 无边框播放页顶部黑条改沉浸、窗口控制按钮与返回按钮改透明、音质下拉改透明胶囊菜单。
- `[FIX-026]` 移动端紧凑布局窄屏拥挤/控件错位。
- `[FIX-027]` 长扫码 URL 重新支持（QR 编码器扩展为 Version 1–10 自动选版及多块 RS 交织）。
- `[FIX-028]` 修复 `cargo clippy --workspace -- -D warnings` 45 处失败并重新格式化。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **109 passed / 3 ignored**（backend 47、lua 51 + 1 ignored、live_netease 1 ignored、live_bilibili 1 ignored、core 4、domain 4、audio 3）。
- `bern check --target windows` 与 `--target android` → **50 components / 3 windows**（前序记录；本版仅版本号与文档更新，未重跑打包）。
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`（仅依赖重复版本 warning）。
- `cargo audit` → **0 vulnerability / 9 unmaintained warning**（chrono、paste、ttf-parser、zbus_names、zvariant、zvariant_derive，均无可用修复升级）。

## 3. CI 与发行产物

- 推送 tag `v0.4.1-alpha.4` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- 本版发布前未重新执行 Windows 本地打包与隔离冒烟；产物由 GitHub Actions 构建。
- 无边框窗口、托盘最小化、侧栏导航、移动端 compact 与登录平台选择等界面改动在开发轮仅做隔离实例/静态 DSL 验证，未做全量原生人工回归；Android 真机/模拟器、真实账号扫码/登录态、在线播放与下载未实测。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
