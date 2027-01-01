# Sulafat / 天琴 0.4.2-beta3 — 多平台原生测试版验证记录

- 发行标签：`v0.4.2-beta3`
- 应用版本：`0.4.2-beta3`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.4
- 发布：2027-01-01（Asia/Shanghai），GitHub Release “Sulafat 0.4.2-beta3 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.2-beta3>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)

## 1. 本轮变更（自 v0.4.2-beta2 起，更改 ID）

### 新增功能

- `[FEAT-057]` 本地曲目新增“在资源管理器中打开”与“删除此文件”：新增协议命令 `reveal_track_file` 与 `delete_track_file`，删除复用 `trash::move_to_trash` 移入系统回收站，并同步清理曲库、打开列表、播放队列、本地喜欢/喜欢时间/在线映射、歌词缓存，保存状态与队列；曲目右键菜单与行“更多操作”菜单新增两项，删除前弹出原生确认框（在线曲目禁用），非本地文件或缺失文件返回错误。
- `[FEAT-058]` 统一三端曲库分类目录：桌面扫描时在曲库根目录创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`；本地下载写入 `Sulafat Download/`，下载歌词与本地曲目在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过、临时文件原子替换），桌面日志导出移入曲库根 `Logs/`；旧 `Sulafat Downloads/` 在扫描时安全合并（`.lrc` 去 `Lyrics/`、其余去 `Sulafat Download/`，同内容去重、不同内容编号 `(2)`、不覆盖，旧目录清空后移除）；桌面与 Android SAF 扫描都能从 `Lyrics/` 按音频 stem、去编号 stem、元数据 `歌手 - 歌名` 关联同名 LRC。
- `[FEAT-059]` 正在播放页空歌词区按真实状态显示：`Snapshot` 新增 `lyrics_lookup_busy`/`lyrics_instrumental`，本地在线补全与在线曲目歌词获取分别显示“正在查找歌词”“纯音乐 / 请欣赏~”“未找到歌词 + 具体 `lyric_note`”；`interpret_online_lyrics` 识别插件 `lyrics` 候选的 `pureMusic` 标记并作为明确结果缓存，`OnlineLyric` 新增 `instrumental`，`sulafat.netease`（`pureMusic`/`nolyric`，含回退）与 `sulafat.bilibili`（LRCLIB 仅命中 instrumental 时）返回 `{ pureMusic = true }`。

### 修复问题

- `[FIX-076]` 本地曲目缺歌词时只选第一个启用网关且不用已有 `local_online_links`，已有原词但缺翻译时也不补翻译，下载歌词只写原文 → 本地媒体补全优先使用映射插件与 `remote_id` 直接取歌词，缺失或失败后按启用顺序回退其余网关；本地已有原词、存在有效映射但缺翻译时以“需要翻译”模式查找，只接受含翻译的结果并按时间戳 ≤1s 合并到原词（不覆盖已有翻译、原文和来源；缓存命中也在进入播放页时合并）；下载歌曲的 LRC 在网关返回 `translation` 时合并为原词+翻译同时间戳的标准 LRC，SAF 导出同样带翻译。
- `[FIX-077]` 收藏同步只取当前 `account_gateway`，若选中视频平台且声明 `favorites-as-playlists` 则普通音乐源收藏同步被跳过，旧视频平台收藏仍可能留在“我喜欢”；Android 真机安装的 `sulafat.bilibili` 为 v0.1.0，能力列表没有 `favorites-as-playlists`，`online_favorites` 中存在 885 条哔哩哔哩记录 → `favorite_gateways` 改为遍历所有启用且声明普通 `favorites` 的网关，并显式排除 `favorites-as-playlists`；旧记录由 `prune_online_favorites_sources` 清理。
- `[FIX-078]` 将默认打开方式设为 Sulafat 后，资源管理器仍显示关联应用图标而非媒体缩略图；本应用 ProgID `dev.lilt.player.file` 没有缩略图 ShellEx → Windows 上首次初始化时为该 ProgID 注册系统媒体缩略图处理器与 `PerceivedType=audio`，只写 HKCU 当前用户本应用键、不改默认关联；缺失时发送 `SHChangeNotify(SHCNE_ASSOCCHANGED)`。
- `[FIX-079]` Sulafat Windows 发生 APPCRASH：`lilt.exe` 访问冲突 `0xc0000005`，符号化命中 Bern 生成的 `DecodePool::ReleaseSlotLocked`（批量生成封面缩略图时），遍历 `std::deque` 等待者保存的迭代器 `best` 在 `waiters.erase(it)` 删除中间 stale waiter 后失效（释放后使用）→ 改为用 `hasBest`/`best` 索引遍历与删除，不再跨 `erase` 持有迭代器；补丁加入 `scripts/patch-winui-runtime.py`，构建期由 cargo shim 应用，PCH marker 更新。
- `[FIX-080]` Android 设备升级后同时出现 `Sulafat Download`（beta2 新下载）与 `Sulafat Downloads`（旧目录名遗留）→ `scripts/patch-android-runtime.py` 的 `exportPath` 补丁新增 legacy 合并：导出 `Sulafat Download` 时把旧 `Sulafat Downloads` 内文件用 `moveDocument` 移入新目录（同名先 `renameDocument` 编号、不覆盖），旧目录为空后用 `deleteDocument` 移除，失败则保留旧目录不丢文件。
- `[FIX-081]` FIX-079 WinUI 解码池补丁审查加固：`ReleaseSlotLocked` 的等待者遍历改用 shared_ptr 拷贝保活、`cancelled.push_back(std::move(sig))`；`scripts/patch-winui-runtime.py` 改为 fail-closed：锚点出现 0 次或多次都失败，已含 marker 时必须完整匹配预期函数体否则失败且不写入，PCH marker 更新为 `-lilt-decodepool-shared-owner`。
- `[FIX-082]` `artifacts/` 混入测试/验证截图 → 删除已提交的 `artifacts/lyrics-status-20270101/`、`artifacts/native-now-playing-credits-20270101/`、`artifacts/native-now-playing-rework-20270101/` 与本地忽略的 `artifacts/native-now-playing-20261227/`；保留 README 使用的产品展示图 `artifacts/native-recommendations-20261227/home.png`；新增 `artifacts/README.md` 明确该目录只放产品展示图；更新 AGENTS.md 与 `docs/UI-UX-PLAN.md` 并清理 `.gitignore` 过期规则。

## 2. 自动化与本地验证

- 本版发布准备（2027-01-01）重跑：`cargo fmt --all --check` 通过；`cargo clippy --locked --offline --workspace -- -D warnings` 通过；离线 `cargo test --locked --offline --workspace` → **204 passed / 4 ignored**（audio 7、backend 131、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）；`cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`；`git diff --check` 通过。
- 功能轮次记录：FEAT-058/059 与 FIX-080/081 期间通过 `bern check --target windows`/`--target android`（56 components / 3 windows）、Android 目标 `cargo check`、`bern build --target windows --release` 与隔离实例原生实测（见各条记录）；FEAT-057 在 Windows release 隔离实例实测 `reveal_track_file`、`delete_track_file`（测试副本 `2184.flac` 移入回收站）；FIX-079/081 经补丁正例/负例/幂等测试与 Windows release 构建重建 PCH 验证；FIX-082 仅文件与文档整理，未改代码。
- 本次发布准备仅重跑上述 fmt/clippy/test/deny 与文档检查，**未重跑** `bern check`、Windows release 构建、本地打包与原生/真机测试；产物由 GitHub Actions 在 tag 推送后构建。

## 3. CI 与发行产物

- tag `v0.4.2-beta3` 推送后由 `.github/workflows/multiplatform-beta.yml` 触发全平台构建、打包并创建/更新 GitHub prerelease；当前构建状态待 CI 完成后更新。
- 预期资产：Windows x64 `Sulafat-0.4.2-beta3-windows-x64-setup.exe`（推荐）/ `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。
- Android：`0.4.2-beta3` 的 `versionCode` 为 402203（高于 `0.4.2-beta2` 的 402202）；CI 在 `bern package` 后执行 `scripts/patch-android-version.py --check` 并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`。

## 4. 已知限制 / 未验证

- `FEAT-058`/`FEAT-059`：桌面目录迁移、`Lyrics/` 扫描关联与 3 种空歌词状态仅在短路径隔离实例原生实测（用户退出本机应用后进行，验证截图仅本地保留）；`Local Music` 新增曲目、日志导出到 `Logs/` 与真实用户曲库迁移未单独实测，真实在线纯音乐源（网易云/哔哩哔哩）未实测（用 local fixture 插件返回 `pureMusic`）；未在 Linux 实测。`../sulafat-plugins` 的 `pureMusic` 改动已提交（c8ed3e8），但用户已安装的插件副本（`%LOCALAPPDATA%\Lilt\plugins`）未更新，需更新插件后真实在线源才会返回纯音乐状态。
- `FIX-076`/`FIX-077`：Windows 隔离实例用真实 `sulafat.netease` 插件验证了歌词/翻译补全（带映射曲目约 2 秒取得原词+翻译；内嵌仅原词的 67 行英文曲目约 8 秒补出翻译与封面），**未用真实 B 站账号验证**，Android 新 APK 未构建/未真机安装；收藏同步过滤仅单测与桌面/真机状态核对，**Android 真机仍需升级 `sulafat.bilibili` 到 v0.1.1 并安装新 APK 后复验**。
- `FIX-078`：ShellEx 缩略图只让大/中图标等视图生效；**Windows 11 资源管理器“详细信息”视图不显示缩略图（系统限制，实测仍显示关联应用图标）**，未实现自定义图标处理器，未在用户真实资源管理器视图切换验证。
- `FIX-079`/`FIX-081`：**未做旧版并发压力复现与长期稳定性测试**；解码池补丁依赖构建期生成运行时补丁，Android 旧目录合并（`FIX-080`）只做补丁脚本全新/旧文件两条路径模拟与 Gradle `:app:compileDebugKotlin` 编译，**未构建/安装新 APK，用户已取消设备端手动合并，手机文件未改动**，需安装含该运行时补丁的新 APK 后由应用自动迁移。
- `FEAT-057`：菜单与确认框预览已生成，**UI 变更待用户确认**；未在 Android/Linux 实测，未在真实用户曲库执行删除。
- 本次发布准备未重跑本地打包、`bern check` 与完整原生界面/真机测试；产物由 GitHub Actions 构建。Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 beta 测试版。
