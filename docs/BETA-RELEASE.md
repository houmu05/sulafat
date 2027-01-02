# Sulafat / 天琴 0.4.3-alpha.2 — 多平台原生测试版验证记录

- 发行标签：`v0.4.3-alpha.2`
- 应用版本：`0.4.3-alpha.2`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.4
- 发布：2027-01-02（Asia/Shanghai），GitHub Release “Sulafat 0.4.3-alpha.2 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.3-alpha.2>
- 版本规则：按 `AGENTS.md` §0 的「新功能 → alpha、修 bug → beta」规则，仍处于 `0.4.3` 新功能周期；自上版 `v0.4.3-alpha.1` 后又新增缩略图内存层/容量设置与缓存元数据索引，因此递增为 `0.4.3-alpha.2`。
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.3-alpha.1 起，更改 ID）

### 新增功能

- `[FEAT-068]` 缩略图新增 16 MiB 内存 LRU（低水位 8 MiB），编码后的 PNG 经 `lilt-thumb:` served URL 直接交给界面解码，首次读盘后命中内存；缩略图磁盘淘汰时同步移除对应内存条目。
- `[FEAT-069]` 设置→存储新增单一「封面缩略图缓存」上限选项（32/64/128/256 MB，默认 64 MB），持久化到 `state.json`，切换后后台按新容量清理；`LILT_THUMB_CACHE_LIMIT_MB` 仍可覆盖。
- `[FEAT-070]` 封面与在线缓存新增 `covers/cover-index.json` 元数据索引：记录 key、相对路径、大小、最后访问 Unix 秒与清理状态（`present`/`evicted`），淘汰在线原图时同步移除派生缩略图与内存项。

### 修复问题

- `[FIX-109]` 生成的 384/768 封面缩略图只增不减 → 默认 64 MiB 总上限（`LILT_THUMB_CACHE_LIMIT_MB` 可覆盖），按最近使用时间淘汰最旧文件，通过 `lilt-thumb:` served URL 与调度访问刷新 LRU 时间，并始终保留最新文件。
- `[FIX-110]` 缩略图清理触发/目标与约定不符、解码 worker 固定 2 个 → 改为容量 3/4 触发（默认 48 MiB）、清理到 5/8（默认 40 MiB），随容量等比缩放；解码 worker 按 `available_parallelism()` 取 2～4 个。
- `[FIX-111]` 本地红心在在线已喜欢/已收藏时重复写入（网易云重复 `like=true` 刷新“最近喜欢”排序、B 站重复加入默认收藏夹） → 宿主本地已有在线喜欢记录时直接建立关联并沿用原收藏时间；状态未知时先调用可选插件操作 `favoriteState`，已匹配则只补关联/清理镜像，查询失败不猜测、不写在线，旧插件回退原行为；插件 `setFavorite` 也改为幂等，插件版本升至网易云 0.2.3、B 站 0.1.3。
- `[FIX-112]` `covers/` 与 `lyrics/online_local_*.json` 留在数据目录被 MIUI 备份打包 → 全部迁至平台缓存目录（`LILT_DATA_DIR` 隔离实例落 `data/cache`），启动时清理旧 `<data>/streams`、`spool`、`covers`、`lyrics`；旧缓存均为可再生成数据。
- `[FIX-113]` 内嵌封面失去引用后从不清理 → 扫描结果新增完整成功状态（`WalkDir`/元数据错误、worker 异常、空目录/根缺失、SAF 失败均不完整），仅完整且非空扫描后按 `covers/cover-orphans.json` 首次发现账本保留 7 天再回收无前缀 16/64 位 hex 孤儿封面；同图多曲共享只在最后无引用时删除，在线前缀与非 hex 文件不触碰。
- `[FIX-114]` 在线原图只增不减且缺失后无法重新下载 → 新增独立在线原图预算（默认 128 MiB、96 MiB 触发、80 MiB 目标），按最后访问时间淘汰，当前播放/在线专辑详情/艺术家页封面与头像受保护；失效内存引用统一清理，缺失后按 60 秒冷却重新下载，离线时静默降级为无封面。
- `[FIX-115]` 封面缓存键依赖跨工具链不稳定的 64 位 `DefaultHasher`，损坏缓存被永久复用，旧 16 位键缓存无清理 → 内嵌封面与在线封面/歌词/头像/专辑键全部改用 SHA-256（64 位 hex），已存在缓存校验大小与完整字节、不一致时原子重写，启动时清理旧 16 位 hex 在线封面与 `online_local_<16hex>.json` 歌词缓存。

