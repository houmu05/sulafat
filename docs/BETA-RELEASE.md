# Sulafat / 天琴 0.4.2-alpha.1 — 多平台原生测试版验证记录

- 发行标签：`v0.4.2-alpha.1`
- 应用版本：`0.4.2-alpha.1`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-29（Asia/Shanghai），GitHub Release “Sulafat 0.4.2-alpha.1 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-alpha.1>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.1-alpha.8 起，更改 ID）

### 新增功能

- 无（`FEAT-037` 曾将 Windows 安装包改为 MSI，已由 `FIX-062` 撤销，恢复仅 `setup.exe` + 便携 ZIP）。

### 修复问题

- `[FIX-062]` 撤销 `FEAT-037` 的 MSI 打包切换，Windows 恢复仅提供单窗口 `setup.exe`（`lilt/Bern.toml` `installer = "exe"`）+ 便携 ZIP；Windows 工作流恢复检测并上传 `Sulafat-<version>-windows-x64-setup.exe`，移除 MSI 上传与发布说明条目；MSI 此前在中文路径构建失败且 `ProductVersion` 会截断预发布标签（`0.4.2-alpha.1` → `0.4.2`）。验证：工作流 YAML 解析与 `bern check --target windows` 通过；本机已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`（6,018,048 字节）与同名 ZIP；未触发 CI、未安装实测。

- `[FIX-060]` 本地曲目在线歌词补全在网易云限流/空响应时误报“在线来源没有提供逐行歌词。”，每次搜索连发歌曲/专辑/艺术家/歌单 4 类 cloudsearch 且失败不重试 → 歌词查找只请求歌曲类搜索（插件新增可选 `types` 过滤，网易由 4 次降为 1 次）；后端对 405/406/429/-460、5xx、裸 `Request failed` 与网络/超时错误做最多 3 次退避重试（700ms/1.8s），搜索分页间隔 300ms；网易插件把 2xx 空/不可解析响应改抛可重试的 `502`、405 归为限流 429；错误提示区分「无歌词」「请求过于频繁」「上游响应异常」。
- `[FIX-061]` 应用启动即自动同步在线喜欢（本机 1176 条约 15+ 次请求），与歌词查找叠加触发上游限流 → 移除启动时自动同步，改为打开「我喜欢」页或会话刷新成功时按需同步；分页间隔 400ms，并对限流/网络错误退避重试后返回具体错误。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **170 passed / 4 ignored**（audio 5、backend 99、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）。
- `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0）。
- 插件仓库 `sulafat-plugins` 对应提交 `d7ef937`：网易/哔哩搜索支持可选 `types`，网易 `wire.lua` 空/不可解析 2xx 改抛 `502`、`entry.lua` 405 归为 429；仓库网易插件 live smoke 加载/搜索/歌词返回正常（匿名取流断言失败为测试前提）。
- 双端 `bern check` 与 Windows release 重构建本轮未重跑；新增/修改项已如实标注未验证边界。

## 3. CI 与发行产物

- 推送 tag `v0.4.2-alpha.1` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `Sulafat-0.4.2-alpha.1-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- FIX-062 已撤销 MSI 打包并恢复仅 `setup.exe`；本机已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`（6,018,048 字节），**未触发 CI，待下次 tag 或手动 workflow_dispatch 验证完整产物与安装**。
- FIX-060 / FIX-061 仅通过离线单测与插件 live 冒烟，**未重建 Windows 安装实例实测 405/空响应恢复与重试节奏，未在原生窗口复查打开「我喜欢」页同步，未在 Android/Linux 实测**。
- 在线歌词分类过滤与 405/502 映射位于独立插件仓库 `sulafat-plugins`；已安装的旧插件副本需同步该插件更新后才会获得完整限流错误分类（应用侧重试与提示区分已生效）。
- 上一版（v0.4.1-alpha.8）的 FIX-056–FIX-059 边界仍然适用：Android 真机缓存路径/系统备份排除、真实长曲与断流续传、在线缓存 P1/P2 待办等仍未实机验证或未实现。
- 本次发布为版本/文档与发布说明更新，未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
