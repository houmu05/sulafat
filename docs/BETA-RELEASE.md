# Sulafat / 天琴 0.4.3-beta.1 — 多平台原生测试版发布准备

- 发行标签：`v0.4.3-beta.1`（已发布，GitHub Actions run `53298861307` 全平台成功）
- 应用版本：`0.4.3-beta.1`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.4
- 发布：2027-01-02 20:58（Asia/Shanghai）已发布；GitHub Release “Sulafat 0.4.3-beta.1 (multi-platform beta)”（prerelease，CI run `53298861307` 全平台成功）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.3-beta.1>
- 版本规则：按 `AGENTS.md` §0 的「新功能 → alpha、修 bug → beta」规则；自上版 `v0.4.3-alpha.2` 无新增功能，仅修复与文档整理，同一 `0.4.3` 周期进入 `beta.1`。
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.3-alpha.2 起，更改 ID）

### 新增功能

- 无。

### 修复问题

- `[FIX-116]` Android 通知/提示音抢占音频焦点时音乐直接暂停 → 非通话/铃声模式把实际输出压低到 30%（不改用户音量或持久化值），通话/铃声模式仍暂停；焦点恢复、暂停/停止与切歌时还原。
- `[FIX-117]` 已下载的在线歌曲在正在播放页仍显示“下载”，重复点击会生成 `(1)` 文件 → `Snapshot.current_downloaded` 隐藏下载入口，`download_current` 以 `already_downloaded` 拒绝重复下载。
- `[FIX-118]` Android SAF 曲库的重复歌曲只能保留、不能移除 → 新增 SAF 文档删除，Android 启用“移除重复项”并走两步确认，提示可能无法从系统回收站恢复；桌面仍移入回收站。
- `[FIX-120]` 已下载在线歌曲不记录音质，低音质下载后切到更高在线音质仍隐藏下载按钮并拒绝重复下载 → 记录 `actual_quality`/`requested_quality`，选中更高音质时显示“升级音质”，新文件成功后才替换旧已知低档文件（桌面回收站；Android SAF 先确认）；插件会员上限导致的降级按已请求档位视为已满足；旧无音质记录允许重下一次但不自动删除旧文件。
- `[FIX-121]` 更新下载路径直接拼接远端 release 的 tag 预发布段与资产名，构造 `../` 可逃逸 `<data>/updates` → 只接受安全单一路径段，下载、状态恢复与安装前取路径均拒绝非法值。
- `[FIX-119]`（文档整理，不计入发布说明）归档 AGENTS.md/TODO.md 历史记录到 HISTORY.md，降低默认上下文。

## 2. 自动化与本地验证

- 本轮（FIX-120/121）后已通过：`cargo fmt --all --check`；`cargo clippy --locked --offline --workspace -- -D warnings`；离线 `cargo test --locked --offline --workspace` → **308 passed / 6 ignored**（audio 7、backend 220 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 `duplicate` 告警）；`bern check --target windows` 与 `--target android`（56 components / 3 windows）；`git diff --check`。
- 验证范围：FIX-120/121 仅单测与静态检查，**未做真实插件在线下载/升级、真实更新下载、原生窗口、APK 构建或 Android 真机验证**；FIX-116–118 的验证见 `AGENTS.md` 顶部 2027-01-02 记录（FIX-117/118 曾在上一轮 Android release APK 真机验证，FIX-116 仅有用户体感确认，30% 压低量未做声学或焦点回调日志验证）。
- FIX-120 的静态模拟预览位于忽略目录 `vibe_images/sulafat-android-upgrade-quality-button-preview.png` 与 `vibe_images/sulafat-android-upgrade-quality-confirm-preview.png`（非实机截图）；用户已确认方案 A（统一高度与样式、宽度随文字），已纳入本次提交。
- 本次发布准备仅改版本号、CI 默认值/发布说明、本地打包默认值与本验收文档；**未重跑**本地 Windows release 打包、APK 构建、原生窗口与 Android 真机测试；产物由 GitHub Actions 在 tag 推送后构建。

## 3. CI 与发行产物

- tag `v0.4.3-beta.1` 推送后由 `.github/workflows/multiplatform-beta.yml` 触发全平台构建、打包并创建/更新 GitHub prerelease；run [`53298861307`](https://github.com/houmu05/sulafat/actions/runs/53298861307) 全平台成功（prepare、Windows x64、Linux x86_64/arm64、Android arm64、release 均通过），Release 已创建。
- 已发布资产：Windows x64 `Sulafat-0.4.3-beta.1-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。
- Android：`0.4.3-beta.1` 的 `versionCode` 为 **403201**（高于 `v0.4.3-alpha.2` 的 403102，同签名可覆盖升级）；CI 在 `bern package` 后执行 `scripts/patch-android-version.py --check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。发布后本地复核 release APK：`versionCode=403201`、`versionName=0.4.3-beta.1`，SHA-256 与发布 `.sha256` 一致（`9813888289b55dc699fe211d096ab08a2e1d61905f08a840e5a0c49c7162550e`）。

## 4. 已知限制 / 未验证

- FIX-120：仅单测/静态检查；**未做真实插件下载与升级、原生窗口、Android APK 真机验证**；实际渲染预览待用户确认。旧无音质记录不自动替换/删除旧文件（可能是收藏同步建立的用户原始本地文件关联）；插件降级按请求档位视为已满足。
- FIX-121：仅路径层面防御性加固，**未做真实更新下载**；更新元数据 Ed25519 签名与 Windows 安装包代码签名仍未实现，正式版发布前需决策。
- FIX-116：30% 压低量未做声学测量或 `-2`/`-3` 焦点回调日志验证；抓到的 QQ 通知未产生 `MediaFocusControl` 请求。
- FIX-117/118：上一轮 Android 真机验证基于 `0.4.3-alpha.2` 构建；本 beta 版本尚未重新构建 APK 或真机回归。
- `scan_plugins` 仍在 UI 命令线程同步执行 `PluginRuntime::new + describe`，异常插件最长可阻塞约 40 秒；异步化尚未实现。
- 通用限制：Windows `setup.exe` 未代码签名（SmartScreen 可能提示）；Android 使用 release 签名时同签名可直接覆盖升级，切换签名前需卸载。
