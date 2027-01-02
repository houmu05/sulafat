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
- 历史轮次记录只追加、不改旧编号含义；为避免上下文膨胀，旧轮次记录（最近一次补归档：2027-01-02）已归档到 [`docs/HISTORY.md`](docs/HISTORY.md)，本文件只保留当前轮次、尚未确认/提交的进行中轮次记录与当前事实。
- **UI/UX 变更标准流程**：任何 UI/UX 修改都必须**先生成渲染图/预览图给用户确认效果**，效果确定后再合并（提交/合入）；未确认前不得合并或视为定稿，只能保留在工作树草稿中并标注“待确认”。
- **提交前代码质量门槛**：除 UI 方面（`lilt-ui` 界面/样式）的更改外，任何更改提交前必须运行并全部通过 `cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings` 与 `cargo deny check`（在 `lilt/` 目录下使用 `.tools` 工具链，依赖 `lilt/deny.toml`）；任一项失败不得提交。**上游告警例外**：仅由上游第三方依赖产生的 warning（如 `cargo deny` 的依赖重复版本 `duplicate` 等）可作为例外如实记录、不阻塞提交；本仓库自身代码的 warning/错误不可例外。
- **发行标签描述约定**：tag 描述只列本版本的「功能更新」「Bug 修复」两个板块；内容以自上一个发行 tag 以来的 commit 为准；没有内容的板块写“无”，不要把之前版本的描述带入新版本。
- **版本迭代规则（2027-01-02 起）**：新功能发布使用 `-alpha.N`，只修 bug 的发布使用 `-beta.N`。进入新的功能周期时把版本号第三段 +1 并从 `alpha.1` 开始（如 `0.4.2-beta3` → `0.4.3-alpha.1`）；同一周期继续发新功能只递增 `alpha.N`；进入修复阶段后沿用当前第三段版本号，从 `beta.1` 起递增（如 `0.4.3-beta.1`）；`beta` 之后若再新增功能，第三段 +1 并重新从 `alpha.1` 开始。tag 名使用 `v<version>`，必须与 `lilt/Bern.toml`、CI/本地打包默认版本和发布说明一致；含新功能的发布不得只标 beta，仅修 bug 的发布不得标 alpha。

## 2027-01-02 从历史归档恢复未完成 TODO 项（仅文档，未重建/未验证）

**新增功能**
- 无。

**修复**
- [FIX-122] FIX-119 归档时把仍有效的未完成项一并移入 `docs/HISTORY.md`，当前 `TODO.md` 主清单缺失（用户看到 Cargo 提示 `bern-ffi` 0.7.4 → 0.8.1 但 TODO 无此项） → 审计 `docs/HISTORY.md` 的 TODO 历史记录（第四、六节）中所有 `- [ ]` 项：把 **Bern 0.7.4 → 0.8.1 评估**、**target-lexicon 0.13.6 说明**、**P3 内嵌封面按需提取**、**Android Developer Verification 注册**、**Android 签名与 Play App Signing 规划**、**Android 更新渠道真机验证**、**视频平台收藏夹不进入我喜欢（Android 真机剩余）**、**打开方式详细信息视图封面**恢复到当前 `TODO.md`（Bern/target-lexicon 新增 F. 依赖升级待评估）；Ed25519 更新签名已在 D 段不重复。其余历史 `[~]` 多为当时验证口径/边界记录或已被后续版本替代；更早的 v0.3.1 ZIP 许可证声明、文本输入圆角复核、ADR Phase 2–5 与旧网易云后续清单未恢复。影响范围：`TODO.md`、`AGENTS.md`；验证口径：仅文档审计，未改代码、未跑构建测试，不改变本次 beta 产物。

## 2027-01-02 发布 v0.4.3-beta.1（已发布；CI run 53298861307 全平台成功）

**新增功能**
- 无。

**修复**
- 无（发布准备：应用版本、GitHub Actions 默认版本与发布说明、本地打包脚本默认标签统一升至 `0.4.3-beta.1`；`docs/BETA-RELEASE.md` 改为 beta.1 记录；Android versionCode 按脚本规则为 403201；FIX-120 的静态模拟预览已生成到 `vibe_images/`，用户已确认方案 A（统一高度与样式、宽度随文字；下载/升级按钮复用 `qualitychip` + `plain` capsule Button，未改后端逻辑），随本次发布提交并打 tag）。

