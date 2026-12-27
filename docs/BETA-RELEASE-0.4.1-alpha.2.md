# Sulafat / 天琴 0.4.1-alpha.2 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.2`
- 应用版本：`0.4.1-alpha.2`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-27（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.2 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.2>
- 上一份验收记录：[BETA-RELEASE-0.4.1-alpha.md](BETA-RELEASE-0.4.1-alpha.md)

## 1. 本轮变更（更改 ID）

### 新增功能

- `[FEAT-014]` **宽屏正在播放页 `large` 档位**：`[layouts] expanded_below = 1800`，`now_layout` 增加 `Layout(size: large)`（540 封面、50/60 标题、46/64 歌词、27/40 译文、38 行距）；所有既有 `window.expanded` 判断改为 `(window.expanded || window.large)`，避免 large 档位误入紧凑分支。
- `[FEAT-015]` **系统媒体控件 / SMTC / Android MediaSession**：`LiltEngine` 接入 Bern 0.7.1 内置 `bern::now_playing`，同步标题、歌手、专辑、封面（`MediaSource::open` 读取并按 URL 缓存）、时长、进度、播放状态与喜欢到系统 Now Playing；Windows 走 SMTC（Lyricify Fusion 直接读取该通道），Linux 走 MPRIS，Android 走 MediaSession + MediaStyle 通知 + 媒体前台服务 + 音频焦点。Windows 播放中每秒刷新 SMTC 时间轴；`wake()` 消费 `bern::now_playing::take_commands()`，把 Play/Pause/Toggle/Next/Previous/Seek/Like 映射回 Sulafat 后端。

### 修复问题

- `[FIX-014]` **桌面正在播放页与预览图不一致**：`Page::NowPlaying` 在 expanded/medium 下全幅渲染（隐藏侧栏/nav rail，保留队列面板与圆角返回按钮）；按预览构图重排为封面 400、标题 36/44、单行动作、歌词栏 640、歌词统一 34/48、译文 20/30、行距 28、来源随歌词滚动并隐藏滚动条、底幕遮罩 0.82；medium/compact 同步比例，compact 改为 260 封面、28/36 标题、26/36 歌词、16/24 译文；`now_actions` 按 `window.compact || window.medium` 选择堆叠/单行。
- `[FIX-015]` **Android 0.4.1 紧凑布局**：搜索页顶部与在线结果标题在 compact 下纵向堆叠，修复“在线来源”红字竖排与状态文字重叠；播放页 compact 改圆形返回按钮与紧凑封面/歌词字号。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo test --locked --offline --workspace` → **100 passed / 2 ignored**（backend 39、lua 51 + 1 ignored、live_netease 1 ignored、domain 4、core 3、audio 3；protocol 0）。
- `cargo check -p lilt-ui` 通过。
- `cargo check --locked --offline --target aarch64-linux-android -p lilt-core`（NDK clang）通过。
- `bern check --target windows` 与 `--target android` 均 **42 components / 1 window**。
- `bern build --target windows --release` 通过。
- `pwsh -File scripts/build-windows-beta.ps1 -Version 0.4.1-alpha.2` 本地打包与隔离冒烟通过：`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:02; paused=True; resumed=True; lua=已加载 · API v1; screenshot=115404 bytes`；生成本地 ZIP `7,056,647 bytes`，SHA-256 `ad2ca664bb092b7426778a79d21937a4bf1cc28e31eac4f0d1d149821093caaf`（`artifacts/release/` 暂存，未入库）。脚本同步修复冒烟路径/环境变量清除/UTF-8 输出解析（`[FIX-016]`）。
- 新增单测：`parse_duration_seconds` 与 `seek_permille`（系统媒体位置秒 → 后端千分比）。

## 3. 原生实测（Windows 隔离实例）

证据目录：[`artifacts/native-now-playing-20261227/`](../artifacts/native-now-playing-20261227/)；使用短 ASCII 临时目录、隔离 `LILT_DATA_DIR` 与 2 首真实 FLAC 夹具（含同名双语 LRC），不触碰个人曲库。

- 正在播放页深色实拍：`now-playing-expanded-dark.png`（1850×1150，封面/标题/歌词起点约 48.6% 与预览一致、逐词高亮正常）；`now-playing-large-dark.png`（2582×1437，宽屏 large 档位生效）。
- SMTC：系统会话出现 `app=lilt.exe | title=A Like Supreme | artist=SAMURAI | status=Playing | thumb=True`；播放中时间轴从 2.3s 推进到 5.5s。
- 系统回控：通过 SMTC 执行暂停/继续、seek 到 60s、下一首，Sulafat CLI 状态分别变为 `playing=false/0:28`、`playing=true`、`position_label=1:02`、`current_title=Rain`，界面会话同步更新。
- Lyricify Fusion：本机已安装，但未驱动其 UI 截图；它读取的就是上述 SMTC 会话通道，在 Lyricify Fusion 的歌词源中勾选 Sulafat / `lilt.exe` 即可。

## 4. CI 与发行产物

- 已推送 tag `v0.4.1-alpha.2`（提交 `a106785`）触发「Multi-platform beta packages」工作流，CI run **52069478075**（<https://github.com/houmu05/sulafat/actions/runs/52069478075>，结果待 CI 完成）。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 5. 已知限制 / 未验证

- **Android 系统媒体控件未真机验证**：Android 侧仅通过 `cargo check`（Rust 目标）、`bern check --target android` 与清单中的 `BernPlaybackService` / `FOREGROUND_SERVICE_MEDIA_PLAYBACK` 检查；通知、锁屏媒体控件、耳机键、音频焦点与后台播放未在真机/模拟器复测。
- **Android 紧凑布局未真机截图**：`[FIX-015]` 仅做代码路径与编译校验，未在 Android 真机/模拟器复测。
- **Lyricify Fusion 未做端到端 UI 验证**：已验证 Lyricify Fusion 所依赖的 SMTC 会话与回控；未验证其歌词源匹配/歌词显示效果。
- **在线能力**：真实账号登录、VIP/SVIP 音质、插件 `setFavorite`/`favorites`、二维码登录真实扫码、真实 YRC 歌词逐帧效果仍未联网实测；Android/Linux 仅编译/CI 构建，未做完整桌面回归。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
