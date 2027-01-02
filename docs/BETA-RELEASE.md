# Sulafat / 天琴 0.4.3-alpha.1 — 多平台原生测试版验证记录

- 发行标签：`v0.4.3-alpha.1`
- 应用版本：`0.4.3-alpha.1`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.4
- 发布：2027-01-02（Asia/Shanghai），GitHub Release “Sulafat 0.4.3-alpha.1 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.3-alpha.1>
- 版本规则：按 `AGENTS.md` §0 的「新功能 → alpha、修 bug → beta」规则，本版是自 `v0.4.2-beta3` 起的新功能周期，版本号第三段 +1，使用 `0.4.3-alpha.1`。
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.2-beta3 起，更改 ID）

### 新增功能

- `[FEAT-061]` 在线艺术家页的专辑卡片与在线专辑详情补充封面下载、缓存与显示；封面仅接受 https 地址，后台下载完成后回填快照。
- `[FEAT-062]` 新增独立更新模块与设置→更新页：应用与 Lua 插件分别保存自动检查/自动更新策略（自动检查默认开且 24 小时最多一次，自动下载/自动更新默认关），Windows 可后台下载、校验 SHA-256 并在确认后启动安装包；Android/Linux 只跳转官方更新渠道。
- `[FEAT-063]` Lua 插件改为 `versions/<version>/` + `current`/`previous` 指针的原子切换，首次更新迁移旧扁平目录，加载失败自动回滚；插件商店、版本检查与自动更新复用同一版本比较。
- `[FEAT-064]` Android 按编译期发行渠道（Google Play / 第三方商店 / Direct APK）跳转对应官方更新入口，不自动下载 APK、不申请 `REQUEST_INSTALL_PACKAGES`、不做 OEM 安装器适配。
- `[FEAT-065]` 宿主新增按 `plugin_id` 的请求并发上限与令牌桶限流（默认并发 4、容量 16、平均 8 次/秒、单次等待上限 2000ms），接入 HTTP、在线流式播放与下载，并导出限流指标与 `[host_rate_limit]` 诊断日志。
- `[FEAT-066]` 在线搜索改为每个网关完成即回传 `SearchGateway`，后端按网关顺序累积并扁平化，终态发送 `SearchFinished`；慢源不再阻塞已返回结果，部分来源失败保留已显示内容。
- `[FEAT-067]` 歌单页远程歌单按平台来源收起/展开，折叠状态按来源保存并跨刷新、同步、重启保留；桌面显示「收起/展开」+箭头，compact 仅箭头并保留完整无障碍标签，Windows/Linux/Android 共用。

### 修复问题

- `[FIX-091]` 远程歌单点选/播放时整单进入播放队列并使用远程队列项，上一首/下一首、自动续播与重启恢复均在歌单内工作。
- `[FIX-092]` Android 首页标题被 `BernAdaptive` 挤成竖排 → 紧凑端改用固定宽度图标按钮，真机截图确认标题横排。
- `[FIX-093]` 合作艺人整串不可分且单艺人页漏掉合作曲 → 按显式分隔符与受控空格规则拆为逐名可点链接，单艺人页改用名称匹配并包含合作曲。
- `[FIX-094]` 插件商店对预发布版本比较错误 → 使用数值化 SemVer 预发布比较，区分可更新、已是最新、本地高于仓库与无法比较。
- `[FIX-095]` 自动检查失败重启后误报“已是最新版本” → 仅在存在成功版本记录时显示该状态。
- `[FIX-096]` 关于页移除与设置→更新重复的更新按钮和状态行。
- `[FIX-097]` 本地曲目补全按未满足的封面/歌词/翻译需求逐个网关继续，后续网关不再重复请求已完成项，并避免因缺少 `lyrics` 能力排除可提供封面的源。
- `[FIX-098]` 艺术家查询中歌曲分页失败不再跳过同一网关的专辑查询。
- `[FIX-099]` 艺术家/在线专辑查询失败后可显式重新打开重试，普通重建不自动重试。
- `[FIX-100]` 在线搜索与在线播放拆分为独立状态字段，互不覆盖；搜索页/账户页与诊断分别显示。
- `[FIX-101]` 在线查找/播放 worker panic、线程启动失败、插件重载或关闭 Lua 时统一回传失败终态并清理忙碌/“正在查找歌词”状态。
- `[FIX-102]` 多个插件 runtime 共享同一目录的 `storage.json` 并发锁与重读合并，避免丢失更新、临时文件冲突与令牌不可见；损坏文件不覆盖。
- `[FIX-103]` 在线搜索/艺术家/本地补全/在线专辑查询支持取消与 `FlightQueue` 单 runner，新请求替换旧任务后旧 worker 不再继续翻页、重试或下载封面。
- `[FIX-104]` 在线播放就绪后的封面/歌词获取检查取消，切歌后旧任务不再请求或写入封面/歌词。
- `[FIX-105]` 搜索入口对 405/406/429/-460/5xx/超时等瞬时错误自动退避重试，业务错误不重试。
- `[FIX-106]` 在线专辑先返回曲目，封面由后台独立下载并回填；封面慢或失败不影响曲目展示。
- `[FIX-107]` 搜索结果按同插件 `remote_id` 去重并提示相似版本组，跨来源与不同录音版本全部保留；在线行显示“同曲 · N 个版本”提示。
- `[FIX-108]` 在线专辑与本地补全改为「标题 + 艺术家」优先的查询顺序，保持单任务内网关串行；记录真实插件采样结果。