本轮整体验证：FIX-116–121 与发布准备后离线 workspace **308 passed / 6 ignored**，fmt/clippy/deny 与双端 `bern check` 通过；GitHub Actions run [`53298861307`](https://github.com/houmu05/sulafat/actions/runs/53298861307) 全平台成功并由 release job 创建 GitHub prerelease `v0.4.3-beta.1`（2027-01-02 20:58 Asia/Shanghai）；发布后本地复核 APK `versionCode=403201`、`versionName=0.4.3-beta.1`，SHA-256 与发布 `.sha256` 一致；未在本地重跑 Windows release 打包、未安装到真机。

## 2027-01-02 首个正式版前：下载音质升级与更新路径加固（单测/静态检查通过；原生/真机未验证；UI 预览待确认）

**新增功能**
- 无。

**修复**
- [FIX-120] 已下载在线歌曲不记录音质，低音质下载后把在线音质切高仍隐藏下载按钮并以 `already_downloaded` 拒绝重复下载 → `LocalOnlineLink` 增加 `actual_quality`/`requested_quality`（serde 默认兼容旧 state），`Snapshot` 增加 `current_upgrade_available`；新增 `online_quality_rank`（standard<higher<exhigh<lossless<hires，未知=0）与下载满足判定：实际音质达到选中档位，或已按不低于当前选中的档位请求过（插件会员上限导致的降级），避免免费账号反复“升级”的死循环；`download_current` 只在满足时拒绝；新下载成功并写入后才按同插件+remote id 清理 rank 不高于新文件且标记为已知下载的旧文件（桌面经 `remove_duplicate_file` 移入回收站，Android SAF 在 UI 确认后永久删除），清理失败保留旧文件并写入提示；旧记录无音质字段允许重下一次但**不自动删除旧文件**（旧链接也可能是收藏同步建立的用户原始本地文件关联，避免误删）；`set_online_quality` 后刷新。`lilt-ui` 桌面/堆叠/紧凑三处按钮在 `current_upgrade_available` 时显示“升级音质”，Android 先弹不可恢复确认；下载/升级按钮复用 `qualitychip` 容器与 `plain` capsule Button，高度、底色与 accent 前景色和音质胶囊一致，图标+文字居中。影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 3 个并改写 1 个后端单测，覆盖低→高升级、高→低仍隐藏、不同插件隔离、旧文件缺失、替换候选排除未知/更高/其他插件、旧无音质记录保留与降级封顶不循环；仅单测、fmt/clippy/deny、双端 `bern check`，**未做真实插件下载、未构建运行原生窗口、未构建 APK 或 Android 真机验证**。与用户确认项的偏差：旧无音质记录不自动替换/删除、插件降级按请求档位视为已满足，均出于避免误删和数据/体验退化的安全考虑。**UI 静态模拟预览已生成（`vibe_images/sulafat-android-upgrade-quality-button-preview.png`、`vibe_images/sulafat-android-upgrade-quality-confirm-preview.png`，基于实际截图合成、非实机图），待用户确认后提交**。
- [FIX-121] 更新下载路径直接拼接 GitHub release 的 tag（去 `v` 后预发布段可含 `/` 与 `..`）和资产名，恶意或异常的更新元数据可让下载/安装路径逃逸 `<data>/updates` →新增 `is_safe_update_segment`（非空、≤128 字节、仅 ASCII 字母数字与 `.-_+`、不以 `.` 开头或结尾），`parse_release_info` 丢弃不安全版本与资产，`update_download_path` 改为返回 `Option<PathBuf>`，下载、`reconcile_pending_download` 和 `install_app_update` 对 `None` 直接拒绝并提示。影响范围：`lilt/lilt-backend/src/update.rs`、`lilt/lilt-backend/src/lib.rs`；验证口径：新增 2 个单测覆盖恶意 tag/资产过滤与路径拒绝，仅单测/静态检查，**未做真实更新下载**；这是路径层面的防御性加固，不等于发布者签名，Ed25519 更新元数据签名与 Windows 代码签名仍未实现。

本轮整体验证：离线 `cargo test --locked --offline --workspace` **308 passed / 6 ignored**（audio 7、backend 220 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（advisories/bans/licenses/sources ok，仅上游 duplicate 告警）通过；`bern check --target windows` 与 `--target android`（56 components / 3 windows）通过。未做原生窗口/Android 真机/真实在线下载验证；FIX-120 的 UI 预览待确认，当前工作树仍未提交（含此前 FIX-116–118 的未提交改动）。

## 2027-01-02 工作区整理与历史归档

**新增功能**
- 无。

**修复**
- [FIX-119] AGENTS.md 顶部累积了 54 个逐轮记录块（约 199 KB）、TODO.md 仍保留 2026-12-28 起的 61 个旧轮次块与旧“已发布基线”段，当前事实、当前任务与历史记录混在同一文件导致默认加载的上下文过大 → 把 AGENTS.md 中除当前未提交轮次（FIX-116–118）外的 53 个旧轮次块、TODO.md 中除当前轮次外的 61 个旧轮次块与“已发布基线（v0.4.1-alpha.5，2026-12-27）”段原样迁入 docs/HISTORY.md 新增的「五、AGENTS.md 逐轮更新记录（2026-12-29 至 2027-01-02 补归档）」与「六、TODO.md 历史记录（2026-12-28 至 2027-01-02 补归档）」；修正两处误留为 `+##` 的标题；更新 AGENTS.md §0/§9 的归档边界与索引，并把 §8.2 测试基线改为 §7 已记录的 303 passed / 6 ignored；刷新过时的 Bern 0.7.1 评估时点、重复歌曲移除口径与 TODO 当前任务中的版本/真机现状（影响范围：AGENTS.md、TODO.md、docs/HISTORY.md；验证口径：迁移前后逐块比对与 FIX/FEAT 编号计数一致、`git diff --check` 通过；仅文档整理，未改代码、未构建/测试）。

## 2027-01-02 Android 通知压低、已下载隐藏与 SAF 重复删除（单测/静态检查通过；Android 真机验证；UI 预览待确认）

**新增功能**
- 无。

**修复**
- [FIX-116] Android 通知/提示音抢占音频焦点时音乐直接暂停（真机 `dumpsys audio`：17:35:29 `com.android.systemui` 以 `GAIN_TRANSIENT` 请求后 `dev.lilt.player` 收到 `handleLoss` code -2；旧运行时对 `AUDIOFOCUS_LOSS_TRANSIENT` 与 `AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK` 都调用 `pause()`） → Bern Android 运行时对非通话/铃声模式下的 `-2`/`-3` 改为压低：新增 JNI `BernNative.liltAudioFocus(Boolean)`，`lilt-core` 保存 engine waker，在下一次 `wake` 通过 `Backend::set_audio_ducked` 把实际输出乘 0.3（`AUDIO_DUCK_FACTOR`，不改用户 `volume`、快照音量或持久化值）；`AUDIOFOCUS_GAIN`、释放、用户暂停/停止与切换曲目时还原；`AudioManager.mode` 为 `MODE_IN_CALL`/`MODE_IN_COMMUNICATION`/`MODE_RINGTONE` 时仍暂停并在焦点恢复后播放；补丁写入 `scripts/patch-android-runtime.py`，对生成的 `BernRuntime.kt` 幂等应用。影响范围：`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-core/src/lib.rs`、`scripts/patch-android-runtime.py`；验证口径：新增 `ducking_lowers_output_without_changing_the_saved_volume`，workspace 测试 **303 passed / 6 ignored**、fmt/clippy/deny、双端 `bern check`、Windows 与 Android cargo check 通过；Android release APK 确认导出 `Java_dev_bern_runtime_BernNative_liltAudioFocus` 并覆盖安装到 Redmi K70。真机用户确认带提示音通知时音乐保持播放；但本次抓到的 QQ 通知没有产生 `MediaFocusControl` 焦点请求（`dumpsys audio` 无 `USAGE_NOTIFICATION` 请求与 `handleLoss`），30% 压低量本身只有单测/代码路径验证，**未做声学测量或 -2/-3 焦点回调日志验证**。
- [FIX-117] 已下载的在线歌曲在正在播放页仍显示“下载”按钮，重复点击会再生成 `(1)` 文件（手机 `/sdcard/.Sulafat/Sulafat Download` 中“恭喜发财，原旋律且押韵的英文版！.m4a”与“ (1).m4a” SHA-256 均为 `bf0fc13c…`；`state.json` 只给未编号文件建立了 `local_online_links`） → `Snapshot` 新增 `current_downloaded`；后端按 `local_online_links` 中 `plugin_id + remote_id` 相同且本地文件仍存在（本地路径 `is_file`，SAF URI `bern::files::open`）判定当前在线曲目已下载，在加载当前曲目、下载完成、扫描、删除曲目与删除重复后刷新；`download_current` 以 `already_downloaded` 拒绝重复下载并写提示；`lilt-ui` 的桌面/堆叠/紧凑三处下载按钮仅在 `current_online && !current_downloaded` 时显示。影响范围：`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`lilt/lilt-ui/src/lib.rs`；验证口径：新增 `downloaded_online_track_hides_download_button_and_refuses_duplicate`（同插件+remote id 命中、不同插件不命中、删除文件后失效并拒绝重复）；离线 workspace 测试/静态检查与双端 `bern check` 通过；Android 真机播放 Bilibili 在线“恭喜发财，原旋律且押韵的英文版！”时正在播放页只显示“无损”与喜欢按钮、无下载按钮。**已知局限：本轮不记录下载时的音质；已下载低音质后即使把在线音质切高，按钮仍隐藏且 `download_current` 仍拒绝。音质感知升级（升级按钮、成功后替换旧文件、旧记录视为未知）已按用户确认写入 TODO FIX-120，尚未实现。**
- [FIX-118] Android SAF 曲库的重复歌曲只能保留、不能移除（`duplicates_removable` 对 Android 为 false，`trash::move_to_trash` 在 Android 直接返回不支持，`remove_duplicates` 只接受本地路径） → 新增 Android `trash::delete_saf_document`：经 `ndk_context` + JNI 调用 `DocumentsContract.deleteDocument(ContentResolver, Uri)`，失败时带 Java 异常文本；`remove_duplicates` 对 SAF URI 走该删除、本地文件继续系统回收站；Android 启用重复移除并删除被移除文件的 `local_online_links`，成功提示改为“已删除 N 个重复文件。”，Android 摘要与明细改为“可删除（可能无法恢复）”；`lilt-ui` 按钮改为“移除重复项”，Android 走两步确认：第一弹窗说明 SAF 删除可能无法恢复，确认“继续”后第二弹窗明确“可能无法从系统回收站恢复、不可撤销”，再点“永久删除”才执行；桌面仍保留原“移入回收站”确认。影响范围：`lilt/lilt-backend/{Cargo.toml,src/trash.rs,src/lib.rs}`、`lilt/lilt-ui/src/lib.rs`、`lilt/Cargo.lock`、`packaging/windows/glue-Cargo.lock`；验证口径：Android cargo check、APK 构建/安装通过；真机在 SAF `.Sulafat/Sulafat Download` 放入两份相同的 16 KB 测试 `Sulafat SAF delete test*.wav`（不动现有歌曲），存储页识别 1 组 1 个重复，两步确认后 `(1).wav` 被删除、未编号 WAV 保留，应用提示“已删除 1 个重复文件。”，随后手动删除保留测试文件并重扫；现有“恭喜发财 (1).m4a”与未编号文件未动。最终 APK 重建并安装，APK 内 `libbern_app.so` 已确认包含“可删除（可能无法恢复）”新文案；**最终包只改了摘要/明细文案，未重新放回测试文件重拍确认弹窗截图**。

**未改代码的取证**
- Android 入耳检测/耳机恢复：真机 Baseus Bowie M2s Pro 抓取 `adb logcat`、`dumpsys media_session`、`dumpsys audio`：四次取下耳机均收到 AVRCP `KEYCODE_MEDIA_PAUSE` 并暂停；前三次重新佩戴收到 `KEYCODE_MEDIA_PLAY` 后 Sulafat 请求音频焦点并恢复 `PLAYING`；第四次（18:34:04 暂停）直到 18:34:29 手动恢复前，系统没有收到任何 `MEDIA_PLAY`，也没有 `ACTION_AUDIO_BECOMING_NOISY` 或音频路由变化。本次失败不是 Sulafat 忽略播放键，而是耳机/系统没有发送恢复事件；按用户决定本次不改恢复逻辑，待换另一副耳机或检查 Baseus 入耳检测设置后复测。

本轮整体验证：离线 `cargo test --locked --offline --workspace` **303 passed / 6 ignored**（audio 7、backend 215 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，仅上游 duplicate 告警）、`bern check --target windows` / `--target android`（56 components / 3 windows）、Windows 与 Android `cargo check --locked --offline` 均通过。Android release APK 本地重建（`bern package --target android`，Bern 0.7.4，release 签名证书 SHA-256 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`，versionCode 403102）并 `adb install -r` 覆盖安装到 Redmi K70；补丁脚本对生成运行时应用两次幂等。UI 预览 `vibe_images/sulafat-android-download-hidden-preview.png`、`vibe_images/sulafat-android-saf-dedupe-confirm1-preview.png`、`vibe_images/sulafat-android-saf-dedupe-confirm2-preview.png` 为 19:37 安装的构建的实际 Android 截图（最终包仅改摘要/明细文案），**待用户确认后提交**；当前工作树未提交。

## 1. 硬约束与文档职责

- **唯一正式主线是 `lilt/`**：Rust 引擎 + Bern 0.7.4 生成的原生界面（WinUI 3 / XAML Islands），交付为不携带 Node.js、Chromium 或 WebView 的原生单二进制应用。
- 禁止用 Electron、Tauri/WebView2、PWA、Node 本地服务或 HTML 前端壳替代原生主线；旧 Node + Edge/Chrome 预览（原 `legacy-desktop/`）已移除，**不要重新接回构建或交付**。
- `.tools/` 是未入库的本工作区工具链（Rust / Cargo registry / Bern CLI / 短临时目录），是本地构建依赖，**不要删除**。实际工作区根目录是 `C:\Users\houmu\Documents\deepseek-harness\Player`（不是文档旧称“播放器”）。
- **路径长度硬约束（约 100 字节）**：启动/调试/打包原生应用时，**不要**把可执行文件、生成的 CLI、`LILT_DATA_DIR`、夹具库或 `TEMP`/`TMP` 放在长路径下。Bern IPC 套接字位于 `%TEMP%\bern-<16hex>\`，路径超过约 100 字节会导致实例启动后立即退出（exit 0、无控制通道）、`os error 10013` 或 CLI 报 `no running engine was found`；这不是应用崩溃。运行原生应用时统一把 stage、夹具和 `TEMP`/`TMP` 放到短 ASCII 目录（例如 `%LOCALAPPDATA%\Temp\sv`），启动后用随包 `bin\lilt.exe state` 确认实例存活。控件的套接字路径还追加 `\bern-<16hex>\<14hex>.windows.sock`，自定义 `BERN_IPC_DIR` / 短临时目录自身必须 ≤50 字节。
- **不要夸大能力**：Lua 支持只是 Lazer Lua API v1 的一个子集；Luau（mlua）不等价于 Lazer 使用的 Lua 5.3，不能称为“完整 Lazer 兼容”。只有经过真实原生构建、控件/UIA 操作或实测指标的项才可标 `[x]`；没做或没验证的写 `[~]`/`[ ]`，假设不得写成事实。
- **平台只保留通用接口，具体平台实现交给 Lua 插件**：登录（含二维码/Cookie）、收藏、歌词、取流、搜索等能力由插件 `describe` 声明与通用 operation 驱动；平台侧不得硬编码某个音乐平台的协议、URL 或网关优先级。新增能力先扩展通用接口与插件声明，再由各平台 Lua 插件实现。
- **闭源插件 `lazer.netease`（License: Private）不属于本项目，不得复制进仓库或打进发行 ZIP**；仓库不提供该插件的导入脚本、安装入口或回退支持，只维护 clean-room 的 `sulafat.netease`。
- **文档分工**：
  - `README.md`：人类向，只写项目级、相对稳定的定位与特点。不写当前测试版的特定环境与前提、某个 beta 才有的界面细节、版本验证摘要、工程实现、测试边界、发行产物或构建命令。
  - `AGENTS.md`（本文件）：AI 向的工程事实、能力/边界、构建测试基线与重启指引。
  - `TODO.md`：AI 向的任务列表（`[x]` 已实测、`[~]` 部分实现或缺验证、`[ ]` 未做）。
  - `docs/BETA-RELEASE.md`：当前版本验收记录；`docs/HISTORY.md`：历史逐轮记录归档（不默认加载）。

## 2. 当前版本基线（v0.4.3-beta.1，2027-01-02）

- 版本状态：`0.4.3-beta.1` 已发布（GitHub Actions run `53298861307` 全平台成功；Android versionCode 403201）；上一标签 `v0.4.3-alpha.2`（验收见 `docs/BETA-RELEASE.md`）；历史版本序列：`v0.4.3-alpha.1`、`v0.4.2-beta3`、`v0.4.2-beta2`、`v0.4.2-beta1`、`v0.4.2-alpha.3`、`v0.4.2-alpha.1`、`v0.4.1-alpha.8`、`v0.4.1-alpha.7`、`v0.4.1-alpha.6`、`v0.4.1-alpha.5`、`v0.4.1-alpha.4`、`v0.4.1-alpha.3`、`v0.4.1-alpha.2`、`v0.4.1-alpha`、`v0.3.4-rc1`、`v0.3.3`、`v0.3.2-beta.2`、`v0.3.2-beta.1`、`v0.3.1`、`v0.3.0-beta.6`。平台：Windows x64、Linux x86_64/arm64、Android arm64；工具链：rustc 1.100.1 / cargo 1.100.1 / Bern 0.7.4。
- 当前能力摘要：本地曲库扫描与两级缩略图、专辑聚类/分页、队列分页与拖拽排序、全量歌词跟随、歌词三层视觉状态（FEAT-029）、确定性每日专辑推荐（FEAT-030，四类板块补齐）与播放队列意图/持久化（FEAT-031）、本地缺失封面/歌词自动在线补全（FEAT-034）、系统“打开方式”/外部文件直接播放、Android SAF 媒体库与下载/导出文件夹选择（无所有文件访问权限）、音频输出流断开自动重建、Lua 插件管理（启用开关、卸载、网络授权、商店哈希校验、控制台）、外部 `sulafat.netease`/`sulafat.bilibili` 插件、在线播放边下边播与完整缓存秒开（FEAT-027）、在线流缓存治理/运行时可调配额与清理（FEAT-032/033）、按 Lua 来源分组的远程歌单同步与按需曲目缓存（FEAT-053）、远程歌单整单进入播放队列并在重启后保留（FIX-091）、按来源收起远程歌单并记住折叠状态（FEAT-067）、Windows/Linux/Android 直连固定 IP + rustls HTTPS 与平台代理传输（FEAT-028/FIX-040）、显式 Fake-IP 策略与存储设置、导出错误日志到 SAF、独立更新模块（FEAT-062/063：应用与 Lua 插件两套独立更新策略、默认自动检查且每 24 小时最多一次、手动安装/自动下载需确认、SHA-256 校验、插件版本目录原子切换与启动失败回滚）、缓存治理（FEAT-068/069/070、FIX-109/110/112/113/114/115：缩略图内存层与容量/磁盘 LRU、缓存目录迁移、内嵌封面 7 天孤儿回收、在线原图 128 MiB LRU 与缺失重拉、SHA-256 键与元数据索引）、Android 通知瞬态焦点压低（FIX-116）、已下载在线曲目隐藏下载并拒绝重复下载（FIX-117）、Android SAF 重复歌曲两步确认删除（FIX-118）、已下载音质记录与低音质→高音质升级（FIX-120，单测/静态检查，UI 预览待确认）、更新包路径段校验（FIX-121）。
- 发行包由 `.github/workflows/multiplatform-beta.yml` 构建并发布到 GitHub Releases；本地 `artifacts/release/` 只是未入库暂存，可随时清理。

## 3. 架构与工程实现

### 3.1 工作区与主要组件

```text
Player/
├─ README.md                  人类向：项目介绍与特点
├─ AGENTS.md                  AI 向：工程实现、边界、构建测试基线（本文件）
├─ TODO.md                    AI 向：当前任务清单与下一步
├─ LICENSE                    GPL-3.0-or-later 官方 GPLv3 全文
├─ scripts/build-windows-beta.ps1   原生测试版构建/冒烟/打包脚本
├─ lilt/                      唯一正式主线（Rust + Bern）
│  ├─ Bern.toml               应用元数据、默认系统主题、IPC 通道、图标与资源
│  ├─ assets/sulafat.png      Sulafat 图标（V2 dark 1024 源图）
│  ├─ lilt-protocol/          页面、曲目、专辑、艺术家、歌单、队列、歌词、色板状态与命令契约
│  ├─ lilt-backend/           共享权威后端：扫描、封面/歌词/色板、搜索、收藏、歌单、队列、推荐、流缓存、音频控制、Lua 运行时
│  ├─ lilt-core/              Bern 协议适配层：缓存 Snapshot、发布 BackendEvent、转发命令
│  ├─ lilt-ui/                Sulafat 设计的 Bern 原生界面（56 个组件 / 3 个窗口）
│  └─ crates/                 lilt-domain / lilt-audio / lilt-lua（Lazer 风格运行时）
├─ examples/plugins/          Lua 插件示例（manifest.json + entry.lua）与接入边界说明
├─ docs/                      架构、当前版本验收、历史归档、Lua 参考、UI 规划、网易云插件文档
├─ artifacts/                 产品展示图（只放 README/发行页展示用图；不放测试截图）
├─ licenses/                  Bern 与 Fluent 图标许可
└─ .github/workflows/         多平台 CI 构建与发布
```

### 3.2 共享后端、Snapshot 与事件

- `lilt-backend` 持有曲库/队列/播放/歌单/推荐/流缓存/Lua 运行时等全部可变状态；`lilt-core` 只做 Bern 协议适配。持久化仍是 Backend 独占写入的 `state.json`，**没有 SQLite**。
- `lilt-protocol` 的状态类型为 `#[state] Snapshot`，含 `backend_revision: i64`；适配层在命令或 `wake` 后拉取新快照并生成 `BackendEvent::SnapshotPublished { revision }`。CLI `state` 外层 `revision` 是 Bern 自身快照发布计数；`values.backend_revision` 是共享后端的权威修订号（首次 `wake` 初始化持久化、音频 worker 与扫描计划，初始 `backend_revision` 可比 Bern 外层高一位）。前后端仍在同一原生进程内，事件是进程内日志。
- **系统“打开方式”/外部文件（FEAT-016）**：`lilt/Bern.toml` 的 `[[app.opens]]` 声明 `.flac/.mp3/.wav/.ogg/.oga/.m4a/.aac`；Windows 由 `setup.exe` 写入 `OpenWithProgids`/`Capabilities\FileAssociations` 与右键菜单。引擎在 `LiltEngine::wake()` 调 `bern::files::take_opened()`，经 `bern::files::file_path()` 转本地路径后调 `Backend::open_files`（只接受 `AUDIO_EXTENSIONS` 中存在的文件，加入会话 `opened_tracks`、替换队列并播放、跳转正在播放页）；`file:` 之外的 URL（如 Android `content:`）被忽略。

### 3.3 Lua 插件运行时（Lazer 风格子集）

- **清单/包**：Lazer schema 1 风格字段；**目录加载**，校验文件类型/数量（256）/大小（8 MiB 总量、2 MiB 单文件）/路径（200 字符）/软链接；允许包内 Lua 模块与文本资源；**不含 ZIP 安装器**。
- **运行时**：入口只执行一次，返回 `{ call = function(operation, args) ... end }`；每插件独立 Luau VM；默认 250,000 预算单位（每回调 interrupt 计 1）+ 40s 墙钟 + 64 MiB 内存，超时后惰性重建 VM 并保留 storage/log；数据边界拒绝函数、非法键、NaN、超深嵌套与超表。FIX-102 起同一 data_dir 的多个 VM（后台 worker）共享进程内存储状态与锁，读/写/清空在锁内重读 `storage.json` 并合并（唯一临时文件原子替换），新 VM 可见最新登录值；`data_dir=None` 保持独立内存。
- **宿主限流（FEAT-065）**：`rate_limit.rs` 按 `manifest.id` 限制并发（默认 4）与令牌桶速率（容量 16、8 次/秒，单次有界等待 2000ms，`LILT_PLUGIN_HTTP_*` 环境变量可覆盖），接入 `host.http`、`PluginRuntime::download_media` 与 `download_media_stream_for_plugin`；指标 `PluginRateLimitMetrics { total_requests, rate_limit_waits, rate_limit_rejections, upstream_429_responses }` 经 `plugin_rate_limit_snapshot()` 暴露并写入诊断 `[host_rate_limit]`；限流拒绝为 `PluginError::Network("plugin request rate limited…")`，已进入阻塞传输的请求无法瞬时中断。
- **离线 host**：`json/url/log/info/resource/storage/cookie/now/random_hex/sleep` 与 `crypto`（md5、sha1、sha256、hmac、AES-128/192/256 CBC+ECB + PKCS7、`rsa_modpow`、base64、xor、zlib）。
- **受限网络 host**：`host.http` 仅 `https://`，按 manifest `permissions.network` 匹配 host+port 白名单，敏感头（Cookie/Authorization/X-Api-Key 等）仅发往首个显式网络主机所属 registrable domain，跨域剥离；公网后缀表覆盖常见 gTLD/两级 ccTLD 与免费托管域；DNS 一次解析并校验全部地址（默认拒绝非公网，Fake-IP 采用显式策略：存储页开关放行 198.18.0.0/15，或 `LILT_FAKE_IP_POLICY=deny|configured|allow_all` + `LILT_FAKE_IP_RANGES` 配置 CIDR；回环/私网/链路本地/CGNAT 始终拒绝）；直连时用已验证的固定 IP 建 TCP + rustls（Windows 系统 ROOT 证书库 / Android 系统 cacerts / Linux 系统 CA bundle），以原始域名做 SNI 与主机名校验；Windows/Android 检测到静态系统代理/PAC 时走 WinHTTP/HttpURLConnection（代理端解析域名，仍执行白名单、URL 校验与本地地址预检）；禁自动重定向；请求体 2 MiB / 响应体 8 MiB；过滤头并拒绝 CRLF 注入；单次 40s 预算 + 30s 接收超时。`download_media` 是仅后端可用的受限下载入口（持久缓存准入上限 48 MiB、传输硬上限 512 MiB，下载流式写文件），支持流式回调 `download_media_stream_for_plugin(plugin_id, …)`（旧 `download_media_stream` 不限额兼容）；`app_https_get` 仅访问应用固定域名（`api.github.com`/`raw.githubusercontent.com`），同样执行 DNS 预检。
- **仍未实现**：ZIP 安装器、socket/WebSocket/timer/player/UI/data 授权、`host.add_setting`、KRC 解密；`search/lyrics/stream` 之外的写入类 provider 操作未接 UI。`scan_plugins` 在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`。
- 参考取证与差距见 [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。

### 3.4 网易云/哔哩哔哩等外部插件接入

- **外部 clean-room 网关（不随 Sulafat 分发）**：`sulafat.netease`（provider `netease`，v0.2.1）与 `sulafat.bilibili`（provider `bilibili`，v0.1.1）位于独立仓库 `houmu05/sulafat-plugins`，本机工作区同级目录 `../sulafat-plugins`。Sulafat 仓库不内嵌/自动安装任何插件；用户把插件文件夹复制到 `%LOCALAPPDATA%\Lilt\plugins\`（或 `LILT_DATA_DIR/plugins/...`）后，在设置→Lua 插件启用总开关、重载并打开单插件开关。平台侧不硬编码平台协议/网关优先级：登录方式与能力按插件 `describe.providers[].auth` 声明，经 `gateway_supports_auth`/`account_gateway_index` 选择，多网关时账户页提供“登录平台”胶囊（FEAT-013/024）。插件商店经 GitHub tree/raw 列表安装（路径/扩展名/大小/ID 校验+原子替换）。`sulafat.bilibili` v0.1.1 声明 `favorites-as-playlists`：默认收藏夹与自定义收藏夹都通过 `playlists`/`playlistSongs` 作为远程歌单，默认收藏夹保留原名且不再进入「我喜欢」。
- **闭源 Lazer 插件**：`lazer.netease` 1.3.8 为闭源 `Private`，不属于本项目，不得入库、不得进发行 ZIP；仓库不提供其导入脚本、安装入口或回退选择，发行包不再含 `tools/install-lazer-netease.ps1`。
- **音质与会员**：`sulafat.netease` 的 `describe()` 暴露 `qualities = { levels, labels, default: "exhigh", caps: { free: "higher", vip: "lossless", svip: "hires" } }`；会员由 `vip_info_v2` 按 `expireTime > now` 判定（`vipType=110` 黑胶 VIP 兜底），stream 请求封顶并按 cap→低逐级回退，`freeTrialInfo` 返回错误码 70。应用协议 `OnlineQuality`（Standard/Higher/Exhigh/Lossless/Hires）→ `Snapshot.online_quality` + `set_online_quality`，默认 `Exhigh`，设置→音频 `online_quality_picker`。
- **应用侧边界**：搜索页经插件搜索；只把规范化后的标题/歌手/专辑/时长/来源写入 `Snapshot.online_tracks`；播放走插件 `stream` + `<cache>/streams/<provider>/` 缓存（FEAT-032 治理；缓存上限可在设置→存储调整并清理）；在线封面缓存 `<cache>/covers/online_<id>.jpg` 并走色板提取；在线歌词取候选 `lrc` 交 `parse_lrc`。搜索状态与在线播放状态分别存于 `Snapshot.online_search_status` / `online_play_status`。在线搜索逐网关回传（`SearchGateway`/`SearchFinished`，按网关顺序累积），每网关 405/429/5xx/超时退避重试且可取消（FEAT-066/FIX-105）；同插件重复结果按 `plugin_id + remote_id` 去重，跨来源/不同 remote id 保留并用 `OnlineTrackRow.group_label` 提示相似组（FIX-107）；搜索/艺术家/本地补全/在线专辑 worker 均可取消，`clear_online_results`/切歌会取消令牌，搜索/艺术家/本地补全由 `FlightQueue` 单作用域 single-flight 限制为单 runner（FIX-103）；播放附属媒体获取在封面/歌词阶段检查取消，切歌后不再请求或写封面（FIX-104）。在线专辑解析按标题+艺术家 → 标题回退（真实插件采样 FIX-108），曲目先回填、封面由 `download_online_album_cover` 单独后台下载并经 `AlbumCover` 事件回填（FIX-106）。在线喜欢改为进入“我喜欢”页或会话刷新时按需同步（100/页翻页、页间 400ms、限流退避重试）；声明 `favorites-as-playlists` 的网关不参与该同步或本地喜欢写回，其旧在线喜欢缓存会在下次同步时清理，未声明能力的来源保持原行为（`sulafat.bilibili` v0.1.1 已声明）。本地曲目缺封面/歌词/翻译时经插件严格匹配（仅歌曲类搜索，精确标题优先、歌手冲突或时长差 >10s 拒绝）自动补全并缓存到 `<cache>/covers/online_local_*` 与 `<cache>/lyrics/online_local_*.json`，关闭 Lua 后隐藏；FIX-097 起按未满足需求逐个网关继续，后续网关只请求仍未满足且自身能提供的项。艺术家/在线专辑来源失败后，仅显式重新进入页面会重试（普通重建不重试）；查找 worker 的 panic 与线程启动失败会回传失败终态，插件重载/关闭 Lua 会清理 `lyrics_lookup_busy`。设置→账户页含二维码登录主卡片（`start_qr_login`/`cancel_qr_login`，约 2 秒轮询，状态 801/802/803/800/8821）、Cookie 备用卡片、检查会话/退出；`online_login` 只把 Cookie 转发给插件隔离 storage，不进入 Snapshot/事件/日志；`loginPassword/loginCaptcha/sendCaptcha/exportCookie` 已在插件内实现但未接界面。关闭 Lua/重载插件/切回本地搜索会清空在线结果；磁盘插件 storage 保留。
- **艺术家页在线聚合（FEAT-052）**：`open_artist(artist)` 打开艺术家页后，本地歌曲/专辑按 `artist_group_key` 匹配，同时后台对每个已启用的 search-capable 网关执行 `search`（`types: ["artists"]`）→ `artistSongs`/`artistAlbums` 分页（每页 100、各最多 10 页）→ 在线专辑卡点击后 `open_album` 走 `albumSongs` 分页；结果存入快照 `artist_online_status/has_artist_online_tracks/artist_online_tracks/has_artist_online_albums/artist_online_albums/detail_is_online/detail_online_status/has_detail_online_tracks/detail_online_tracks`，`AlbumCard` 新增 `online/source` 字段；在线歌曲播放沿用 `play_online_track`（按 `online_songs`→`artist_online_songs`→`online_album_songs` 查找）；搜索/插件重载/关闭 Lua 时由 `clear_online_results` 一并失效；艺术家页 UI 为横向滚动专辑条 + 本地/在线歌曲区（FEAT-052，用户已确认，`a291db8`）。

### 3.5 界面实现要点

- 播放模式：协议 `PlaybackMode` 写入 `Snapshot.play_mode`；`Shuffle → shuffle`、`RepeatOne → repeat.1`、`RepeatAll → repeat`、`Sequence → list.bullet`；默认模式 target 保留 `bar_mode`/`now_mode`/`settings_cycle_mode`，其他模式带后缀。圆角：`Button`/`IconButton` 基础 10，导航 11、卡片/设置 16、紧凑行 8、圆形播放 22。
- 动态强调色：解码当前封面→主色 HSL 归一化（饱和度 0.45–0.82、亮度 0.54–0.70）→ `accent`/`on_accent` 色板 → `WindowSet(palette:)`；无封面回退品牌 `#F0646C`。
- 布局档位：`[layouts] compact_below = 900`、`expanded_below = 1800`；桌面 `min_width: 1360`（恒走 expanded）、`min_height: 640`。compact（手机/窄窗）走 `mobile_shell`：页面滚动区 + 圆角迷你播放条 `mini_bar` + 悬浮 Dock `tab_bar` + `queue_sheet`（`BottomSheet`），各页有 compact 变体；FEAT-023 移动端改版含正在播放顶栏封面/歌词切换（`now_lyrics_view`、`now_show_lyrics`/`now_show_cover`）。medium 为 80px 图标导航栏。**compact 只有 `bern check` 编译校验，无真机实拍**。
- **正在播放页**：仅 `Page::NowPlaying` 时全幅主内容区，封面 `blur: 72` 铺底 + `surface.canvas` 0.72 遮罩 + `accent` 0.07 薄染；expanded 左列 400 宽封面/信息/控制，右列 600 宽大字歌词；medium/compact 为单列；无当前曲分支也保留 `ScrollView`。底栏 `bar_open_now` 封面入口进入正在播放页。
- **歌词（FEAT-029，预览已确认）**：`LyricLine.distance`（0 当前、±1 上下句、其余）、`set_lyrics_browsing(browsing)`/`follow_lyrics()`；后端手动滚动暂停跟随、结束 3 秒冷却后自动恢复并重新居中；UI 整行按层级 `opacity` 平滑过渡（1.0/0.75/0.42），当前行 secondary/accent 双层交叉淡入 + `lit` 逐字填充；四个 `ScrollView` 使用 `scroll_to`/`scroll_key`/`anchor: 0.5`/`browsing` 平滑居中。
- **空歌词状态（FEAT-059，已确认并提交）**：`Snapshot.lyrics_lookup_busy` 表示当前曲目缺词且本地/在线补全仍在进行；`Snapshot.lyrics_instrumental` 表示歌词源通过 Lua `lyrics` 候选的 `pureMusic: true` 明确标记纯音乐（`OnlineLyric.instrumental` 随本地歌词缓存 JSON 持久化）。正在播放页空歌词区按“查找中（正在查找歌词）→ 纯音乐（请欣赏~）→ 未找到歌词（副标题显示具体 `lyric_note`）”显示，不再固定写“正在查找”；compact 布局仍只显示封面。`sulafat.netease` 的 `pureMusic`/`nolyric` 与 `sulafat.bilibili` 的 LRCLIB `instrumental` 已改为返回 `{ pureMusic = true }`，需更新已安装插件副本后生效。
- **首页推荐（FEAT-030）**：四张封面拼图式推荐卡片（近期常听/重温经典/你的收藏/探索发现），`play_recommendation_group(category)` 播放该组专辑并记 `QueueOrigin::Recommendation`；旧 Hero 与每日推荐 8 首已移除（Hero 字段保留在协议/后端）。
- **设置与关于页**：设置总览两列卡片 + 分组页；外观页含外观模式、无边框窗口开关 `borderless_window_toggle`、退出最小化 `minimize_on_exit_toggle`（Android 隐藏）；音频页音量/在线音质/播放模式/音频输出；存储页目录选择（Android 为 SAF 文件夹选择 `pick_folder` + `rescan_folder_android`，另可设 SAF「下载与缓存导出文件夹」供下载与日志导出；桌面输入路径）+ 在线缓存上限 Picker/占用文案/清理在线缓存 + Fake-IP 代理开关；Lua 插件页含总开关、每插件开关/网络授权按钮/卸载、插件商店（Git blob SHA-1 校验）与 Lua 控制台（`/help`、`/clear`、`/logs`，输入上限 64 KiB）；关于页仅保留标题、版本、平台行与导出错误日志（Android 写入 SAF 文件夹），不显示更新入口或状态；设置→更新页（`SettingsSection::Updates`）由软件更新与 Lua 插件更新两张独立卡片组成（`app_update_*`/`plugin_update_*` 状态与四个开关、检查/下载/安装/更新按钮、Release Notes 与仓库链接），更新逻辑全部在 `lilt-backend/src/update.rs`/`plugin_versions.rs`，UI 只发命令。无边框窗口 `chrome: borderless` + `window_titlebar` + 窗口控制（最小化/最大化/关闭）与 `exit_prompt` 询问窗；正在播放页本地曲目隐藏下载按钮，列表行尾部收藏/更多按钮使用固定宽度列。
- 搜索框 `TextInput` 仍是 Bern 原生默认小圆角（Bern 0.7.4 仍无圆角属性，用户选择保持跨平台一致）。
- **DSL 坑（Bern 0.7.1 时记录，升级 0.7.4 后未逐条复核）**：`width: fill` 仅 Button 支持（Column/Row 报错）、`ScrollView` 没有 `height`（用 `Stack(height:)` 包）、元素语法是 `{ children } => action`、同一控件在 `Adaptive` 两个分支可复用 id 但普通 `if` 分支内不可、`pick:` 必须绑定 `MediaSource` 会话草稿字段、行内 `Switch` 需 `label_hidden: true`（Android 上否则渲染全宽行）、图标必须在 WinUI 图标集内（`terminal` 不存在，用 `keyboard`）、flyout 最小宽度 240 DIP。

### 3.6 数据目录与环境变量

- 数据目录：桌面 `%LOCALAPPDATA%\Lilt`；非 Windows 依次 `XDG_DATA_HOME/lilt`、`$HOME/.local/share/lilt`、`.lilt-data`；Android `external_files_dir()/lilt`；`LILT_DATA_DIR` 始终优先并重定向整个目录；`LILT_LIBRARY_DIR` 覆盖默认音乐文件夹，非 Android 默认音乐文件夹按 `XDG_MUSIC_DIR` → `user-dirs.dirs` 的 `XDG_MUSIC_DIR` → `$HOME/Music` 解析并优先已存在目录（Linux 本地化目录与 Flatpak `xdg-music` 授权）。
- 目录内容：`state.json`（收藏/加入与收藏时间/最近播放/歌单/远程歌单与来源状态 `remote_playlists`/`remote_playlist_sources`/已收起的远程歌单来源 `collapsed_remote_playlist_sources`/音量/外观/在线音质/播放模式/队列 `queue_tracks/queue_origins/queue_current/play_mode/queue_touched_at`/上次扫描文件夹/插件开关与网络授权/账户网关/退出最小化/无边框窗口/在线缓存上限 `cache_limit_mb`/缩略图缓存上限 `thumb_cache_limit_mb`/Android SAF 下载文件夹 `download_folder`/Fake-IP 开关 `allow_fake_ip`/保留重复哈希 `kept_duplicate_hashes` 等；临时文件同步后原子替换，解析失败备份 `state.json.corrupt-*`）、`recommendation.json`（确定性每日推荐与曝光历史，不写 SQLite）、`diagnostics.report.txt`（导出错误日志；Android 成功导出到 SAF 时删除应用目录临时副本）、`plugins/`、`plugin_data/<id>/storage.json`、`lua.enabled`。
- **可再生缓存目录（FIX-056/FIX-112）**：`cache_root()` 优先 `bern::storage::cache_dir()`（Android 为应用内部 cache 目录，系统备份/换机迁移排除；Linux `$XDG_CACHE_HOME/dev.lilt.player`、Windows `%LOCALAPPDATA%\dev.lilt.player\Cache`），`LILT_DATA_DIR` 重定向时落在 `<data>/cache`；其中含 `streams/<provider>/<request-key>.<variant-key>.<suffix>` + sidecar `.meta`（FEAT-032/033：SHA-256 稳定键、状态 Writing/Complete/Invalid、默认配额桌面 512 MiB / Android 256 MiB 可在设置调整（256 MB–4 GB）、LRU、租约、取消、启动恢复清理，跳过 `streams/saf`）、`spool/<provider>/<nonce>.<suffix>`（非持久化临时）、`streams/saf/`（Android SAF 播放缓存）、`covers/`（FIX-112 迁入；原图：`<64位hex SHA-256>.<ext>` 内嵌封面（FIX-115；旧 16 位 hex 文件由孤儿账本在 7 天后回收）、`online_<id>.<ext>`、`online_local_<64hex>.<ext>`、`artist_online_<64hex>.<ext>`、`online_album_<64hex>.<ext>`；在线原图由 FEAT-070/FIX-114 的 `covers/cover-index.json` 索引与独立 128 MiB LRU（96 MiB 触发/80 MiB 目标，`LILT_ONLINE_COVER_CACHE_LIMIT_MB` 可覆盖）管理，当前视图/播放封面保护，缺失按 60 秒冷却重拉；`covers/cover-orphans.json` 记录内嵌封面孤儿首次发现时间，默认 7 天后回收）、`covers/thumbs/{384,768}/<key>.png`（FIX-109/110：默认磁盘容量 64 MiB、48 MiB 触发、40 MiB 清理目标，按最近使用时间淘汰，设置→存储可选 32/64/128/256 MB，`LILT_THUMB_CACHE_LIMIT_MB` 可覆盖；另有 16 MiB 内存 LRU（低水位 8 MiB），经 `lilt-thumb:` served URL 供 `Image` 内存解码）、`lyrics/online_local_<64hex>.json`（FIX-112 迁入，FIX-115 键改为长度前缀 SHA-256；本地曲目在线补全歌词）。启动时 `migrate_legacy_cache_dirs` 删除旧 `<data>/streams`、`spool`、`covers`、`lyrics`（FIX-112 不迁移旧缓存；内嵌封面由扫描重建、在线封面/歌词联网重新拉取）；缓存文件被系统清理后 lookup/prepare/clear/LRU 会回收失效条目并归零账目。
- **Android SAF**：通过系统文件夹选择器（`content://.../tree/...`，自动 `takePersistableUriPermission`）选择媒体库，无需 `all_files_access`/`MANAGE_EXTERNAL_STORAGE`：`LiltDraft.picked_folder: MediaSource` 经 `Button(pick:, files: "folder")` 返回，动作 `scan_document(folder: MediaSource)` 进入 `begin_scan`；tree URI 持久化在 `state.json` 的 `library_folder`；扫描用 `bern::files::walk` + `bern::files::open` 交给 lofty，播放时 `materialize_document` 流式复制到 `<cache>/streams/saf/<hash>.<ext>`；SAF 下载导出暂不支持。设置/首页文案用快照 `platform_label` 与运行时 `data_dir`。
- **曲库分类目录（FEAT-058/FIX-080）**：桌面（Windows/Linux）与 Android SAF 的曲库根目录统一创建 `Logs/`、`Sulafat Download/`、`Local Music/`、`Lyrics/`；桌面在线下载写入 `Sulafat Download/`，下载歌词与本地曲目在线歌词补全写入 `Lyrics/<歌手 - 歌名>.lrc`（同名跳过；桌面原子写、Android SAF 导出），日志导出写 `Logs/`；旧 `Sulafat Downloads/`（旧版目录名）自动安全合并（桌面在扫描时；Android 由 `scripts/patch-android-runtime.py` 的 `exportPath` 补丁在导出 `Sulafat Download` 时用 `DocumentContract.moveDocument`），同内容去重、异内容编号 `(2)`、不覆盖，旧目录清空后移除；桌面与 Android SAF 扫描都会从 `Lyrics/` 按音频 stem、去编号 stem、元数据名称关联 LRC（不再只认同目录同名）。
- Lua `storage` 按插件隔离、1 MiB 上限；未声明 permission 时读静默、写报错。

### 3.7 许可证

- **项目许可**：除 `licenses/` 与其它另有声明的第三方材料外，Sulafat / 天琴原创代码与文档采用 **GPL-3.0-or-later**（SPDX 统一写 `GPL-3.0-or-later`，不要写成 `GPL-3.0`/`GPL-3.0+`/`GPL-3.0-only`）。根 `LICENSE` 是 GNU GPL v3 官方全文（35,149 字节）。
- `lilt/Cargo.toml` `[workspace.package]` 设 `license = "GPL-3.0-or-later"`，7 个自有成员包继承并保持 `publish = false`；Bern 0.7.1 时核对的 `Bern.toml` schema 没有 `license` 字段（升级 0.7.4 后未复核），不要往 `[app]` 塞未知键。
- 第三方保持原许可（`licenses/*`、`THIRD-PARTY-NOTICES.md` 等）；闭源 `lazer.netease` 不复制进仓库或发行包。

## 4. 当前本地能力

- **本地曲库**：扫描“音乐”文件夹或任意文件夹，支持 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；读取标题、艺术家、专辑、时长、采样率、位深、曲目号与年份；中文拼音全拼/首字母搜索；分页（50 首/页、专辑与艺术家 30 张/页）；两级缩略图 384/768px 后台缓存（默认磁盘 64 MiB、48 MiB 触发/40 MiB 目标 LRU，16 MiB 内存层低水位 8 MiB，容量可在设置→存储调整，2～4 个解码 worker）；同大小文件按 SHA-256 检测内容相同的重复歌曲并在设置→存储保留或移除（桌面移入系统回收站，Android SAF 经两步确认永久删除）。
- **本地封面与歌词**：内嵌封面缓存、同名 `.lrc`/内嵌歌词（多时间戳、逐字标签清理、UTF-8/UTF-16 BOM）；三层视觉状态与居中滚动跟随（FEAT-029）。
- **推荐与队列**：确定性每日 8 张专辑推荐（四类各 2 张，本地行为评分 + 队列意图，`recommendation.json` 持久化）；队列来源 `QueueOrigin` 与跨会话持久化（FEAT-030/031）。
- **我喜欢与最近播放**：收藏持久化、最近播放去重、完整播放度记录。
- **在线能力**：外部插件提供搜索/歌词/取流/音质选择/二维码与 Cookie 登录；边下边播（约 10 秒预缓冲）与完整缓存秒开 + FEAT-032 流缓存治理；Linux HTTPS / Android JNI HTTPS。
- **Lua 插件**：设置→Lua 插件含启用开关、重载、网络授权、商店、控制台、卸载；示例在 [`examples/plugins`](examples/plugins)。

## 5. 当前边界与未验证（v0.4.3-beta.1）

- **在线能力依赖外部插件**：应用默认不随包分发任何在线插件；纯本地模式不发起在线请求；本地与在线结果未做统一来源去重/排序（在线搜索内部才做同插件 remote_id 去重与相似组提示）；写入类操作（歌单增删改/收藏/评论/推荐等）仍只暴露给插件，未接 UI，界面只接公开搜索、歌词、取流、登录与远程歌单只读同步。2027-01-02 第二、三批已接入共享存储、宿主插件级限流/指标、取消令牌与 `FlightQueue` 单 runner、逐网关搜索回传/重试、专辑曲目/封面解耦、搜索去重分组与真实插件查询顺序采样（FEAT-065/066、FIX-102..108），**仅单测、静态检查与 mock 预览验证，未原生窗口/Android/Linux 实测**；UI 分组提示预览 `vibe_images/sulafat-online-search-grouping-preview.png` 为静态模拟渲染图（随 2027-01-02 提交并入）；阻塞中的 HTTP 请求无法瞬时中断（取消在下一个检查点生效，仍受平台超时约束）；限流拒绝未用真实 HTTP 429 端到端验证；真实采样显示 `sulafat.bilibili` 的 `search` 不支持 `types=["albums"]`，其在线专辑解析无解（属外部插件）；本地补全与艺术家/专辑网关仍是单任务内串行，未启用有界并发。
- **登录与凭据**：真实二维码扫码端到端登录与会话识别未做完整联网实测；VIP/SVIP 音质提升仅由插件层联网探针验证，应用内下载/播放页未重新点击复查；短信/密码/导出 Cookie 未接界面。
- **流缓存与在线播放**：FEAT-032 的 `stream_cache` 仅单测与编译验证，**未在原生窗口/真实在线音源实测**首播、缓存秒开、切歌取消、配额驱逐、租约释放删除时序与 Android `statvfs`/文件句柄；未重跑 `bern check` 与 release 打包；FIX-056 将 `streams`/`spool`/`streams/saf` 迁至平台缓存目录并清理旧目录，FIX-057 拆分持久准入 48 MiB/传输硬上限 512 MiB、FIX-058 补齐 ETag/Last-Modified/`If-Range` 续传校验，均未在真实长曲/断流注入或 Android 真机验证。在线曲目不跨重启续播、不参与本地搜索/本地歌单（仅远程歌单缓存元数据与曲目引用）；seek 到未下载位置等待顺序下载（无 Range 续传）；降级音质需 resolve 后按 `(requested,actual,suffix)` 精确复用；快路径仅接受 `actual_quality==requested_quality`。
- **外部文件打开（FEAT-016）**：需重新安装新版本 `setup.exe` 才会写入文件关联（便携 ZIP 不注册）；只消费 `file:` URL（Android `content:` 未接入）；外部文件仅会话保留；未做原生安装/点击实测。
- **歌词视觉状态（FEAT-029，预览已确认）**：仅单测、`cargo check`/双端 `bern check`、Windows release 构建与静态预览图 `vibe_images/sulafat-now-playing-lyrics-states-preview.png` 验证，**未在原生窗口/Android 真机实测滚动动画、暂停恢复与布局**。
- **网络与平台**：`host.http` 直连为固定 IP + rustls（Windows 系统 ROOT 证书库 / Android `cacerts` / Linux 系统 CA bundle），Windows/Android 静态系统代理或 PAC 时走 WinHTTP/HttpURLConnection（代理端解析域名，属信任边界；Windows proxy bypass 仍可能导致平台直连）；Fake-IP 默认拒绝，需在设置→存储打开 198.18.0.0/15 或通过 `LILT_FAKE_IP_POLICY`/`LILT_FAKE_IP_RANGES` 显式配置；Linux 传输仅在 WSL 单测/live 与 Windows 本机 live 冒烟验证，**未在 Linux 桌面应用内构建与播放实测**，且 Linux 仍不支持 `HTTPS_PROXY`；Android 直连 rustls 与 JNI `ProxySelector` 检测只通过编译校验，**未真机实测**。
- **Android / 真机未验证**：`bern check --target android` 与 Android Rust check 通过、无 `MANAGE_EXTERNAL_STORAGE`，但真机/模拟器安装、竖屏 compact 布局、系统返回手势、SAF 文件夹选择/持久授权/递归扫描/播放缓存/下载与日志导出（只有 `file://` 替身单测与编译校验）、音频输出流断开自动重建、在线 JNI/rustls 传输与登录同步均**未真机实跑**；Android `content:` URI 的外部打开未接入；「我喜欢」行布局修复、Fake-IP 开关、存储页新增控件与「重复歌曲」面板**待预览确认**；Android 去重已支持 SAF 删除（FIX-118，两步确认、可能不可恢复；真机验证见顶部 2027-01-02 记录）；FIX-116/117/118 的 Android 真机构建与验证见同一条顶部记录。
- **重复歌曲去重边界**：扫描仅对同大小文件计算 SHA-256（先按大小分组）；保留决策按内容哈希持久化在 `state.json` 的 `kept_duplicate_hashes`；Windows 隔离实例已用 CLI 实测 `SHFileOperationW` 回收站移动成功，UI 确认弹窗按钮未实点；Linux XDG Trash 仅编译与编码单测校验，Android 经 SAF `DocumentsContract.deleteDocument` 两步确认删除（可能不可恢复；FIX-118 真机）；设置→存储新增面板预览 `vibe_images/sulafat-storage-duplicates-preview.png` **待用户确认**。
- **已下载音质与升级边界（FIX-120）**：`local_online_links` 记录 `actual_quality`/`requested_quality`；已下载按实际音质达到选中档位或已按不低于选中档位请求过（插件会员上限降级）判定，避免反复提示升级；低音质→高音质时显示“升级音质”，新文件成功后才移除旧已知低档文件（桌面回收站，Android SAF 先确认）；**旧无音质记录允许重下一次但不会自动删除旧文件**（可能只是收藏同步建立的用户原始本地文件关联）。仅单测/静态检查，**未做真实插件下载、原生窗口、APK 构建或 Android 真机验证；UI 预览已按方案 A 由用户确认（静态模拟，非原生实测）**。
- **Linux 已知崩溃边界**：Flatpak 0.4.1-alpha.6 报告 3 次 SIGSEGV 根因为 Bern GTK 后端 `LazyGrid`/`LazyRow` 延迟销毁与父控件 finalize 的生命周期缺陷；本仓库已 vendoring 修补版 `lilt/vendor/bern-gtk`（`dispose()` 清理残留子控件），由 `scripts/linux-cargo-wrapper.sh` 在生成的 GTK glue 清单注入 `[patch.crates-io]`（FIX-063 修正为匹配 Bern 规范化后的 `[dependencies.bern-gtk]` 清单，Linux 构建步骤并断言补丁已写入；此前 FIX-054 起 CI 实际从未注入）；WSL Debian 已实测修补版构建、`on_a_display` 回归测试与 WSLg 运行无警告（未修补对照可复现 `Finalizing BernLazyGrid` + 段错误）；**已发布的 `0.4.2-alpha.1` 及更早 Flatpak 仍使用 crates.io 未修补 `bern-gtk`，重建后的 Flatpak bundle 尚未实际构建/实机复测**；Flatpak 入口/托盘/GNOME 50 打包修复仅 YAML 校验，未实机构建验证。
- **本轮新增边界**：本地缺失封面/歌词自动补全仅在播放该本地曲目时触发后台匹配（未做全库批量预取），匹配规则仍为启发式（无歌词内容校验），关闭 Lua 隐藏但不删除磁盘缓存；FIX-060 仅歌曲类搜索、瞬时限流/空响应退避重试与错误提示区分，FIX-061 终止启动自动同步在线喜欢并加页间限流，均只通过单测与插件 live 冒烟，**未重建 Windows 安装实例实测限流恢复，未在原生窗口复查我喜欢页同步，未在 Android/Linux 或 `sulafat.bilibili` 实测**；Windows 隔离实例已用真实 `sulafat.netease` 插件实测按需补全封面与歌词（FIX-055 分页/专辑查询回退）；在线喜欢翻页未用真实账号验证；插件商店校验的是 GitHub tree 的 git blob SHA-1（无 tag 签名或已知-good 列表）；流量下载/状态崩溃注入未实测；存储页 UI 新增控件与正在播放大按钮隐藏**待用户预览确认**。
- **Lua 子集**：不是完整 Lazer：无 ZIP 安装器、socket/WebSocket/timer/player/UI/data 权限、`host.add_setting`、KRC；Luau 与 Lua 5.3 语义不等价；`scan_plugins` 同步执行无独立 worker/崩溃隔离。
- **外观与 DPI**：浅色/深色/跟随系统已发布；2026-12-27 在 Bern 0.7.1 上评估无运行时 UI 缩放/字号缩放 API（升级 0.7.4 后未复核），系统 DPI 自动跟随；搜索框为原生小圆角；系统字体。
- **发行**：Windows `setup.exe` 未签名（SmartScreen 可能提示）；应用内更新已实现自动检查（默认开，24 小时最多一次）与自动后台下载（默认关，需用户开启），下载/安装前均校验 SHA-256，安装包启动仍需用户在设置→更新页确认（仅 Windows 下载并 `open_path` 启动 setup.exe；Android 按编译期分发渠道仅跳转 Google Play / 第三方商店 / GitHub Release，不自动下载 APK、不申请 `REQUEST_INSTALL_PACKAGES`、不做 OEM 安装器适配；Linux 仅跳转发布页）；未实现 Ed25519 发布元数据签名；Android 自 v0.3.2 release 签名，旧 debug 包升级需卸载重装。
- **性能与 UI 限制**：首次扫描逐个解析标签，无曲库索引缓存与进度百分比；列表未虚拟化；本地无歌词歌曲在线歌词查找与插件商店未做全量真实联网回归；多个历史 UI 变更仅编译/模拟验证（见 `TODO.md`）。
- **打包冒烟**：`artifacts/release/` 未入库可清理；打包脚本冒烟前需 `TEMP`/`TMP` 为短合法 Windows 路径且本机无运行中的 Sulafat 实例（Bern 单实例互斥锁全局 `Local\Bern.dev.lilt.player`）。
- **本轮新增未验证（FEAT-058/059、FIX-080/081）**：桌面目录迁移、`Lyrics/` 扫描关联与 3 种空歌词状态已在短路径隔离实例原生实测（用户退出本机应用后进行；验证截图仅本地保留，不提交），但 `Local Music` 新增曲目、日志导出到 `Logs/` 与真实用户曲库迁移未单独实测，真实在线纯音乐源（网易云/哔哩哔哩）未实测（用 local fixture 插件返回 `pureMusic`）；UI 预览已确认（`vibe_images/` 被忽略，不随仓库分发）；Android 旧目录自动合并只做了补丁脚本的全新/旧文件两条路径模拟与 Gradle Kotlin 编译，**未构建/安装新 APK，用户已取消设备端手动合并，手机文件未改动**；`../sulafat-plugins` 的 `pureMusic` 改动已提交（c8ed3e8），但用户已安装的插件副本（`%LOCALAPPDATA%\Lilt\plugins`）未更新；FIX-081 补丁加固未做并发压力复现；未在 Linux 实测。

## 6. 构建、运行与调试

### 6.1 环境与一键打包

环境：Rust 1.100.1、Bern 0.7.4 CLI、MSVC 生成工具；工作区工具链在 `.tools/`（未入库），脚本自动优先使用。本地 registry 缓存完整时保持离线（`CARGO_NET_OFFLINE=true`）。

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\Player"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

- 脚本默认版本标签 `0.4.3-beta.1`（应用版本从 `lilt/Bern.toml` 读取）：Rust 单元测试 → `bern check --target windows` → `bern build --target windows --release` → 组装便携目录 → 隔离数据目录冒烟（3 首 WAV 夹具、进度推进、暂停/继续、随机模式、Lua 启停、截图）→ ZIP + `.sha256`。同名发布拒绝覆盖；改 `-Version` 或先清理旧产物。**脚本含中文字面量，必须保持 UTF-8 with BOM 与 CRLF**；不能用 Git Bash 默认 `/tmp` 作 `TEMP`（需传短 Windows 路径如 `TEMP='C:\Users\houmu\s3' TMP='C:\Users\houmu\s3'`）。

### 6.1a 跨平台 GitHub Actions 构建

- 公开仓库 `github.com/houmu05/sulafat`；工作流 `.github/workflows/multiplatform-beta.yml`（`workflow_dispatch` 或 `v*` tag 触发）。`release` job 汇总产物生成 `SHA256SUMS.txt` 并创建/更新预发布 `v<version>`。
- **Android STL**：`lilt/Bern.toml` `[targets.android]` 必须保持 `cxx_runtime = true`，否则 `libbern_app.so` 缺少 `libc++_shared.so` 启动崩溃；Android CI 解包 APK 用 NDK `llvm-readelf -d` 检查 DT_NEEDED 闭包。
- **Bern glue 版本锁定（FIX-074）**：CLI 固定 0.7.4，`lilt/Cargo.toml` 使用 `bern = "=0.7.4"`；glue Cargo.toml 的 `^0.7.4` 由 cargo wrapper 改为 `=0.7.4`（不要改 `--manifest-path` 斜杠）；Linux 与 Android 的 wrapper 现统一调用 `scripts/linux-cargo-wrapper.sh`，其中 Linux GTK app 清单（Bern `modules::configure` 会重写为 `[dependencies.bern-gtk]` 分表格式）会追加 `[patch.crates-io] bern-gtk = { path = "<repo>/lilt/vendor/bern-gtk" }`（修复 FIX-054/FIX-063），Linux 构建步骤显式把 shim 置于 `PATH` 最前并断言补丁已写入；本地 Linux 构建需使用同一脚本作为 cargo shim 或设置 `LILT_REAL_CARGO`。Windows 在 `bern check/package` 前复制仓库内 `packaging/windows/{glue,tools}-Cargo.lock`（`bern* v0.7.4`）。升级 Bern 时 CLI、`BERN_VERSION`、lockfile 与 `lilt/vendor/bern-gtk` 一起改。
- **Android versionCode（FIX-070）**：Bern 0.7.4 原生 `version_code()` 仍忽略预发布后缀（`0.4.2-alpha.3`/`0.4.2-beta1` 都是 402），不能用于预发布升级；`scripts/linux-cargo-wrapper.sh` 在 Android glue 编译时调用 `scripts/patch-android-version.py` 重写 `target/bern/android/project/app/build.gradle.kts`（该工程在 `bern package` 阶段才生成，CI 在 `bern package` 后 `--check` 并用 `aapt2 dump badging` 断言 APK），不要手工改生成工程。新增预发布/稳定版本时脚本会按 `versionName` 自动算码；本地通过 Gradle 直接打包也必须经过该脚本，否则仍是 402。
- **release job 的 gh**：`cd upload` 后无 `.git`，需 `GH_REPO` 或 `gh release ... -R "$REPO"`。
- 工具链：CI 从 `AimesSoft/Bern` v0.7.4 下载 CLI；Rust `1.100.1`；Gradle 9.5.0（AGP 9.3.3 要求，wrapper 9.4.0 失败）、JDK 21、Android SDK `platforms;android-37.0`、`build-tools;37.0.0`、`ndk;29.0.14206865`。
- 产物：Windows x64 `setup.exe` + 便携 ZIP（`installer = "exe"`，每用户安装到 `%LOCALAPPDATA%\Programs\Lilt`，含卸载器与 HKCU 文件关联；CI 冒烟 CLI `--help` 与 GUI 体积）；Linux x86_64/arm64 `.tar.gz`/`.deb`/`.flatpak`（GTK 4.14 / libadwaita 1.5，依赖 `libsoup-3.0-dev`、`libdbus-1-dev`、gstreamer 等；Flatpak 基于 `packaging/flatpak/dev.lilt.player.yml` + GNOME 50 SDK，图标上限 512×512；默认命令 `sulafat` 指向 GUI，`lilt` 保留为 CLI）；Android arm64 APK。
- **Android release 签名（v0.3.2 起）**：密钥库 `C:\Users\houmu\sulafat-keystore\sulafat-release.p12`（alias `sulafat-release`，RSA-2048，证书 SHA-256 `7abfdce0e78404cea98aba776a1610979231d2b39b7da3b1d0bbeb059d6ae1a4`），**绝不提交**；GitHub secrets `ANDROID_KEYSTORE_B64`/`ANDROID_KEYSTORE_PASSWORD`/`ANDROID_KEY_ALIAS`/`ANDROID_KEY_PASSWORD`；CI 用 `apksigner verify --print-certs` 比对指纹，不符即失败；secret 缺失回退 debug。**keystore 或密码丢失 = 无法再发可覆盖升级更新，必须离线备份**。

### 6.2 手工调试命令

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\Player"
$tools = "$root\.tools"
$env:RUSTUP_HOME = "$tools\rustup"; $env:CARGO_HOME = "$tools\cargo"
$env:TEMP = "$tools\tmp"; $env:TMP = "$tools\tmp"
$env:CARGO_NET_OFFLINE = 'true'
$env:PATH = $env:PATH.Replace('"','') + ";$tools\cargo\bin;$tools\bern-cli"
cd "$root\lilt"

cargo test --locked --offline --workspace
& "$tools\bern-cli\bern.exe" check --target windows
& "$tools\bern-cli\bern.exe" build --target windows --release

# 运行构建产物前：应用与 CLI 都复制到短 ASCII 目录；TEMP/TMP 也不要太长
$env:LILT_DATA_DIR = "$tools\tmp\dev-data"
$env:LILT_LIBRARY_DIR = "$env:USERPROFILE\Music"
Start-Process "$root\lilt\target\bern\windows\Lilt\lilt.exe"

# 另一个终端驱动它
$cli = "$root\lilt\target\bern\windows\bin\lilt.exe"
& $cli state
& $cli lilt play-first        # 协议命名空间是 lilt，内置命令不需要前缀
& $cli lilt go --page Library
& $cli lilt set-library-tab --tab Favorites
& $cli ui inspect
& $cli ui activate --target sidebar.nav_now
& $cli window screenshot --output "$tools\tmp\shot.png"
```

- CLI 细节：内置命令 `state`、`ui …`、`window …`、`catalog`、`sessions`；协议命令带命名空间 `lilt ...`。`state` 输出 `{revision, values}`；`ui inspect` 的 `target` 是真实挂载控件语义标识。`bern check` 编译基线 56 components / 3 windows（windows 与 android 相同）。
- 应用 exe 与生成 CLI 都要从短 ASCII 目录运行；控制套接字路径限制见 §1。`cargo test --locked --offline -p …` 可用（本地 registry 缓存完整时）；`cargo fmt --all`。
- 演示请自备本地曲库（旧演示库已移除）；打包冒烟自建 3 首 WAV 夹具，不触碰个人曲库/个人状态目录。

### 6.3 当前发行产物（v0.4.3-beta.1）

- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.3-beta.1>（prerelease，GitHub Actions run `53298861307` 全平台成功，产物已上传）；验收与限制见 `docs/BETA-RELEASE.md`。
- 已发布资产：Windows x64 `Sulafat-0.4.3-beta.1-windows-x64-setup.exe`（6,580,224 字节）与 `Sulafat-0.4.3-beta.1-windows-x64.zip`；Linux x86_64/arm64 `.deb`/`.flatpak`/`.tar.gz`；Android arm64 `Sulafat-0.4.3-beta.1-android-arm64.apk`（`versionCode=403201`、`versionName=0.4.3-beta.1`，SHA-256 `9813888289b55dc699fe211d096ab08a2e1d61905f08a840e5a0c49c7162550e`）；每个文件附 `.sha256` 与 `SHA256SUMS.txt`。
- 本地 `artifacts/release/` 只是临时暂存（未入库、可清理）；发行以 GitHub Release 与 CI 产物为准。

## 7. 测试与验证口径

- 当前基线（v0.4.3-beta.1 已发布；2027-01-02 FEAT-070/FIX-113–115 后，2027-01-02 FIX-116–121 轮次）：离线 `cargo test --locked --offline --workspace` **308 passed / 6 ignored**（audio 7、backend 220 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check`（`advisories ok, bans ok, licenses ok, sources ok`，`lilt/deny.toml` 精确忽略上游 `RUSTSEC-2026-0543` chrono 0.4.46 与 `RUSTSEC-2026-0724` zbus 5.19.0 并注明原因；仅上游 duplicate 告警）通过；`bern check --target windows` / `--target android`（56 components / 3 windows）通过；缩略图缓存（FEAT-068/069、FIX-109/110）、FIX-111 喜欢同步去重、FIX-112 缓存目录迁移与 FEAT-070/FIX-113–115 封面缓存治理仅单测/静态检查，**未构建原生应用，未在 Android/Linux 真机验证 served 图片、淘汰/设置切换、cacheDir 写入与备份排除、扫描完整态、7 天孤儿账本、在线封面重拉/离线降级与旧键清理；UI 预览 `vibe_images/sulafat-storage-thumbnail-cache-preview.png` 为历史静态模拟渲染图（待用户确认）**。Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua`（本机 NDK `.tools/android-ndk-r30`：`CC_aarch64_linux_android`/`CXX_aarch64_linux_android` 指向 `aarch64-linux-android28-clang.cmd`、`AR_aarch64_linux_android=llvm-ar.exe`、`CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER` 同 clang wrapper）本轮已重跑通过；Windows release 重构建（Bern 0.7.4 CLI，经 shim 注入 FIX-081 新版解码池补丁并重建 PCH）成功；本机 Windows 构建时若 PATH 含畸形条目（如带未闭合引号的 `C:\Program Files\dotnet"`）会使 `vcvarsall.bat` 解析失败（`\Windows was unexpected at this time.`），用清理后的 PATH 可构建，与代码无关。Windows release 隔离实例验证播放页重做、三态进度条拖动、二级菜单圆角/半透明与音量弹层（见 FEAT-055/056、FIX-072/073/074）；FIX-091 用隔离夹具远端歌单原生验证队列整单入队、切歌与重启恢复（真实取流未验证）；FEAT-067 只做单测/双端 Bern 检查/Android Rust check 与静态模拟预览，**未构建或启动原生窗口实点收起/展开**。Windows live HTTPS 冒烟与真实在线账号歌单同步保持为未验证/历史记录。本轮另完成 Android 本地 release APK 构建、release 证书校验与 Redmi K70 覆盖安装，真机验证 FIX-117（下载按钮隐藏）与 FIX-118（SAF 两步删除测试副本），FIX-116 的用户体感确认与焦点日志限制见顶部记录；当前工作树未提交（UI 预览待确认）。
- 2027-01-02 首个正式版前（FIX-120/121）：离线 `cargo test --locked --offline --workspace` **308 passed / 6 ignored**（audio 7、backend 220 + 2 ignored、core 4、domain 5、lua 72 + 2 ignored + 2 live ignored）；`cargo fmt --all --check`、`cargo clippy --locked --offline --workspace -- -D warnings`、`cargo deny --offline check` 与双端 `bern check`（56 components / 3 windows）通过；仅单测/静态检查，未做真实插件下载、真实更新下载、原生窗口或 Android 真机验证；FIX-120 的 UI 预览待用户确认，当前工作树未提交。
- 真实插件 live 测试：`LILT_NETEASE_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_netease -- --ignored --nocapture`；`LILT_BILIBILI_PLUGIN=<本机插件副本>` + `cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`；网络/Schannel 需要正常权限进程。测试**不得打印 Cookie、完整签名 URL 或请求头**；不要读取 Lazer 的 `lua_plugin_data`。
- 完成口径：没有原生构建、真实控件/UIA 操作、包体/内存实测，不写“已完成”；未验证项写进 `TODO.md` 与 §5。`artifacts/` 只放产品展示图（README/发行页展示用），**不要放测试/验证截图**；本地验证截图放忽略目录（如 `.tmp/`、`.tools/tmp/`、`vibe_images/`）且不要提交。冒烟与测试使用独立临时数据目录和短 ASCII 路径。
- 许可证核验口径：`LICENSE` 为 GPLv3 官方文本（35,149 字节，SHA-256 `3972DC9744F6499F0F9B2DBF76696F2AE7AD8AF9B23DDE66D6AF86C9DFB36986`），`cargo metadata --no-deps` 中 7 个 workspace 包许可均为 `GPL-3.0-or-later`。历史验证细节见 `docs/HISTORY.md`。

## 8. 上下文重启后的第一件事

1. 先读本文件、[`TODO.md`](TODO.md)、当前 [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)；需要时再读 [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)、[`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)、[`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)、[`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)。**不要默认读取 `docs/HISTORY.md`**（仅在需要追溯旧变更时检索）。
2. 在 `lilt/` 设置 `.tools` 工具链环境（§6.2），先跑 `cargo test --locked --offline --workspace`（基线 308 passed / 6 ignored），再按需 `bern check --target windows` / `--target android`（56 components / 3 windows）与 `bern build --target windows --release`。`scripts/build-windows-beta.ps1` 默认标签 `0.4.3-beta.1`，同名发布会拒绝覆盖；脚本必须保持 UTF-8 with BOM。
3. 开发调试：按 §6.2；应用与 CLI 从短 ASCII 目录运行，启动用 `UseShellExecute=false`；TEMP/TMP 不要过长。不要删除 `.tools/`。
4. **下一步**：源码主线仍是 `lilt/` Rust + Bern 原生单二进制（无 WebView/Chromium/Node）；不把 Lua 子集称为“完整 Lazer 兼容”，闭源插件源码严禁打进包。当前任务见 [`TODO.md`](TODO.md)（含等待用户决定外观 DPI 与播放引擎方向、Android 真机验证、真实账号联网回归等）。

## 9. 文档与历史归档索引

- [`TODO.md`](TODO.md)：当前任务清单、下一步与已确认产品边界。
- [`docs/BETA-RELEASE.md`](docs/BETA-RELEASE.md)：当前 `v0.4.3-beta.1` 发布准备的变更、CI/产物、已知限制。
- [`docs/HISTORY.md`](docs/HISTORY.md)：除当前轮次外的逐轮更新记录（AGENTS/TODO，最近补归档 2027-01-02）、旧工作树说明、历史实测基线与 TODO 历史（不默认加载）。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：共享后端架构设计记录（早期时点细节，当前状态以本文件为准）。
- [`docs/LAZER-LUA-REFERENCE.md`](docs/LAZER-LUA-REFERENCE.md)：Lazer Lua API v1 取证、差距与当前子集边界。
- [`docs/UI-UX-PLAN.md`](docs/UI-UX-PLAN.md)：颜色、圆角层级、字阶、布局、交互原则与路线图。
- [`docs/PLUGINS-NETEASE.md`](docs/PLUGINS-NETEASE.md)：网易云插件来源/授权、安装、host 依赖、界面/播放接入与安全边界。
- [`docs/ADR-001-DAEMON.md`](docs/ADR-001-DAEMON.md)：Backend Daemon ADR（Phase 1 状态）。
- Repo Wiki 生成计划：`.qoder/repowiki/wiki_plan.yaml`（本地未入库）；本地尚未生成可列出的 Repo Wiki 页面，需在 Qoder 知识中心重新生成。