## 2. 自动化与本地验证

- 本轮功能提交（2027-01-02）后重跑并通过：`cargo fmt --all --check`；`cargo clippy --locked --offline --workspace -- -D warnings`；离线 `cargo test --locked --offline --workspace` → **301 passed / 6 ignored**（audio 7、backend 213 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（仅上游依赖 `duplicate` 告警）。
- 功能轮次验证范围：`FEAT-068`/`FEAT-069`/`FIX-109`/`FIX-110` 与 `FIX-112` 仅单测与静态检查；`FIX-111` 单测覆盖已喜欢/已取消跳过写入、状态不同仍写入、旧插件回退、状态查询失败 fail-closed 与时间沿用，临时加载真实插件验证 `favoriteState` 声明与未登录返回 401；`FIX-113`–`FIX-115`/`FEAT-070` 单测覆盖扫描完整态、孤儿账本、在线 LRU/protected/派生缩略图清理、索引持久化、SHA-256 键稳定、损坏重建与旧键清理。
- 本次发布准备仅改版本号、CI 默认值/发布说明、本地打包默认值、`docs/BETA-RELEASE.md`、`AGENTS.md`、`TODO.md`；**未重跑**本地 Windows release 打包、`bern check`、Android Rust check、原生窗口点击与 Android/Linux 真机测试；产物由 GitHub Actions 在 tag 推送后构建。

## 3. CI 与发行产物

- tag `v0.4.3-alpha.2` 推送后由 `.github/workflows/multiplatform-beta.yml` 触发全平台构建、打包并创建/更新 GitHub prerelease；当前构建状态待 CI 完成后更新。
- 预期资产：Windows x64 `Sulafat-0.4.3-alpha.2-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。
- Android：`0.4.3-alpha.2` 的 `versionCode` 为 403102（高于 `v0.4.3-alpha.1` 的 403101，同签名可覆盖升级）；CI 在 `bern package` 后执行 `scripts/patch-android-version.py --check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。

## 4. 已知限制 / 未验证

- `FEAT-068`/`FEAT-069`/`FIX-109`/`FIX-110`：仅单测、双端 Bern 检查（历史轮次）与静态检查，**未构建/启动原生应用，未在 WinUI/Linux/Android 真机验证 served 图片显示、内存/磁盘淘汰与设置切换**；缩略图缓存设置 UI 预览为静态模拟渲染图（历史记录）。
- `FIX-112`：仅单测与静态检查，**未在 Android 真机验证 cacheDir 写入、系统清缓存后的重扫/重拉与备份排除**。
- `FIX-111`：**未用真实账号联网验证喜欢/取消写入与排序**；已实现 `favoriteState` 的两个外部插件位于独立仓库 `houmu05/sulafat-plugins`，用户已安装副本需更新插件后才生效。
- `FEAT-070`/`FIX-113`–`FIX-115`：仅单测与静态检查，**未在原生应用或 Android/Linux 真机验证扫描完整态、7 天孤儿账本、真实在线封面下载/重拉、离线降级、旧键清理与异步 UI 读取**；在线原图 LRU 默认预算 128 MiB 为内部设定（`LILT_ONLINE_COVER_CACHE_LIMIT_MB` 可覆盖），未新增设置项。
- 通用限制：Windows `setup.exe` 未代码签名（SmartScreen 可能提示）；Android 使用 release 签名时同签名可直接覆盖升级，切换签名前需卸载；CI 尚未完成前，本文件不宣告发行产物可用。
