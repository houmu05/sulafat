# Sulafat / 天琴 0.3.4-rc1 — 多平台原生测试版验证记录

- 发行标签：`v0.3.4-rc1`
- 应用版本：`0.3.4`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-26（Asia/Shanghai），GitHub Release “Sulafat 0.3.4-rc1 (multi-platform beta)”（prerelease）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.3.4-rc1>
- 上一份验收记录：[BETA-RELEASE-0.3.2-beta.2.md](BETA-RELEASE-0.3.2-beta.2.md)

## 1. 本轮变更（更改 ID）

### 新增功能

- `[FEAT-001]` **Lua 插件卸载**：设置 → Lua 插件卡片新增 `plugin_uninstall` 按钮与确认 Alert；协议命令 `uninstall_plugin(id)`；后端删除插件目录与 `plugin_data/<id>`、清理 `disabled_plugins` / `plugin_network_grants`、重扫插件并刷新商店行，`Snapshot.plugin_note` 显示结果。
- `[FEAT-002]` **导出错误日志**：设置 → 关于新增 `about_export_log`，写入 `data_dir/logs/sulafat-diagnostic-<unix>.log`；内容含版本、平台、曲库/队列/插件/播放/存储摘要与插件日志尾部，自动脱敏 Cookie/Token/Authorization/MUSIC_U/CSRF、URL、账号与个人路径。
- `[FEAT-003]` **音乐库专辑/艺术家分页**：每页 30 张卡片，新增 `lib_albums_prev/next`、`lib_artists_prev/next`。
- `[FEAT-004]` **「此刻的色调」迁入外观偏好**：从设置总览移除 hero 卡片，放入设置 → 外观子页顶部。
- `[FEAT-005]` **两级持久化封面缩略图与有界调度**：后台 2 个解码 Worker 生成 `covers/thumbs/384/<hash>.png`（列表）与 `covers/thumbs/768/<hash>.png`（详情/正在播放）；仅按页调度，当前页优先级 0、相邻页优先级 1，切页取消非当前/相邻任务，按 `hash@side` 去重，原图不再进入列表 UI。

### 修复问题

- `[FIX-001]` **曲库默认排序**：默认 `SortKey::Title`；字母（含拼音）在前、数字/符号开头次之、未知项置后；歌名/歌手/队列/专辑/艺术家排序统一应用。
- `[FIX-002]` **大队列内存暴涨/卡死**：根因为队列抽屉一次性创建 3000+ 原生控件；队列面板与 compact 底部抽屉改为每页 50 首分页（`queue_previous_page` / `queue_next_page` / `reorder_queue_page`）。隔离实测 1584 首队列打开私有内存约 664 MB → 108 MB，挂载控件 3206 → 140。
- `[FIX-003]` / `[FIX-008]` **同一专辑被拆成多张**：正辑/OST/合辑按专辑标题归并；单曲与未知专辑按 `album_artist`、全部封面 hash 集合、歌手 token 与紧凑歌手名相似匹配，并用多命中合并避免桥接失败。真实曲库实测专辑 1305 → 1043，剩余同名仅未知专辑与 3 组独立单曲（Alone / 不负韶光 / 囚笼）。
- `[FIX-004]` / `[FIX-006]` / `[FIX-007]` **专辑页卡顿、内存暴涨与缩略图模糊**：列表加载 384px、详情/正在播放加载 768px 持久化缩略图，2 个有界解码 Worker，按当前/相邻页调度并取消过期任务，同封面请求去重；修复 160px 缩略图在 150% DPI 卡片上放大模糊。隔离实测专辑页私有内存约 96–120 MB（修复前 60 张原图解码约 2 GB 卡死）。
- `[FIX-005]` **专辑/艺术家翻页无效**：`current_page_count` / `show_current_page` 按当前页类型计算总页数并重建视图。

### 文档约定

- `AGENTS.md` §0 新增**每轮更新记录与更改 ID 约定**：每轮必须列出 `[FIX-NNN]` 与 `[FEAT-NNN]`，编号全局递增不复用。

## 2. 自动化与构建

- 本地：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **92 passed / 2 ignored**（backend 32、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 2、audio 3）；`bern check --target windows` 与 `--target android` 均 **31 components / 1 window**；`bern build --target windows --release` 通过。
- 原生隔离实例（Windows）：1584 首曲库元数据扫描约 2 秒；专辑页 30 张封面全部加载，分页/合并/插件卸载/导出日志/外观页布局均已实拍或控件实测；截图见 `artifacts/native-perf-20261226/`。
- 本机安装版已更新并启动复核：真实曲库 1584 首、默认排序 `Title`、专辑 1043 张 / 35 页，启动后私有内存约 87–96 MB。
- CI「Multi-platform beta packages」run **51906148680**（tag `v0.3.4-rc1`，提交 `720dfa4`）**success**：prepare、windows-x64、linux x86_64/arm64、android、release 全部成功；含 Rust 单测、`bern check`、三平台打包、Windows staged CLI `--help` 冒烟与 Android release 签名校验。
- GitHub Release 已发布（prerelease）：<https://github.com/houmu05/sulafat/releases/tag/v0.3.4-rc1>，2026-12-26T06:11:01Z。

## 3. 发行产物（19 个资产）

| 文件 | 大小（字节） |
| --- | --- |
| Sulafat-0.3.4-rc1-windows-x64-setup.exe | 4,984,832 |
| Sulafat-0.3.4-rc1-windows-x64.zip | 6,546,033 |
| Sulafat-0.3.4-rc1-android-arm64.apk | 10,852,393 |
| Sulafat-0.3.4-rc1-linux-x86_64.deb / .flatpak / .tar.gz | 5,112,618 / 4,546,320 / 6,344,497 |
| Sulafat-0.3.4-rc1-linux-arm64.deb / .flatpak / .tar.gz | 4,821,066 / 4,026,176 / 5,948,287 |

每个文件另附 `.sha256`，另有汇总 `SHA256SUMS.txt`（925 字节）。

## 4. 已知限制 / 未验证

- **外观 DPI 缩放**：Bern 0.7.1 无运行时 UI 缩放/字号缩放 API；系统 DPI 已由 Windows PerMonitorV2 与 Android density 自动跟随，本轮未添加应用内手动 DPI 缩放。
- **播放引擎**：仍为 Symphonia 解码 + rubato 重采样 + cpal 输出的本机 Rust 引擎；在线曲目由 Lua 插件解析后缓存到 `streams/` 并走同一引擎播放，未更换。
- **Android 端**：本轮改动仅通过 `bern check --target android`，未做真机/模拟器安装与竖屏实拍。
- **Linux 端**：本轮未在本地 Linux 环境运行，仅由 CI 构建与检查。
- **缩略图缓存磁盘占用**：384px PNG 缩略图按页按需生成并持久化在 `covers/thumbs/`，可安全清理后按需重建。
- Windows `setup.exe` 未做代码签名，SmartScreen 可能提示；本版为预发布测试版。
