# Sulafat / 天琴 0.4.1-alpha.7 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.7`
- 应用版本：`0.4.1-alpha.7`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-29（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.7 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.7>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)（旧版逐版 BETA-RELEASE 归档已清理）

## 1. 本轮变更（自 v0.4.1-alpha.6 起，更改 ID）

### 新增功能

- `[FEAT-035]` 设置新增「网络」分区：设置总览新增「网络」卡片（副标题仅「代理」），新建二级网络页承载「代理与 Fake-IP」说明与开关，并将「允许 Fake-IP」从存储页迁入。
- `[FEAT-036]` 扫描曲库按文件大小 + SHA-256 检测同内容重复歌曲：默认保留文件名最干净的一首，设置→存储列出重复组，可「保留重复项」或带确认「移入回收站」（Windows `SHFileOperationW` 回收站、Linux/Unix XDG Trash；Android 仅检测/保留）。

### 修复问题

- `[FIX-049]` Android `host.http` 全部失败、插件会话/搜索显示“上游请求失败” → Android 系统根证书按 PEM 解码为 DER 并加载，Linux CA bundle 复用同一解析器。
- `[FIX-050]` 在线播放中途 CDN TCP 重置导致整曲播放失败 → `stream_online_media` 保留已写前缀并按 `Range` 续传（校验 206 与 `Content-Range` 起始偏移，最多 3 次），`stream_online_to_file` 传输错误最多重跑 3 次。
- `[FIX-051]` Linux 默认曲库目录硬编码 `$HOME/Music`，本地化目录/Flatpak 下扫描不到音乐 → 按 `XDG_MUSIC_DIR` → `user-dirs.dirs` → `$HOME/Music` 解析，优先已存在目录。
- `[FIX-052]` Flatpak 默认 `command`/桌面 `Exec` 指向 CLI、托盘缺 D-Bus 权限 → `/app/bin/sulafat` 链接 GUI，保留 `/app/bin/lilt` CLI，补充 StatusNotifierWatcher/StatusNotifierItem 权限。
- `[FIX-053]` Flatpak 使用已 EOL 的 GNOME 48 runtime → 清单与 CI 升级到 GNOME Platform/SDK 50。
- `[FIX-054]` Linux Flatpak 浏览界面多次 SIGSEGV（Bern GTK `LazyGrid`/`LazyRow` 延迟销毁队列残留子控件导致悬空 parent 指针 UAF）→ 仓库 vendoring 修补版 `lilt/vendor/bern-gtk`，`dispose()` 清理残留子控件，新增回归测试，由 `scripts/linux-cargo-wrapper.sh` 注入 `[patch.crates-io]`。
- `[FIX-055]` 本地缺失封面/歌词在线补全被前 10 条翻唱/Live 结果阻塞 → 依次尝试标题+歌手、标题+歌手+专辑、标题+专辑、纯标题查询，分页收集最多 90 条候选后统一严格匹配（精确标题、歌手、时长差 ≤10 秒、专辑一致加分）。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **163 passed / 4 ignored**（audio 5、backend 92、core 4、domain 5、lua 57 + 2 ignored + 2 live ignored）。
- `cargo deny --offline check` → `advisories ok, bans ok, licenses ok, sources ok`（`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0）。
- Android `cargo check --locked --offline --target aarch64-linux-android`（FIX-049/050 轮）与双端 `bern check`（49 components / 3 windows，FIX-051..054 轮）通过，本轮发布前未重跑。
- Windows release 重构建 + 隔离实例真实 `sulafat.netease` 插件实测：本地《晴天》在线补全封面与歌词成功（FIX-055）。

## 3. CI 与发行产物

- 推送 tag `v0.4.1-alpha.7` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- UI 新增控件中网络分区已由用户确认预览并实拍验证，重复歌曲面板**待用户预览确认**；未点击 UI 确认弹窗按钮，未在 Linux 实机验证 XDG Trash / Flatpak 桌面启动与托盘，未在 Android 真机验证 PEM 根证书、在线请求恢复与 SAF 去重流程。
- Linux GTK 回归测试需 GTK display/Xvfb 未在本机运行，**未在 Linux/Flatpak 实机构建复现验证**；Flatpak 入口/托盘/GNOME 50 修复仅 YAML 校验，需 CI 构建验证。
- 在线播放 Range 续传未复现 10054 断流本身，也未在原生播放中注入断流验证续传恢复。
- 本地缺失封面/歌词在线补全仅在播放该本地曲目时触发后台匹配（未做全库批量预取），匹配规则仍为启发式；未做 Android/Linux 与 `sulafat.bilibili` 实机回归。
- 本次发布为版本/文档更新，未重跑本地打包与完整原生界面/真机测试；产物由 GitHub Actions 构建。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
