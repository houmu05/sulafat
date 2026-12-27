# Sulafat / 天琴 0.4.1-alpha.3 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.3`
- 应用版本：`0.4.1-alpha.3`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-27（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.3 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.3>
- 上一份验收记录：[BETA-RELEASE-0.4.1-alpha.2.md](BETA-RELEASE-0.4.1-alpha.2.md)

## 1. 本轮变更（更改 ID）

### 新增功能

- 无新增（本版为 `[FIX-017]` 与 `[FIX-018]` 的发布准备与验证归档）。

### 修复问题

- `[FIX-017]` **网易云新版富文本 JSON 歌词行原样显示**：`/api/song/lyric/v1` 的 `lrc.lyric` 混入 `{"c":[{"tx":"作词: "},{"tx":"ariiol","li":"...","or":"..."}]}` 这类富文本行时，后端把它当普通歌词显示。`lilt-backend/src/lib.rs` 的 `parse_online_lyrics` 新增 `parse_rich_lyric_line` 预处理：识别 `{"c":[{"tx":...}]}` 行并拼接全部 `tx` 文本（丢弃 `li`/`or`），无时间戳时进入纯文本回退并保留后续普通歌词；行内带 `t` 毫秒时间戳时按 `[mm:ss.mmm]` 还原为时间轴行。修复在解析层完成，覆盖 `sulafat.netease`、`lazer.netease` 等所有经 `parse_online_lyrics_value` 读取 `lrc`/`wordByWord` 的插件，无需修改插件。
- `[FIX-018]` **黑胶 VIP（`vipType = 110`）被误判为免费账号导致无损下载降为 192 kbps MP3**（外部插件仓库 `sulafat-plugins` 与本机已安装的 `sulafat.netease`，不随本应用发行包分发）：插件 `M.membership` 增加 `vipType == 110 → vip`，并按 `SPlayer-Dev/ncm-api-rs` 的 `vip_info_v2`（`/api/music-vip-membership/client/vip/info`）按到期时间判定有效 `redplus → SVIP`、`associator/musicPackage → VIP`，失败回退 `vipType`。验证见 `TODO.md` 与 `AGENTS.md` 顶部记录。

## 2. 自动化与本地验证

- `cargo fmt -p lilt-backend --check` 通过（工作区另有一个未跟踪的 `lua` 探针文件，已排除在检查外）。
- `cargo test --locked --offline --workspace` → **100 passed / 2 ignored**（backend 39、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 3、audio 3；protocol 0）。
- `bern check --target windows` → **42 components / 1 window**。
- `bern build --target windows --release` 通过。
- 短 Windows `TEMP`（如 `C:\Users\houmu\s3`）且本机无运行中 Sulafat 实例时，`pwsh -File scripts/build-windows-beta.ps1 -Version 0.4.1-alpha.3` 本地打包与隔离冒烟通过：`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=115412 bytes`；生成 ZIP `7,058,357 bytes`，SHA-256 `49097221058d28e753ef871c0807abcee2acb301046d5fc5491a0886808000e1`（`artifacts/release/` 暂存，未入库）。

## 3. CI 与发行产物

- 已推送 tag `v0.4.1-alpha.3`（提交 `faadb69`）触发「Multi-platform beta packages」工作流，CI run **52074509809**（<https://github.com/houmu05/sulafat/actions/runs/52074509809>，结果待 CI 完成）。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- **富文本歌词解析未联网原生复核**：`[FIX-017]` 通过单测覆盖富文本 JSON 行、后续普通歌词与带 `t` 时间戳的还原，但未重拉 `.conf - ariiol` 等曲目在应用界面中实拍确认。
- **VIP 无损下载未在应用内复测**：`[FIX-018]` 只有插件层联网探针与离线单测，未在播放页/下载按钮上重新点击并检查文件属性；需重载插件或重启应用才生效。
- **Android / Linux 真机未验证**：仅由 CI 构建各平台产物与做二进制冒烟。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
