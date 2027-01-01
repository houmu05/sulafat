# AGENTS.md — Sulafat / 天琴 AI 协作者指南

> 本文件面向 AI 协作者，保存**当前工程实现、能力与边界、构建调试命令、测试口径与文档索引**。
> [`README.md`](README.md) 只保留给人类看的项目介绍与特点，不往里面写工程实现、测试边界或版本验证摘要。
> 任务清单写在 [`TODO.md`](TODO.md)；当前版本验收记录写在 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；早期逐轮记录、旧工作树说明与历史实测基线已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，**不用默认读取**。

## 0. 每轮更新记录与更改 ID 约定

- **每轮更新都必须在本文件顶部写一个 `## YYYY-MM-DD ...` 记录块，并在 `TODO.md` 同步。**
- 记录块必须分别列出**修复的问题**与**新增的功能**，每项带稳定更改 ID，格式固定：
  - 修复：`[FIX-NNN] 问题 → 修复内容（影响范围；验证口径）`
  - 新增功能：`[FEAT-NNN] 功能 → 实现内容（影响范围；验证口径）`
- `FIX-NNN` 与 `FEAT-NNN` 各自从 `001` 起全局递增、**不复用、不重排**；同一条更改只使用一个编号；验证口径必须如实区分“原生实测 / 仅单测与编译 / 未验证”，不得把未验证写成已完成。
- 历史轮次记录只追加、不改旧编号含义；为避免上下文膨胀，`2026-12-27` 及更早的逐轮记录已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，本文件只保留最近一轮记录与当前事实。
- **UI/UX 变更标准流程**：任何 UI/UX 修改都必须**先生成渲染图/预览图给用户确认效果**，效果确定后再合并（提交/合入）；未确认前不得合并或视为定稿，只能保留在工作树草稿中并标注“待确认”。
- **提交前代码质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，任何更改提交前必须运行并全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录下使用 `.tools` 工具链，依赖 `lilt/deny.toml`）；任一项失败不得提交。**上游告警例外**：仅由上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate` 等）可作为例外如实记录、不阻塞提交；本仓库自身代码的 warning/错误不可例外。
- **发行标签描述约定**：tag 描述只列本版本的「功能更新」「Bug 修复」两个板块；内容以自上一个发行 tag 以来的 commit 为准；没有内容的板块写“无”，不要把之前版本的描述带入新版本。

## 2027-01-01 升级 Bern 0.7.1 → 0.7.4

**新增功能**
- 无。

**修复**
- [FIX-074] 项目固定 Bern 0.7.1，glue、vendored GTK 与 Windows lockfile 都锁定在旧版本，且 0.7.1 CLI 与 caret 依赖存在升级漂移风险 → 全量升级到 Bern 0.7.4：`lilt/Cargo.toml` 改为 `bern = "=0.7.4"` 并同步 `lilt/Cargo.lock` 与 `packaging/windows/{glue,tools}-Cargo.lock`；CI `BERN_VERSION`/步骤名与本地 `.tools/bern-cli/bern.exe` 升到 0.7.4；`scripts/linux-cargo-wrapper.sh` 的 glue 固定规则改为 `=0.7.4`；`lilt/vendor/bern-gtk` 升级到 0.7.4 并保留 `LazyGrid`/`LazyRow` 的 dispose 修复、回归测试与 `tests/faulty_server` 夹具；脚本与当前文档里的版本说明同步到 0.7.4（影响范围：`lilt/Cargo.toml`、`lilt/Cargo.lock`、`packaging/windows/{glue,tools}-Cargo.lock`、`.github/workflows/multiplatform-beta.yml`、`scripts/linux-cargo-wrapper.sh`、`scripts/build-windows-beta.ps1`、`scripts/patch-android-runtime.py`、`scripts/patch-android-version.py`、`scripts/patch-winui-runtime.py`、`lilt/vendor/bern-gtk/**`、`lilt/Bern.toml`、`lilt/deny.toml`、`docs/BETA-RELEASE.md`、`docs/ARCHITECTURE.md`、`AGENTS.md`、`TODO.md`；验证口径：隔离副本使用 crates.io 真实 Bern 0.7.4 完成依赖解析（仅 9 个 Bern crate 变化）、`cargo check --workspace --offline`、`cargo test --workspace --offline` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、Android target `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`、`bern check --target windows/android/linux`（56 components / 3 windows，0.7.4 CLI）通过；隔离副本内 `bern build --target windows`（0.7.4 生成的 xaml-islands debug 应用，复用本机 SDK/NuGet 缓存）构建成功；隔离副本 `bern eject --target android` 生成物上的 runtime/顶栏/圆角菜单/Popover 补丁与 versionCode 补丁均成功且幂等（`0.4.2-beta1` → 402201）；旧 Windows lockfile 对新 `^0.7.4` 清单在 `--locked` 下不兼容的问题已通过重新生成解决；本工作树 `cargo test`/clippy/deny/fmt 与三端 `bern check` 通过；**`lilt/vendor/bern-gtk` 只完成 manifest/rustfmt 校验，未做 Linux 编译或运行；未构建 Android APK/Gradle，未在 Android 真机/模拟器验证；未在 Windows 启动 0.7.4 新应用做运行时冒烟（随后已在播放页任务中经 0.7.4 release 构建并原生冒烟）；已随播放页改动同批提交（2027-01-01）**）。

## 2027-01-01 播放页二级菜单圆角（用户已确认并提交，2027-01-01）

**新增功能**
- 无。

**修复**
- [FIX-073] 播放页二级菜单在 Windows 上仍是直角卡片、Android 的 Material 3 菜单只有 4dp 圆角，与页面 14–16 圆角不一致，且选中项与弹层缺少强调色/透明感 → 循环模式与音质菜单由原生 `Menu` 改为 `PopoverButton`（自绘菜单行：`Button.menurow` 静息透明、悬停/按下使用主题浅色反馈；选中行使用强调色 0.16 透明度底色 + 强调色文字/图标/勾选标记），新增草稿 `now_mode_open`/`now_quality_open`，模式或音质变化后由 `Watch` 自动收起；移除 `PopoverButton` 的不透明背景覆盖，Windows 构建期由 cargo shim 在 Bern 生成后、MSBuild 编译前调用 `scripts/patch-winui-runtime.py`：给生成的 `FlyoutPresenter` 样式补 12 圆角（Bern 0.7.4 的 `PresenterTheme` 只查 `Application.Resources`、找不到合并字典里的默认样式，系统 XAML 把弹层画成直角；`MenuFlyoutPresenter` 模板不响应 `CornerRadius`，所以页面菜单改用 `PopoverButton`），并改写 `MakePopover()` 的系统 XAML material 分支，直接使用 `surface.raised` 的 alpha 204 半透明 `SolidColorBrush`（`InAppAcrylic(dark)` 在本系统 XAML 运行时实测回退为不透明画刷），使弹层成为可透出页面/封面的半透明圆角卡片；给生成 `build.bat` 的 PCH KEY 追加固定后缀 `-lilt-translucent-popovers`，首次重建 PCH、后续复用；`scripts/windows-cargo-shim.rs` 由 `scripts/build-windows-beta.ps1` 与 Windows CI 步骤编译并前置到 PATH（`LILT_REAL_CARGO` 指向真实 cargo）；Android 由 `scripts/patch-android-runtime.py` 将生成的 `BernViews.kt` `BernMenu` DropdownMenu 与 `BernFeatures.kt` `BernPopoverButton` 的 Surface/DropdownMenu 改为 `RoundedCornerShape(14.dp)`，并给 `containerColor` 使用 `surfaceContainer.copy(alpha = 0.88f)`；Linux 无需改动，libadwaita 1.7.6 的 `popover > contents` 已是 15px 圆角（WSL Debian 包 CSS 核对，Linux 仍使用原生主题背景，未加透明处理）。（影响范围：`lilt/lilt-ui/src/lib.rs`、`scripts/patch-winui-runtime.py`、`scripts/windows-cargo-shim.rs`、`scripts/patch-android-runtime.py`、`scripts/build-windows-beta.ps1`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`、`vibe_images/sulafat-now-playing-{mode-menu,quality-menu,volume-popover}-preview.png`；验证口径：`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo deny --offline check`、`bern check --target windows`/`--target android`（56 components / 3 windows）通过；Windows `bern build --target windows --release`（Bern 0.7.4 CLI，经 shim 自动注入补丁）成功，隔离实例 1850×1150 原生截图确认循环模式、音质、音量弹层为半透明圆角卡片（可透出封面/页面）、选中项有强调色底色与强调色文字/图标/勾选、菜单行静息透明，`u... (line truncated to 2000 chars)

## 2027-01-01 播放页视觉、控制区与三态进度条重做（用户已确认并提交，2027-01-01）

**新增功能**
- [FEAT-055] 正在播放页的专辑标签无法打开在线专辑（在线歌曲只有专辑标题与艺术家，`open_album` 只查本地/已加载艺术家专辑）→ `lilt-lua` 新增 `search_albums`（`search` + `types: ["albums"]`）；`lilt-backend` 新增严格匹配专辑标题与艺术家的 `pick_online_album` 和 `run_online_album_lookup_worker`（同一网关内先按标题解析远程专辑，再调用 `albumSongs` 拉曲目），`open_album` 对当前在线曲目回退到带占位 id 的在线专辑页并异步加载，`OnlineTaskResult::AlbumLookup`/`apply_online_album_lookup` 回填远端 id、曲目和错误状态，在线专辑封面/曲目复用既有缓存与 `play_online_track`；未知专辑仍返回 `unknown_album`（影响范围：`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `online_album_picker_requires_exact_title_and_matching_artist`、`online_album_lookup_resolves_title_and_tracks_through_one_gateway`、`current_online_album_link_opens_online_album_page` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；**未用真实网易云/哔哩哔哩账号或真实在线曲目实测专辑解析与播放，仅用通用 Lua 夹具网关验证**）。
- [FEAT-056] 进度条无法区分已播放、已缓冲与尚未缓存，且原生细线控件的触控热区和拖动反馈不足 → `now_seek_bar` 自绘同一条三态轨道：原生 Slider 以 `opacity: 0` 叠在上层保留真实指针/触控热区、焦点与无障碍，底层用 1000×80 基尺度的 `ScaleBox`、`seektrack` 轨道（`control.track`，圆角 12）、`seekplayed`/`seekbuffered` 两个主题强调色段（缓冲段透明度 0.42）和 `seekthumb` 胶囊滑块绘制；`Snapshot` 新增 `seek_preview_active`、`seek_position`、`seek_played_width`、`seek_buffered_width`、`seek_thumb_x/y/width/height`，命令新增 `preview_seek(f64)`、`seek_from_bar(f64)`（供草稿绑定的滑块拖动预览与松手提交）；`preview_seek` 通过 500ms 内两次样本确认真实拖动并忽略播放同步回显/挂载首帧，拖动期间冻结进度并显示格式化时间，松手由 `seek` 提交并清空预览，滑块由 28×64 放大到 36×80、y 8→0；`StreamGate` 记录总字节，后端用下载字节计算缓冲比例；桌面与紧凑布局共用 `now_seek_bar`，紧凑行高 48，Android 保留 Material3 Slider 的原生触控热区（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/crates/lilt-audio/src/lib.rs`；验证口径：新增 `seek_preview_splits_played_buffered_and_uncached_segments` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（54 components / 3 windows）通过；Windows release 1850×1150 隔离实例原生实测：鼠标拖动时预览时间显示为 3:08、`seek_preview_active=true`、滑块放大到 36×80、松手后进度跳到 3:08 且恢复 28×64，静止播放与页面重挂载后进度持续前进；**未在 Android 真机/模拟器验证自绘条、触控热区与拖动动画，未用真实在线流验证三段缓冲的原生显示（在线未缓存段在当前原生截图中未出现，仅单测与预览图中的示意条覆盖），未在 Linux 实测**）。

**修复**
- [FIX-072] 正在播放页信息层级与操作语义混乱：艺术家是带底色的标签、专辑字号更小且在另一行；上一曲/播放/下一曲、循环、队列、音量全部挤在一行且权重相同，进度条下还显示“列表循环”；顶部四宫格图标语义不清；音质“音质 极高 ▾”像设置页文本；无歌词区是三行左对齐的调试式说明 → 艺术家/专辑改为 `Flow` 同一行、相同 body 字号（桌面/大屏/紧凑分别为 19/26/17）、同强调色常规字重、静止无底色，既有 `Button.infolink` 仅悬停/按下显示反馈，专辑文字绑定在线/本地 `open_album`；播放控制拆为核心三键（桌面高 48/64/48、字号 24/26/24；紧凑 44/60/44、字号 22/24/22）、辅助循环菜单与队列（高 34、字号 16）、右侧独立音量弹出层（高 34），删除底部模式文字；循环按钮改为 `now_mode_menu`（列表循环/单曲循环/随机播放/顺序播放四项、当前项勾选、顺序播放时整体透明度 0.45），新增直接选模式的 `set_play_mode` 命令（保留 `cycle_mode`）；移除 `now_open_album` 四宫格图标（专辑标题已是入口）；音质菜单去掉“音质”前缀并包入 `qualitychip` 半透明描边胶囊；无歌词区在歌词列内垂直/水平居中显示“暂无歌词”和一行简短说明，移除 `lyric_note` 与第三行开发者说明（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`vibe_images/sulafat-now-playing-{rework,seek,mode-menu}-preview.png`；验证口径：新增 `set_play_mode_selects_the_requested_mode_without_cycling` 单测，离线 `cargo test --locked --offline --workspace` **193 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（54 components / 3 windows）通过；Windows release 隔离实例启动 `Last To Fall` 夹具后原生截图确认艺术家/专辑同行同字号、三组控制层级、音质胶囊、信息/喜欢两枚操作图标、居中空歌词和原生模式菜单；`ui activate` 切换模式后状态 `play_mode` 与勾选项一致；预览图 `vibe_images/sulafat-now-playing-rework-preview.png`、`vibe_images/sulafat-now-playing-seek-preview.png`、`vibe_images/sulafat-now-playing-mode-menu-preview.png` **主界面与二级菜单圆角均已由用户确认（2027-01-01）并提交**；未在 Android 真机/模拟器验证紧凑端视觉与模式菜单，未在 Linux 实测）。

## 2027-01-01 修复 B 站 AAC/M4A 容器声道缺失被误判为 0 声道

**新增功能**
- 无。

**修复**
- [FIX-071] B 站 DASH `audio/mp4`（AAC-LC）经 Symphonia 探测时 `codec_params.channels=None`，宿主 `Playback::open_inner` 把未知声道当成 0 声道拒绝，点播后约 1.4 秒报 `unsupported audio: 0-channel audio is not supported (mono/stereo only)` 并清理缓存，实际解码器可输出双声道 → `lilt-audio` 新增 `validate_channel_count`：只拒绝明确的非 1/2 声道，`channels=None` 时放行并在每个解码包后用实际 `SignalSpec` 声道数复核；`lilt-backend` 的 `AudioEvent::Error` 分支在当前为在线曲目时同步更新 `online_status`，不再残留“正在播放…缓存”；新增 AAC M4A 夹具 `lilt/fixtures/music/04 aac sample.m4a` 与单测 `decodes_aac_m4a_when_container_omits_channel_count`、`explicit_non_mono_stereo_channel_counts_are_rejected`（影响范围：`lilt/crates/lilt-audio/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/fixtures/music/04 aac sample.m4a`、`AGENTS.md`、`TODO.md`；验证口径：修复前新单测复现 0-channel 失败，修复后 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、离线 `cargo test --locked --offline --workspace` **188 passed / 4 ignored** 通过；用 `HEAD + 本次修复` 的干净工作树通过 `bern check --target windows` 并构建 Windows release，安装到本机后用 `lilt` CLI 实测 `sulafat.bilibili:song:BV1BZbSzZEGT` 约 **1.66 秒**进入 `playing=true`，恢复音量后进度正常推进（0:27），6,201,843 字节缓存保留；**Android/Linux 实机未验证；在线错误状态文案未单独注入失败复测**）。

## 2027-01-01 修复 Android 预发布版本共用 versionCode 导致无法升级

**新增功能**
- 无。

**修复**
- [FIX-070] 已安装 `0.4.2-alpha.3` 无法覆盖安装 `0.4.2-beta1`（Android 提示降级） → Bern 0.7.1 的 `version_code()` 只取主/次/修订三段数字，忽略预发布后缀，导致官方 `0.4.2-alpha.3` 与 `0.4.2-beta1` APK 的 `versionCode` 均为 `402`（此前真机使用的本地 `alpha.3` 签名构建为 `403`），Android 安装器按版本码判定降级；新增 `scripts/patch-android-version.py` 在 Gradle 读取 `build.gradle.kts` 前按 SemVer 预发布序重写 `versionCode`（`major*10_000_000 + minor*100_000 + patch*1_000 + rank`，`alpha=100+N`、`beta=200+N`、`rc=300+N`、其他预发布 `=500+N`、稳定 `=900`，`N≤99`；`0.4.2-alpha.3=402103`、`0.4.2-beta1=402201`、`0.4.2-rc.1=402301`、`0.4.2=402900`、`0.4.3-alpha.1=403101`，因此 beta1 高于官方 alpha.3 的 402 与此前本地 403，并保持后续稳定版可升级）；`scripts/linux-cargo-wrapper.sh` 在编译生成的 Android glue 时同时应用 runtime 与版本补丁（`bern check` 阶段尚未生成 build.gradle，实际生效点为 `bern package` 的 Gradle 构建前）；CI 在 `bern package` 后 `--check` 断言，并用 `aapt2 dump badging` 核对 APK 的 `versionCode`/`versionName`（影响范围：`scripts/patch-android-version.py`、`scripts/linux-cargo-wrapper.sh`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`、`docs/BETA-RELEASE.md`；验证口径：版本映射断言、脚本幂等与 `--check` 负例、wrapper 夹具集成、`bash -n`、Python 语法检查、`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；**重建验证（CI run #53077044947 全流程成功）：`aapt2 dump badging` 实测重建 APK `versionCode='402201'`、`versionName='0.4.2-beta1'`，`apksigner` 证书 SHA-256 与 release 证书 `7abfdce0...` 一致，发布 APK SHA-256 `2434e1649e09390aa7f8eab209a921fe25232c4890ab2f2e825827c74d77f802`；未在 Android 真机实测覆盖安装（设备当前未连接 adb），需用户安装确认**）。

## 2027-01-01 发布 v0.4.2-beta1

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-beta1`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文与发行标签描述仅保留本版「功能更新」「Bug 修复」两个板块，内容按自 `v0.4.2-alpha.3` 起的 commit 生成，汇总 `FEAT-049`/`FEAT-050`/`FEAT-051`/`FEAT-052`/`FEAT-053`/`FEAT-054` 与 `FIX-069`；同步提交并推送插件仓库 `sulafat-plugins` 的 `sulafat.bilibili` v0.1.1 `favorites-as-playlists` 改动）。

**修复**
- 无（验证口径：发布准备重跑 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**、`cargo deny --offline check` 均通过；未重跑本地打包、`bern check` 与原生/真机测试，CI 产物与发布状态待 tag 推送后构建）。

## 2026-12-31 Android 紧凑端统一视觉与正在播放改版（用户已确认并提交，2026-12-31）

**新增功能**
- [FEAT-054] Android 浏览页与正在播放页视觉割裂、播放页控件悬在上方、空歌词提示占位 → 完成紧凑端统一与正在播放改版：全站共用画布与 `16`/`14` 圆角与 1px 描边，迷你条与五等分标签栏合并为贴底播放台（无悬浮卡片/阴影，选中态统一为强调色胶囊且不改变布局）；手机页头收敛为“标题 + 一行摘要”（首页/搜索/音乐库/歌单/设置）；搜索分类改为强调色胶囊按钮，专辑/艺术家改 2 列（艺术家紧凑为竖排头像卡），单页结果隐藏翻页条，音乐库紧凑列表去掉表头；正在播放紧凑页回到统一画布（仅桌面保留整屏模糊封面氛围），移除音量键与重复曲目行；大封面（280dp）下新增 4 行歌词预览（当前行 + 后 3 行；`Snapshot.lyric_preview` 由 `sync_lyrics_inner` 按当前行截取，`has_lyrics_translation`/`has_lyrics_romanization` 标记轨道可用性），曲目信息与工具行下移到进度条上方，进度与播放控件贴底；右上角 `…` 改为 `PopoverButton`（session `now_more_open`）收纳 封面/歌词、翻译、罗马音、歌曲信息，其中「翻译」「罗马音」仅在当前歌词存在对应轨道时出现（文案不再用“翻译显示”），选择后通过 `Watch` 自动收起；无歌词时只显示大封面与曲目信息，不再显示三段空歌词提示；歌词解析新增 `romanization`/`romanLyric`/`romaji`/`rlyric` 轨道（按时间戳 ≤1s 对齐，`LyricLine.romanization`），新增持久化 `lyrics_hide_translation`（默认 false=显示翻译）/`lyrics_show_romanization`（默认 false）与命令 `set_lyrics_translation`/`set_lyrics_romanization`，翻译/罗马音开关作用于桌面/紧凑/大字阶歌词与预览行；Android 主窗口通过构建期运行时补丁跳过 Bern 自动顶栏，并在 Android 目标给运行时 palette 追加 `surface.canvas` 等角色，使状态栏/Scaffold 与画布同色（桌面窗口参数与标题栏不变）（影响范围：`lilt/lilt-ui/src/lib.rs`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`scripts/patch-android-runtime.py`、`AGENTS.md`、`TODO.md`、`docs/UI-UX-PLAN.md` 与 `vibe_images/sulafat-android-*` 预览；验证口径：`cargo fmt --all --check`、离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（backend 115、lua 57；新增 `lyric_preview_keeps_current_and_next_line_with_source_flags` 并扩展罗马音解析断言）、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、`bern check --target windows`/`--target android`（52 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 临时以 412dp 窗口/紧凑断点构建隔离实例（8 张真实专辑 + 1 首带封面与 LRC 的 Shinedown 测试曲），原生截图核对首页四组推荐、搜索（竖排艺术家卡）、音乐库、歌单、设置、正在播放四行歌词预览、翻译开关、无歌词仅大封面、深色外观；`ui inspect` 核对 `…` 弹出层只在有翻译时列出「翻译」、无罗马音时不出现「罗马音」；原生预览 `vibe_images/sulafat-android-native-{... (line truncated to 2000 chars)

**修复**
- 无。

## 2026-12-31 按 Lua 源同步远程歌单（用户已确认并提交）

**新增功能**
- [FEAT-053] 歌单只支持本地对象、无法浏览 Lua 在线账号歌单 → 新增通用远程歌单同步：仅从已启用且清单声明 `playlists` 能力的 Lua 网关发现来源，名称取插件 provider describe（不硬编码任何音乐平台/URL），逐源以 `playlists`（每页 100、最多 20 页、分页间 300ms）拉取歌单列表并持久化，失败或限流时保留该源上次缓存并显示错误；歌单页在「我的歌单」下按 Lua 源分组展示远程歌单，进入详情后经 `playlistSongs`（每页 100、最多 50 页）按需刷新曲目并缓存，5 分钟内再次打开复用缓存，远程曲目可分页浏览并复用在线播放/缓存链路；作者名只采用对象里的可读名称，跳过部分网关返回的纯数字账号 ID；新增通用扩展能力 `favorites-as-playlists`：声明该能力的网关只通过 `playlists`/`playlistSongs` 提供收藏夹，不参与「我喜欢」或本地点击喜欢写回，旧在线喜欢缓存会被清理，未声明的来源保持原行为；`sulafat.bilibili` v0.1.1 声明该能力，因此默认收藏夹只进入远程歌单分组并保留「默认收藏夹」原名，不再并入「我喜欢」（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`、`../sulafat-plugins/plugins/sulafat.bilibili/{manifest.json,entry.lua,README.md}`、`../sulafat-plugins/AGENTS.md`；验证口径：新增 `remote_playlist_workers_page_generic_gateway_payloads`、`remote_playlists_group_by_lua_source_and_keep_cache_on_failure`、`remote_playlist_detail_pages_cached_tracks_without_network`、`remote_playlist_owner_names_skip_raw_numeric_account_ids`、`favorites_as_playlists_gateways_stay_out_of_my_likes_sync` 后端单测并扩展 Lua runtime 参数转发断言，离线 `cargo test --locked --offline --workspace` **185 passed / 4 ignored**（backend 114、lua 57）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）、`bern check --target windows`/`--target android`（51 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 构建成功，隔离实例用两个仅用于预览的通用 Lua 夹具源验证同步、分组、原生按钮 `ui activate` 打开远程歌单与详情分页；预览 `vibe_images/sulafat-remote-playlists-preview.png`、`vibe_images/sulafat-remote-playlist-detail-preview.png` 用户已确认（2026-12-31），随本次提交纳入；**未用真实 `sulafat.netease`/`sulafat.bilibili` 登录账号验证真实歌单同步与曲目播放，未 Android/Linux 实机验证**）。

**修复**
- 无。

## 2026-12-31 播放页艺术家可点击并聚合本地与 Lua 在线作品

**新增功能**
- [FEAT-052] 播放页艺术家不可点击、艺术家页只能显示本地曲库 → 正在播放页艺术家行改为可点击链接（大/中/紧凑信息区与紧凑底栏，`Button.artistlink` 使用 `fill.subtle`/`fill.strong` 半透明底色）；点击进入既有艺术家页，同时展示本地歌曲/专辑与所有已启用 search-capable Lua 网关作品：先用 `search`（`types: ["artists"]`）按名字匹配（归一化、按合作分隔符与括号别名拆词），再分页调用 `artistSongs`/`artistAlbums`（每页 100、每类最多 10 页，截断在状态行提示），按“网关 + 远端 id”去重并异步回填（代际号防过期）；在线专辑卡片可打开专辑详情并经 `albumSongs` 拉取曲目，在线歌曲行复用 `play_online_track`，从艺术家列表与在线专辑列表均可解析播放；艺术家页改为横向滚动专辑条在前、本地/在线歌曲在后，无本地作品的在线艺术家也可进入（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `artist_name_matching_and_queries_are_conservative`、`artist_online_worker_aggregates_pages_and_album_tracks`、`artist_page_shows_local_and_online_catalog_together`、`online_only_artist_and_album_pages_open_without_local_tracks` 单测，离线 `cargo test --locked --offline --workspace` **180 passed / 4 ignored**（backend 109）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、`bern check --target windows`/`--target android`（49 components / 3 windows）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；Windows release 构建 + 隔离实例加载真实 `sulafat.netease` 插件，激活播放页 `now_info.now_open_artist` 后艺术家页显示本地 2 首/2 张 + 在线 589 首/49 张专辑，点击在线专辑《太阳之子》显示 13 首曲目，在线歌曲播放调用到达网关但匿名账号返回“当前歌曲或音质不可用”；预览 `vibe_images/sulafat-artist-link-now-playing-preview.png`、`vibe_images/sulafat-artist-page-local-online-preview.png`、`vibe_images/sulafat-online-album-detail-preview.png` 用户已确认（2026-12-31）并随 `a291db8` 提交推送；**未在已登录账号下验证在线播放成功，未在 `sulafat.bilibili`/Android/Linux 实机验证**）。

**修复**
- 无。

## 2026-12-31 大图封面使用原图、小展示位保留缩略图

**新增功能**
- [FEAT-051] 首页推荐拼图/专辑卡片/专辑详情/正在播放大封面在 560dpi 手机上发糊（原图 1200–4000px，但 UI 只拿 384/768px 缩略图；Now Playing 540dp 仅 768px） → `AlbumCard`/`RecommendedAlbumRow`/专辑详情改用 `effective_cover` 原图（原图缺失时回退现有缩略图），`Snapshot` 新增 `cover_full`/`has_cover_full` 供 260/300/400/540dp 正在播放大封面使用；小展示位（迷你条 38/46dp、紧凑顶栏 42dp、设置 72dp、艺术家 52dp、模糊背景）继续使用 384/768px 缩略图；在线曲目封面下载后生成 768px 缩略图供小图使用（影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `large_cover_slots_prefer_the_original_file` 单测；离线 `cargo test --locked --offline --workspace` **176 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`bern check --target windows`/`--target android`（49 components / 3 windows）通过；`bern eject` 生成 Kotlin 确认 `NowCover*` 使用 `hasCoverFull`/`coverFull`；release 签名本地 APK（versionCode 403）真机 `c51fcfa1` 实拍确认首页推荐拼图、本地专辑卡片、专辑详情、正在播放 260dp 封面均显示原图，首页拼图边缘梯度较修复前提升（tile1 +36%、tile2 +9%、tile3 +10%）；真机正在播放时 `ps` RSS **237,576 KB**、PSS **208,549 KB**，与专辑详情页 RSS 222,728 KB 接近）。

**修复**
- 无。

## 2026-12-31 修复歌曲行红心大小错位

**新增功能**
- 无。

**修复**
- [FIX-069] Android 歌曲列表行红心大小不一致/部分行缺失（长标题、长副标题行更明显） → 歌曲行长按上下文菜单从播放 Button 移到行外层 Stack，使播放按钮恢复在 Row 中的 `weight(1f)`，长文本由标题/副标题截断而不再压缩 44dp 红心列与 40dp 更多操作列；`IconButton.fav` 样式补 `padding: 10`，24dp 红心图标加左右各 10dp 正好落在 44dp 列内，不再被 Bern 默认 16dp 横向内边距挤到约 12dp（影响范围：`lilt/lilt-ui/src/lib.rs`；验证口径：`bern eject --target android` 生成 Kotlin 确认播放按钮为 `Modifier.weight(1f)`、上下文菜单为 `BernPointerEvents` 包在行外层、`iconButtonFav` 为 `padding = 10.0`；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、`cargo test --locked --offline --workspace` **175 passed / 4 ignored**、`bern check --target windows`/`--target android`（49 components / 3 windows）通过；用项目 release keystore 签名构建 versionCode 403 的本地同包名 APK，在真机 `c51fcfa1` 就地升级并实拍确认长短标题行、实心/空心红心尺寸对齐，长按菜单正常、点心切换后可恢复原状态）。

## 2026-12-30 桌面在线下载附带同名歌词文件

**新增功能**
- [FEAT-050] 桌面端通过 Lua 网关（如 `sulafat.netease`）下载在线歌曲时只把歌词写入音频标签，下载目录不留独立歌词文件 → 本地文件夹下载在保存音频后，若网关 `lyrics` 返回非空歌词，就把同一 LRC 文本原子写入与音频同目录同名的 `.lrc` 侧车文件（重名音频 `歌名 (2).flac` 对应 `歌名 (2).lrc`，与本地曲库扫描同名 `.lrc` 的规则一致），写入失败不阻断音频保存、只在下载提示追加“写入歌词文件失败/保存歌词文件失败”；Android SAF 下载仍走 `FEAT-049` 的 `Lyrics/<歌手 - 歌名>.lrc` 导出（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `download_lyric_sidecar_matches_audio_stem_and_numbered_names` 单测，离线 `cargo test --locked --offline --workspace` **175 passed / 4 ignored**（backend 104）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）通过；**未在真实联网下载中复测桌面 `.lrc` 落盘与同名曲库扫描，未在 Android/Linux 实测**）。

**修复**
- 无。

## 2026-12-30 Android SAF 根目录分类目录（Logs/Sulafat Download/Local Music/Lyrics）

**新增功能**
- [FEAT-049] Android 导出日志/下载歌曲/歌词直接落在所选 SAF 根目录、与曲库混放 → 所选 SAF 根目录自动创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/` 四个分类目录（初始化、设置下载文件夹、重新扫描 SAF 时后台确保，复用 Android runtime 目录复用补丁并加导出锁避免并发重复建目录）；日志导出写入 `Logs/`，在线下载写入 `Sulafat Download/`（原 `Sulafat Downloads/` 更名），下载附带歌词与本地曲目在线歌词补全同时写入 `Lyrics/<歌手 - 歌名>.lrc`（已有同名歌词跳过）；不自动移动已有 SAF 音乐，媒体库仍递归扫描所选 SAF 根目录（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `saf_layout_and_lyric_sidecar_helpers_match_expected_names` 单测，离线 `cargo test --locked --offline --workspace` **174 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`、Android `cargo check` 通过；**未构建 APK、未在 Android 真机验证 SAF 目录创建与日志/歌词导出**）。

**修复**
- 无。

## 2026-12-30 发布 v0.4.2-alpha.3

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-alpha.3`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.2-alpha.1` 起的 commit 生成，汇总 `FIX-063`、`FEAT-048`、`FIX-068`；已撤回的 `v0.4.2-alpha.2` 不在发行序列内）。

**修复**
- 无（验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-30 在线下载写入网关元数据/封面并修复 Android 导出目录

**新增功能**
- [FEAT-048] 在线下载的歌曲只有裸音频流，没有标题/歌手/专辑/年份/歌词标签与封面 → 下载完成前在临时文件上调用 Lua 网关 `song`/`album`/`lyrics` 取标题、歌手、专辑/专辑艺术家、年份、歌词与封面 URL，封面经受限 `download_media`（≤4 MiB）下载后用 `lofty` 写入：FLAC/OGG 写 Vorbis Comments + PICTURE，MP3/WAV/AAC 写 ID3v2.3（`use_id3v23(true)`），M4A 写 MP4 ilst；元数据/封面/歌词获取失败或标签写入失败不阻断音频保存，只在下载提示附加简短警告（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `download_tags_use_gateway_song_album_and_prefer_synced_lyrics`、`download_tag_writer_embeds_metadata_and_cover_into_flac`（无扩展名临时文件）单测，并用本机 `Downloads/STARSET - p a r a d 0 x 1 c.flac` 副本临时探针回读验证标签与封面写入；离线 `cargo test --locked --offline --workspace` **173 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）、Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过；**未在真实联网下载中复测、未验证 MP3/M4A 实文件、未在 Android 真机确认标签/封面显示**）。

**修复**
- [FIX-068] Android SAF 下载把文件直接导出到所选目录根，不会创建 `Sulafat Downloads` 目录 → SAF 下载改为先在暂存目录构建 `Sulafat Downloads/<歌手 - 歌名>.<ext>`（写入标签后），再对目录调用 `bern::platform::export_path` 导出，并用 `bern::files::list` 定位实际导出文件 URI（重名由 Bern 编号）；构建期由 `scripts/linux-cargo-wrapper.sh` 在 Android glue cargo 调用时运行 `scripts/patch-android-runtime.py` 修补 Bern 生成的 `BernRuntime.kt` 的 `exportPath`（复用同名目录而非生成 `Sulafat Downloads (2)`），CI Android 步骤显式把 cargo shim 置于 `PATH` 最前并断言补丁标记存在（影响范围：`lilt/lilt-backend/src/lib.rs`、`scripts/linux-cargo-wrapper.sh`、`scripts/patch-android-runtime.py`、`.github/workflows/multiplatform-beta.yml`；验证口径：新增 `saf_exported_file_matches_numbered_duplicate_names` 单测；本地对生成的 `BernRuntime.kt` 副本与 wrapper 集成各运行补丁脚本两次幂等、`bash -n`、Python 语法检查、Android `cargo check` 通过；**未构建 APK、未在 Android 真机验证目录复用与 SAF 导出**）。

## 2026-12-30 修复 Linux GTK 崩溃补丁未注入 CI 构建

**新增功能**
- 无。

**修复**
- [FIX-063] FIX-054 的 vendored `bern-gtk` 补丁从未进入 Linux/Flatpak 构建，Flatpak `0.4.2-alpha.1` 运行仍报 `Finalizing BernLazyGrid ..., but it still has children left` 及后续 `GLib-GObject-CRITICAL` 链 → Bern 的 `modules::configure` 用 `toml::to_string_pretty` 重写所有生成的 `Cargo.toml`，`app/Cargo.toml` 实际是 `[dependencies.bern-gtk]` 分表格式，而 `scripts/linux-cargo-wrapper.sh` 用 `grep '^bern-gtk'` 判断导致 `[patch.crates-io]` 从未追加（GitHub Actions `v0.4.2-alpha.1` Linux 任务日志证实 `Downloaded`/`Compiling bern-gtk v0.7.1` 来自 crates.io 而非 vendor）；wrapper 改为同时匹配 `[dependencies.bern-gtk]` 与 `bern-gtk =` 行并兼容 `--manifest-path=`，Linux 构建步骤显式把 cargo shim 置于 `PATH` 最前并断言 `target/bern/linux/app/Cargo.toml` 含 `[dependencies.bern-gtk]`、`lilt/vendor/bern-gtk` 与 `[patch.crates-io]`（影响范围：`scripts/linux-cargo-wrapper.sh`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`；验证口径：`bash -n`、工作流 YAML 解析、本地两种清单模拟注入与幂等、CI 日志核对通过；WSL Debian 实测按 CI 流程（cargo shim + `bern package --target linux`）构建成功，日志显示 `Compiling bern-gtk v0.7.1 (/home/seele/sulafat/lilt/vendor/bern-gtk)`，生成清单含 `version = "=0.7.1"` 与 `[patch.crates-io] bern-gtk = { path = ".../lilt/vendor/bern-gtk" }`，vendored `bern-gtk` 回归测试 `on_a_display`（含 `cleanup_drained_rows_are_unparented_when_parent_destroys_before_idle`）在 WSLg 显示下 `1 passed`；WSLg 运行应用（仅测试副本临时给 Linux 目标加 `channels = ["ipc"]` 以便 CLI 驱动）完成 3 轮页面/标签/设置切换与正常关窗，stderr `Finalizing BernLazyGrid`/`CRITICAL` 均为 0；去掉 `dispose()` 两处清理的对照构建同一流程立即复现 3 次 `Finalizing BernLazyGrid ... still has children left` 并段错误（与本轮用户日志一致）；**已发布 Flatpak 仍含未修补 bern-gtk，未在 WSL 实际构建 Flatpak bundle（需下次 CI 构建/发版确认）**）。

## 2026-12-29 Windows 回滚为仅 setup.exe 安装包

**新增功能**
- 无。

**修复**
- [FIX-062] 撤销 `FEAT-037` 的 MSI 安装包切换，Windows 恢复仅提供单窗口 Direct2D `setup.exe` + 便携 ZIP → `lilt/Bern.toml` 恢复 `installer = "exe"`；Windows 工作流恢复检测并上传 `Sulafat-<version>-windows-x64-setup.exe`（保留 ZIP），移除 MSI 打包、上传与发布说明中的 MSI 条目；当前事实与验收文档同步回 setup.exe 口径（影响范围：`lilt/Bern.toml`、`.github/workflows/multiplatform-beta.yml`、`scripts/build-windows-beta.ps1`、`AGENTS.md`、`TODO.md`、`docs/BETA-RELEASE.md`；验证口径：工作流 YAML 解析、`bern check --target windows` 与 Bern 0.7.1 源码 `InstallerKind::Exe`/`setup_name` 核对通过；本机 `bern package --target windows` 已产出 `Lilt-0.4.2-alpha.1-windows-x64-setup.exe`（6,018,048 字节）与同名 ZIP；**未触发 CI，未安装实测 setup.exe**）。

## 2026-12-29 发布 v0.4.2-alpha.1

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.2-alpha.1`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.8` 起的 commit 生成，缺失板块写“无”，不带入旧版本描述）。

**修复**
- 无（本版汇总 `FEAT-037` 与 `FIX-060`/`FIX-061`；验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-29 本地歌词查找限流误报修复与收藏同步限流

**新增功能**
- 无。

**修复**
- [FIX-060] 本地曲目在线歌词补全在网易云限流/空响应时误报“在线来源没有提供逐行歌词。”，每次搜索还会连发 4 类 cloudsearch 且失败不重试 → `lilt-lua` 新增 `PluginRuntime::search_songs` 向插件传 `types: ["songs"]`；`sulafat.netease`/`sulafat.bilibili` 搜索支持可选 `types` 分类过滤（歌词补全只发歌曲类请求，网易云由 4 次 cloudsearch 降为 1 次）；后端 `retry_gateway_call` 对 405/406/429/-460、5xx、裸 `Request failed` 与 `PluginError::Network/Timeout` 做最多 3 次退避重试（700ms/1.8s），歌词搜索分页间隔 300ms；网易云插件 `wire.lua` 将 HTTP 2xx 空/不可解析响应从 `Gateway code 70` 改为可重试的 `502`，`entry.lua` 将 405 归为 `httpStatus=429` 限流（影响范围：`lilt/crates/lilt-lua/src/runtime.rs`、`lilt/lilt-backend/src/lib.rs`、`../sulafat-plugins/plugins/sulafat.netease/{entry.lua,ncm/catalog.lua,ncm/wire.lua}`、`../sulafat-plugins/plugins/sulafat.bilibili/{entry.lua,bili/catalog.lua}`、`docs/LAZER-LUA-REFERENCE.md`；验证口径：新增 `local_media_retry_classifies_transient_errors_and_keeps_no_lyrics_immediate`、扩展 runtime 搜索参数与分页匹配单测；离线 `cargo test --locked --offline --workspace` **170 passed / 4 ignored**（backend 99）、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 通过；真实 `sulafat.netease` live smoke 用仓库插件验证加载、搜索、歌词返回正常（匿名取流断言失败为测试前提，非本次改动）；**未重建 Windows 安装实例、未在线实测 405/空响应恢复与重试节奏，未在 Android/Linux 实测**）。
- [FIX-061] 应用启动即自动同步在线喜欢（本机 1176 条需约 15+ 次请求），与本地曲目歌词查找叠加触发上游限流 → 移除 `scan_plugins` 末尾的启动同步，改为进入“我喜欢”页（`maybe_start_online_favorites_sync`）或会话刷新成功时按需同步；`run_online_favorites_worker` 分页间隔 400ms，并复用 `retry_gateway_call` 对限流/网络错误退避重试后返回具体错误（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：离线 `cargo test --locked --offline --workspace` **170 passed / 4 ignored**、fmt/clippy/deny 通过；**未在原生窗口实测打开我喜欢页后的同步与限流节奏**）。

## 2026-12-29 Windows 工作流打包改为 MSI

**新增功能**
- [FEAT-037] Windows 发行安装包由单窗口 Direct2D `setup.exe` 改为标准每用户 MSI（`lilt/Bern.toml` `installer = "msi"`）→ Windows 工作流继续执行 `bern check --target windows` + `bern package --target windows`，改为检测并上传 `Sulafat-<version>-windows-x64.msi`（保留便携 ZIP），CI 发布说明同步改为 MSI 推荐 + ZIP 便携版；Bern 0.7.1 内置 `makecab`/`msi.lib` 构建无需 WiX，MSI 默认每用户安装（无需管理员/UAC）、含目录选择向导、文件关联与系统设置卸载（影响范围：`lilt/Bern.toml`、`.github/workflows/multiplatform-beta.yml`、`AGENTS.md`、`TODO.md`；验证口径：工作流 YAML 校验、Bern 0.7.1 源码 `msi_name`/`package` 路径核对；本机 ASCII 路径用 PowerShell 环境（避开 Git Bash PATH 引号问题）执行 `bern package --target windows` 成功产出 `Lilt-0.4.1-alpha.8-windows-x64.msi` 与同名 zip；**未安装测试该 MSI、未触发 CI，待下次 tag 或手动 workflow_dispatch 验证**）。

**修复**
- 无。

## 2026-12-29 发布 v0.4.1-alpha.8

**新增功能**
- 无（发布准备：应用版本 `lilt/Bern.toml`、GitHub Actions 默认版本标签与本地打包脚本默认标签升至 `0.4.1-alpha.8`，刷新 `docs/BETA-RELEASE.md`；CI 发布正文仅保留本版变更；标签描述按自 `v0.4.1-alpha.7` 起的 commit 生成，缺失板块写“无”，不带入旧版本描述）。

**修复**
- 无（本版汇总 `FIX-056`–`FIX-059`；验证口径：升版仅版本/文档与发布说明更新，未重跑构建/测试；新附注标签创建于升版提交，CI 产物待 tag 推送后构建）。

## 2026-12-29 在线缓存 P1/P2 待办入 TODO

**新增功能**
- 无。

**修复**
- [FIX-059] 在线缓存 P1/P2 改造项只停留在分析对话、未进入任务清单 → 在 `TODO.md`「当前任务」新增 `### F. 在线缓存 P1 / P2（未开始）`，记录动态有效缓存上限、低存储保护与主动 trim、低资源运行时预算、设置页约可缓存曲目数文案、跨音质 `CacheGroupKey` 聚合淘汰、访问时间延迟写回、占用对账统计与备份瘦身后续，并同步重启基线为 169 passed / 4 ignored（影响范围：`TODO.md`；验证口径：仅文档更新，未改代码，未重跑构建测试）。

## 2026-12-29 拆分持久缓存/传输上限与续传一致性校验

**新增功能**
- 无。

**修复**
- [FIX-057] 单曲 48 MiB 同时充当持久缓存准入上限和传输硬上限，长曲/Hi-Res 超过 48 MiB 时播放与下载直接失败 → 拆为 `PERSISTENT_TRACK_MAX_BYTES`（48 MiB，仅用于持久缓存准入与配额预留，定义在 `stream_cache.rs`）与 `ONLINE_STREAM_TRANSFER_MAX_BYTES`（512 MiB，传输硬上限）；`StreamStoragePolicy::admit(expected_size)` 对已知超过持久上限的曲目改走 `SessionSpool`；大小未知时 `stream_online_media` 在累计写入超过持久上限后 `mark_no_store()`，播放结束后由最后一个租约释放清理；`online_start_buffer_bytes` 上限随传输硬上限，下载到曲库同样使用 512 MiB 传输上限（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`；验证口径：新增 `oversized_expected_tracks_use_session_spool` 单测并更新缓冲上限断言；离线 `cargo test --locked --offline --workspace` **169 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`）通过；**未用真实长曲/Hi-Res 实测流式播放与 spool 清理，未在 Android 真机验证**）。
- [FIX-058] 断点续传只校验 206 与 `Content-Range` 起始偏移，远端内容变化时可能把新旧字节拼接并标记 Complete → 首次响应记录 ETag/Last-Modified/Content-Length（`StreamResumeState`）；续传请求带 `If-Range`（仅强 ETag 可用，弱 ETag 回退 Last-Modified；无可用校验器直接拒绝续传）；续传响应必须为 206、ETag/Last-Modified 与首次响应一致、`Content-Range` 起始/结束/总长度与预期一致，完成后校验已写字节数等于 Content-Length；不一致或返回 200 时直接失败，不截断/覆盖正在被解码的增长文件；`Cache-Control: no-store` 跨重试保留（影响范围：`lilt/lilt-backend/src/lib.rs`；验证口径：新增 `resume_validators_require_strong_match_and_reject_changed_content` 单测并扩展 `media_retry_helpers_classify_transient_and_range_errors`；离线 `cargo test --locked --offline --workspace` **169 passed / 4 ignored**、fmt/clippy/deny 通过；**未做断流注入或真实 CDN 续传回归，未在 Android/Linux 实测**）。

## 2026-12-29 在线缓存迁移到平台缓存目录（Android 备份瘦身）

**新增功能**
- 无。

**修复**
- [FIX-056] Android 备份把在线流缓存整包打包（215 MB 备份来自 `Android/data/.../files/lilt/streams` 的无损 FLAC）→ `cache_root()` 优先 `bern::storage::cache_dir()`（Android 为系统 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`；Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`），`LILT_DATA_DIR` 覆盖时落在其 `cache/` 下保持隔离；`StreamCache` 的 `streams/`、`spool/` 与 `materialize_document` 的 `streams/saf/` 改到 `cache_root()`；启动时 `migrate_legacy_stream_dirs` 删除旧 `<data>/streams`、`<data>/spool`（缓存可再生，`streams/saf` 会重新 materialize）；`stream_cache` 补外部清缓存自愈：lookup/prepare 清理文件缺失或大小不符的 Complete 条目并归还 `used_bytes`，`clear`/LRU 对已不存在文件也释放账目（影响范围：`lilt/lilt-backend/src/{lib.rs,stream_cache.rs}`；验证口径：新增 `cache_root_prefers_platform_cache_unless_data_dir_is_overridden`、`legacy_stream_dirs_are_removed_when_cache_moves`、`externally_removed_cache_files_are_reaped_and_reused`、`clear_releases_accounting_for_files_missing_on_disk` 单测，离线 `cargo test --locked --offline --workspace` **167 passed / 4 ignored**、`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）通过；Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 使用 `.tools/android-ndk-r30` 的 API 28 clang wrapper 通过；**未在 Android 真机验证新缓存路径、系统备份排除与旧目录清理，也未重新生成 Android 备份确认体积；已导出的旧备份不会自动缩小**）。

## 2026-12-29 发布 v0.4.1-alpha.7

**新增功能**