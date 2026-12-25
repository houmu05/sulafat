# Sulafat / 天琴 0.3.2-beta.1 — 多平台原生测试版验证记录

- 发行标签：`v0.3.2-beta.1`（指向提交 `b391f75`，main 合并提交 `387f718` 与其树一致）
- 应用版本：`0.3.2`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-25（Asia/Shanghai），GitHub Release “Sulafat 0.3.2-beta.1 (multi-platform beta)”（prerelease）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.3.2-beta.1>
- 上一份 0.3.1 记录：[BETA-RELEASE-0.3.1.md](BETA-RELEASE-0.3.1.md)

## 1. 相对 0.3.1 的新增

- **Lua 插件管理**：设置→Lua 插件支持总开关、每插件单独启停（`Persist.disabled_plugins`）、插件管理卡片、Lua 控制台（`eval_console`）、以及首次网络访问授权弹窗（`plugin_consent_modal`，展示 manifest 白名单域名）。拒绝后可点击“重新授权”重新打开授权框；拒绝/未确认时插件以空白名单加载，允许后仍按精确 host+port 白名单校验。
- **插件不随应用分发**：移除 `lilt-backend` 内置 `sulafat.netease` 嵌入与自动安装；网易云网关位于独立仓库 [houmu05/sulafat-plugins](https://github.com/houmu05/sulafat-plugins)，需手动复制到插件目录后在设置→Lua 插件启用并授权。包内仅含示例插件。
- **在线音质选择**：设置→音频新增 标准 / 较高 / 极高 / 无损 / Hi-Res 选择（`Persist.online_quality`，默认极高）；`play_online_track` 按所选音质调用网关，按账号会员等级封顶并自动回退。
- **关于页检查更新**：设置→关于可查询 GitHub 最新 prerelease 并比较版本（不含自动下载/安装）。
- **许可证**：原创代码与文档改为 GPL-3.0-or-later。
- **Android 签名**：APK 现使用 Sulafat release keystore 签名，CI 会校验证书 SHA-256 指纹（`7abfdce0…9d6ae1a4`）；若 secret 缺失才回退 debug 签名。

## 2. 自动化与构建

- 本地：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **70 passed / 2 ignored**（lua 50、backend 12、core 2、audio 3、domain 3）；`bern check --target windows` 与 `--target android` 均 **24 components / 1 window**；`cargo check -p lilt-ui` 通过。
- CI「Multi-platform beta packages」run **51787155283**（tag `v0.3.2-beta.1`）**success**：prepare、windows-x64、linux x86_64/arm64、android、release 全部成功；含 Rust 单测、`bern check`、三平台打包、Windows staged CLI `--help` 冒烟、Android `libc++_shared.so` DT_NEEDED 闭包检查与 APK 签名指纹校验。

## 3. 发行产物（19 个资产）

| 文件 | 大小（字节） |
| --- | --- |
| Sulafat-0.3.2-beta.1-windows-x64.zip | 6,217,604 |
| Sulafat-0.3.2-beta.1-windows-x64-setup.exe | 4,760,576 |
| Sulafat-0.3.2-beta.1-android-arm64.apk | 10,466,725 |
| Sulafat-0.3.2-beta.1-linux-x86_64.tar.gz / .deb / .flatpak | 6,002,735 / 4,863,836 / 4,318,056 |
| Sulafat-0.3.2-beta.1-linux-arm64.tar.gz / .deb / .flatpak | 5,629,877 / 4,583,710 / 3,826,080 |

每个文件另附 `.sha256`，另有汇总 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- **Windows 原生界面未在本轮实拍/点击验收**：Lua 插件管理卡片、控制台、首次网络授权弹窗与重新授权按钮只通过 `bern check`（双端）与 `cargo check -p lilt-ui`；需在 Windows 应用内实际点击确认弹窗/开关行为。
- **插件仓库独立**：`sulafat.netease` v0.2.0 位于 <https://github.com/houmu05/sulafat-plugins>；未验证真实 VIP/SVIP 账号的无损/Hi-Res 提升，除搜索/歌词/取流/会话/Cookie 拒绝/QR web 外的操作未做真实联网联调。
- **在线网络仅 Windows**：Lua `host.http` 仍只有 Windows WinHTTP 实现；Linux/Android 可扫描播放本地音乐，但在线网易云不可用。
- **Android 竖屏 compact 布局**仍只通过编译校验，未在真机实拍；有关机真机安装/升级需按 release 签名验证。
- **未验证检查更新真实请求**在应用内端到端表现（仅离线单测与编译）。
- Windows `setup.exe`/MSI 未做代码签名，SmartScreen 可能提示；本版为预发布测试版。
