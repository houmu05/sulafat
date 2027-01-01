# Sulafat / 天琴 0.4.2-beta2 — 多平台原生测试版验证记录

- 发行标签：`v0.4.2-beta2`
- 应用版本：`0.4.2-beta2`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.4
- 发布：2027-01-01（Asia/Shanghai），GitHub Release “Sulafat 0.4.2-beta2 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta2>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.2-beta1 起，更改 ID）

### 新增功能

- `[FEAT-055]` 正在播放页的专辑标题可点击；在线曲目点击专辑后按标题与艺术家严格匹配解析在线专辑并异步回填曲目（未知专辑仍返回 `unknown_album`），本地曲目仍进入本地专辑页。
- `[FEAT-056]` 正在播放页进度条改为同一根三态轨道（已播放 / 已缓冲 / 未缓存），原生 Slider 透明叠加保留真实触控热区与无障碍；拖动时显示时间预览并在松手后提交，新增 `preview_seek`/`seek_from_bar` 与快照预览字段。
- `[FIX-074]` 升级 Bern 到 0.7.4：`lilt/Cargo.toml` 固定 `=0.7.4`，同步 Cargo.lock、Windows glue/tools lockfile、CI `BERN_VERSION`、本地 CLI 与 vendored `bern-gtk`（保留 `LazyGrid`/`LazyRow` dispose 修复与回归测试）；Windows/Android 构建期补丁继续适配 0.7.4。

### 修复问题

- `[FIX-071]` B 站 DASH `audio/mp4`（AAC-LC）在 Symphonia 探测时 `codec_params.channels=None` 被误判为 0 声道而拒绝播放 → 允许未知声道并在每个解码包后用实际 `SignalSpec` 声道数复核；在线播放错误同步更新 `online_status`；新增 AAC M4A 夹具与单测。
- `[FIX-072]` 正在播放页信息层级与操作语义混乱 → 艺术家/专辑同行同字号，播放/循环/队列/音量控制分级，循环四项菜单并支持直接 `set_play_mode`，移除四宫格专辑入口，音质改为胶囊，空歌词居中提示。
- `[FIX-073]` Windows 二级菜单直角/弹层不透明与 Android 菜单仅 4dp 圆角 → 模式/音质菜单改为 `PopoverButton` 圆角菜单行（强调色选中态），Windows 经构建期补丁为 12px 圆角并改写半透明弹层，Android 生成 Kotlin 补丁为 14dp 圆角与 88% 透明容器，Linux 使用 libadwaita 原生圆角。
- `[FIX-075]` 提交 `40d0160` 截断 `AGENTS.md` 且 2026-12-28 历史未归档 → 恢复 `2026-12-29` 条目与第 1–9 节当前事实，将 10 个 2026-12-28 历史章节补入 `docs/HISTORY.md`。

## 2. 自动化与本地验证

- 本版发布准备（2027-01-01）重跑：`cargo fmt --all --check` 通过；`cargo clippy --locked --offline --workspace -- -D warnings` 通过；离线 `cargo test --locked --offline --workspace` → **193 passed / 4 ignored**（audio 7、backend 120、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）；`cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`；`git diff --check` 通过。
- 功能轮次记录：`bern check --target windows`/`--target android`（56 components / 3 windows，Bern 0.7.4 CLI）与 Linux 目标检查通过；Android 目标 `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`）通过。
- Windows：`bern build --target windows --release`（Bern 0.7.4 CLI，经生成期补丁）成功；隔离实例 1850×1150 原生截图验证正在播放页、三态进度条拖动、二级菜单圆角/半透明/选中态、音量弹层等（见 FEAT-055/056、FIX-072/073、FIX-074 记录）。
- 本次发布准备仅重跑上述 fmt/clippy/test/deny 与文档检查，**未重跑** `bern check`、Windows release 构建、本地打包与原生/真机测试；产物由 GitHub Actions 在 tag 推送后构建。

## 3. CI 与发行产物

- tag `v0.4.2-beta2` 推送后由 `.github/workflows/multiplatform-beta.yml` 触发全平台构建、打包并创建/更新 GitHub prerelease；当前构建状态待 CI 完成后更新。
- 预期资产：Windows x64 `Sulafat-0.4.2-beta2-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。
- Android：`0.4.2-beta2` 的 `versionCode` 为 402202（高于 `0.4.2-beta1` 的 402201）；CI 在 `bern package` 后执行 `scripts/patch-android-version.py --check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。

## 4. 已知限制 / 未验证

- `FEAT-055` 在线专辑解析只用通用 Lua 夹具单测验证，**未用真实网易云/哔哩哔哩登录账号实测**；`FEAT-056` 真实在线流的三态缓冲未实拍，Android/Linux 未实机验证。
- `FIX-071` 仅以 AAC M4A 夹具与单测验证，**未重建并在线实测该错误状态**；`FIX-073` 的 Android 仅校验生成 Kotlin 补丁与幂等，**未编译 APK/真机/模拟器实测**，Linux 仅核对 libadwaita 1.7.6 CSS（15px 圆角），**未原生实拍**；Windows 的弹层补丁依赖构建期生成运行时补丁。
- `FIX-074` 的 `lilt/vendor/bern-gtk` 仅完成 manifest/rustfmt 校验，**未在 Linux 编译或运行**；Windows 0.7.4 应用已通过 release 构建与原生冒烟，**未做 0.7.4 下 Windows 安装器实装**。
- 本次发布准备未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 beta 测试版。