## 2. 自动化与本地验证

- 本版发布准备（2027-01-02）重跑并通过：`cargo fmt --all --check`；`cargo clippy --locked --offline --workspace -- -D warnings`；离线 `cargo test --locked --offline --workspace` → **265 passed / 6 ignored**（audio 7、backend 177 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（仅上游 `duplicate` 告警）；双端 `bern check --target windows`/`--target android`（56 components / 3 windows）；Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`）。
- 功能轮次记录：`FIX-092` 经 Android 真机重打包安装截图确认；`FEAT-061`/`FIX-091`/`FIX-093` 在隔离 Windows 实例或夹具远端歌单中做过原生验证；`FEAT-062`/`FEAT-063` 在隔离 Windows 实例验证更新检查、版本目录切换与破坏入口后的自动回滚；其余在线查找、限流、取消、搜索去重分组与歌单收起主要依据单测、静态检查与静态模拟预览（详见 `AGENTS.md` 对应条目）。
- 本次发布准备仅改版本号、CI/本地打包默认值、发布说明与文档；**未重跑**本地 Windows release 打包、原生窗口点击、Android 真机/Linux 实测；产物由 GitHub Actions 在 tag 推送后构建。

## 3. CI 与发行产物

- tag `v0.4.3-alpha.1` 推送后由 `.github/workflows/multiplatform-beta.yml` 触发全平台构建、打包并创建/更新 GitHub prerelease；当前构建状态待 CI 完成后更新。
- 预期资产：Windows x64 `Sulafat-0.4.3-alpha.1-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。
- Android：`0.4.3-alpha.1` 的 `versionCode` 为 403101（高于 `0.4.2-beta3` 的 402203）；CI 在 `bern package` 后执行 `scripts/patch-android-version.py --check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。

## 4. 已知限制 / 未验证

- `FEAT-062`/`FEAT-063`/`FEAT-064`：未实际运行下载的 Windows setup 完成安装，未在 Android/Linux 真机验证更新渠道跳转；未实现更新元数据的 Ed25519 签名；Android Developer Verification 与 Play App Signing 尚未注册/配置；插件版本回滚仅在隔离 Windows 实例验证。
- `FEAT-065`/`FEAT-066`、`FIX-102`–`FIX-108`：仅单测、静态检查与静态模拟预览，**未在原生窗口/Android/Linux 实测**；阻塞中的 HTTP 请求无法瞬时中断，仍受平台超时约束；限流拒绝未用真实 HTTP 429 端到端验证；`sulafat.bilibili` 的 `search` 不支持 `types=["albums"]`；本地补全与艺术家/专辑网关保持单任务内串行，未启用有界并发。
- `FEAT-067`：收起/展开只做单测、双端 Bern 检查、Android Rust check 与静态模拟预览，**未在原生窗口点击验证**；预览图位于被忽略的 `vibe_images/`，不进入版本库。
- `FIX-091`：用夹具远端歌单原生验证队列整单入队、切歌与重启恢复，但未验证真实在线音频连续播放/自动续播与缓存；未在 Android/Linux 实测。
- `FEAT-061`/`FIX-093`：在隔离 Windows 实例用真实插件验证，未在 Android/Linux 实测；`FIX-092` 仅用复用旧 Rust 引擎的 Android 新 APK 验证首页标题布局，未跑完整真机 UI 回归。
- `FIX-097`–`FIX-101`：仅单测与静态检查，未做原生点击、线程启动失败注入或在线慢源真机复测。
- 通用限制：Windows `setup.exe` 未代码签名（SmartScreen 可能提示）；Android 使用 release 签名时同签名可直接覆盖升级，切换签名前需卸载；CI 尚未完成前，本文件不宣告发行产物可用。
