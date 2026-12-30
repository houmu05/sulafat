# Sulafat / 天琴 0.4.2-alpha.3 — 多平台原生测试版验证记录

- 发行标签：`v0.4.2-alpha.3`
- 应用版本：`0.4.2-alpha.3`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-30（Asia/Shanghai），GitHub Release “Sulafat 0.4.2-alpha.3 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-alpha.3>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.2-alpha.1 起，更改 ID）

### 新增功能

- `[FEAT-048]` 在线下载歌曲完成后通过已启用的 Lua 网关补全标题、歌手、专辑、专辑艺术家、年份、歌词与封面并写入音频标签（FLAC/OGG/Opus 写 Vorbis Comments + PICTURE，MP3/WAV/AAC 写 ID3v2.3，M4A 写 MP4 ilst）；元数据或写标签失败只附加警告，不阻断音频保存。

### 修复问题

- `[FIX-063]` 修复 Linux/Flatpak 构建未注入 vendored `bern-gtk` 补丁（Bern 重写清单为 `[dependencies.bern-gtk]` 导致旧 wrapper 匹配失败），Linux 步骤断言 `[patch.crates-io]` 已写入；WSL Debian 构建与 WSLg 运行实测无 `Finalizing BernLazyGrid`/CRITICAL。
- `[FIX-068]` Android SAF 下载改为先构建 `Sulafat Downloads/<歌手 - 歌名>.<ext>` 暂存目录再导出整目录，构建期由 cargo wrapper 运行 `scripts/patch-android-runtime.py` 修补 Bern 生成的 `BernRuntime.kt` `exportPath` 复用已有同名目录；文件不再直接散落在所选 SAF 目录根部。

> 说明：`v0.4.2-alpha.2` 已被撤回并移出发行序列，本版基于 `v0.4.2-alpha.1` 之后保留的 `82411ed` 重新汇总。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **173 passed / 4 ignored**（audio 5、backend 102、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）。
- `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0）。
- Android 目标 `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过（本机 NDK `.tools/android-ndk-r30`）。
- 新增 `download_tags_use_gateway_song_album_and_prefer_synced_lyrics`、`download_tag_writer_embeds_metadata_and_cover_into_flac`（无扩展名临时文件）、`saf_exported_file_matches_numbered_duplicate_names` 单测；并用本机 `Downloads/STARSET - p a r a d 0 x 1 c.flac` 副本临时探针回读验证标签与封面写入。
- Android runtime 补丁脚本在生成 `BernRuntime.kt` 副本与 cargo wrapper 集成下各运行两次幂等，`bash -n`、Python 语法检查与工作流 YAML 解析通过。
- 双端 `bern check`、Windows release 重构建与真实插件联网下载本轮未重跑。

## 3. CI 与发行产物

- 推送 tag `v0.4.2-alpha.3` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `Sulafat-0.4.2-alpha.3-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- `FEAT-048` 未用真实插件联网下载 MP3/M4A/FLAC 复测标签与播放器识别，未在 Android 真机确认标签/封面显示；旧文件不会自动补标签，需要重新下载。
- `FIX-068` 的目录导出与 Android runtime 补丁未实际构建 APK、未在 Android 真机验证；本地构建需使用仓库 cargo shim（`scripts/linux-cargo-wrapper.sh`）才能应用补丁。
- 本次发布为版本/文档与发布说明更新，未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
