# Sulafat / 天琴 0.3.0-beta.2 — Windows x64 原生测试版验证记录

- 发行标签：`0.3.0-beta.2`
- 应用版本：`0.3.0`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64（NT 10.0.26300 开发机）；原生 Bern/WinUI 3（XAML Islands）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 测试/打包日期：2026-12-24（Asia/Shanghai）
- 上一份 `0.3.0-beta.1` 记录：[BETA-RELEASE-0.3.0-beta.1.md](BETA-RELEASE-0.3.0-beta.1.md)；更早的 `0.2.0-beta.1`：[BETA-RELEASE-0.2.0-beta.1.md](BETA-RELEASE-0.2.0-beta.1.md)

> 这是 `0.3.0-beta.1` 的界面修复版：修正播放模式图标，并让默认文字按钮/图标按钮统一使用圆角。
> 功能范围、在线/Lua 边界与上一版相同；完整 Lazer 兼容、ZIP 安装、真实网络与 provider UI 接入仍未实现。

## 1. 本轮修复与规划

| 项目 | 实现 | 验证 |
| --- | --- | --- |
| 播放模式进入权威快照 | `lilt-protocol` 新增 `PlaybackMode` 枚举与 `Snapshot.play_mode`；`lilt-backend` 的 `cycle_mode` 同时更新 `mode_label` 与 `play_mode` | 生成 CLI 依次切换四态：`mode_label` 为列表循环/单曲循环/随机播放/顺序播放，`play_mode` 为 `RepeatAll`/`RepeatOne`/`Shuffle`/`Sequence` |
| 随机播放图标 | 播放栏、正在播放页、设置→音频的图标按 `play_mode` 分支：随机 `shuffle`、单曲 `repeat.1`、列表 `repeat`、顺序 `list.bullet` | 随机播放截图显示交叉箭头；用户反馈的“随机播放却显示循环箭头”已修复；四态截图见下 |
| 模式按钮 target | 默认列表循环继续用稳定 target（`player_bar.bar_mode`、`now_mode`、`settings_cycle_mode`）；其他模式按图标分支使用 `*_repeat_one` / `*_shuffle` / `*_sequence` | `ui inspect` 实测播放栏 target 随状态从 `player_bar.bar_mode` → `bar_mode_repeat_one` → `bar_mode_shuffle` → `bar_mode_sequence` 变化 |
| 按钮统一圆角 | `style!` 新增基础规则 `Button { corner: 10 }` 与 `IconButton { corner: 10 }`；保留既有具名变体：导航 11、卡片/设置 16、紧凑轨道行 8、圆形播放 22 | 原生设置页截图中“返回设置”“重新加载插件”等默认按钮已从直角变为圆角；首页“播放专辑/查看专辑/正在播放”同时验证 |
| UI/UX 规划 | 新增 [UI-UX-PLAN.md](UI-UX-PLAN.md)：颜色/圆角/字阶/布局令牌、交互原则、基于明确需求的范围说明、P0/P1/P2 路线图 | 规划不新增未经确认的使用场景或用户画像；明确本轮只落实用户提出的图标与圆角问题 |

> 模式按钮图标不能在 Bern 的 `icon:` 属性里使用运行时表达式（只接受字面量），因此改为按 `PlaybackMode` 条件渲染四个图标分支。模式变化后可通过 `ui inspect` 发现新的 target；默认模式的旧 target 保持不变。

## 2. 自动化与构建结果

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` | **53 通过**：lilt-lua 41、lilt-backend 4、lilt-core 2、lilt-audio 3、lilt-domain 3；protocol 0 |
| `bern check --target windows` | 通过：`Checked lilt for winui3-windows (18 components, 1 windows)` |
| `bern build --target windows --release` | 通过：重新生成原生 `lilt.exe`（12,204,544 字节）、CLI 与技能清单 |
| `cargo fmt --all` | 通过 |
| 原生界面实测 | 启动开发构建，生成 CLI 切换四态并用 `window screenshot` 截取四张播放栏图、设置→音频/插件图；详细文件见 §3 |
| 解压 ZIP 后启动 | 解压至短 ASCII 临时目录后再次启动成功：`backend_revision=2`、`play_mode=RepeatAll`；两次 `cycle-mode` 后 `play_mode=Shuffle`/`mode_label=随机播放`；启用 Lua 后示例插件加载成功，关闭后清单清空 |

## 3. 界面验证截图

- 随机播放（交叉箭头 + “随机播放”）：[bar-shuffle.png](../artifacts/native-beta-icon-20261224/bar-shuffle.png)
- 随机播放播放栏局部：[crop-shuffle-bar.png](../artifacts/native-beta-icon-20261224/crop-shuffle-bar.png)
- 单曲循环（带 1 的循环箭头）：[bar-repeat-one.png](../artifacts/native-beta-icon-20261224/bar-repeat-one.png)
- 列表循环（默认双循环箭头）：[bar-repeat-all.png](../artifacts/native-beta-icon-20261224/bar-repeat-all.png)
- 顺序播放（列表图标）：[bar-sequence.png](../artifacts/native-beta-icon-20261224/bar-sequence.png)
- 设置→音频（圆角按钮 + 顺序播放图标）：[settings-audio-sequence.png](../artifacts/native-beta-icon-20261224/settings-audio-sequence.png)
- 设置→插件（圆角“返回设置”/“重新加载插件”/开关等）：[settings-plugins-rounded-buttons.png](../artifacts/native-beta-icon-20261224/settings-plugins-rounded-buttons.png)
- 按钮圆角局部：[crop-back-button.png](../artifacts/native-beta-icon-20261224/crop-back-button.png)、[crop-reload-button.png](../artifacts/native-beta-icon-20261224/crop-reload-button.png)

测试使用 3 首 WAV 夹具与独立临时数据目录，短 ASCII 路径用于 Bern IPC；不触碰个人曲库/个人状态目录。
上面文件均为开发构建（打包前）原生窗口截图；最终包的隔离冒烟截图见 §4。

## 4. 打包与隔离冒烟

- 打包入口：[`scripts/build-windows-beta.ps1`](../scripts/build-windows-beta.ps1)，默认版本为 `0.3.0-beta.2`；脚本保持 **UTF-8 with BOM** 以兼容 Windows PowerShell 5.1 中文字面量。
- 脚本实跑（2026-12-24）：Rust 测试 → `bern check` → `bern build --release` → 组装便携目录 → 隔离数据目录/3 首 WAV 夹具上启动暂存 exe 冒烟 → ZIP + `.sha256`，退出码 0。
- 隔离冒烟实测：
  `scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=128887 bytes`。
- 脚本新增断言：扫描完成后 `backend_revision > 0`；通过协议命令循环模式两次后 `play_mode == Shuffle` 且 `mode_label == 随机播放`；Lua 插件启用后示例插件 `ok=true` / 名称正确、关闭后清单清空；生成窗口截图并校验大小。
- 冒烟截图：[`artifacts/release/smoke-0.3.0-beta.2.png`](../artifacts/release/smoke-0.3.0-beta.2.png)。

## 5. 发行产物

- 便携目录：`artifacts/release/Sulafat-0.3.0-beta.2-windows-x64/`
- 便携 ZIP：`artifacts/release/Sulafat-0.3.0-beta.2-windows-x64.zip`
- 校验文件：`artifacts/release/Sulafat-0.3.0-beta.2-windows-x64.zip.sha256`
- 包内主程序 `lilt.exe`：**12,204,544 字节**，SHA-256 见包内 `BUILD-INFO.json`（`executableSha256=8a5c9364c95ce81623d5080482f29b94f5996115583560274f69d5d25572429e`）。
- `BUILD-INFO.json`：version `0.3.0-beta.2`、appVersion `0.3.0`；`sourceCommit` 仅记录打包时 HEAD `a60a906`，实际包含未提交的工作区改动，完整性以 `builtAt`、`executableSha256` 和 ZIP `.sha256` 为准。
- 包内文档：`README.md`、`使用说明.txt`、`docs/BETA-RELEASE.md`、`docs/ARCHITECTURE.md`、`docs/LAZER-LUA-REFERENCE.md`、`docs/UI-UX-PLAN.md`、历史 beta 记录、示例插件、CLI 技能说明、许可与第三方声明。

## 6. 已知限制（与 0.3.0-beta.1 相同，未在本轮扩大）

- **在线能力全部未接入**：在线歌词/封面补全、在线歌单、在线搜索与在线播放仍未实现；没有真实网络传输。
- **Lua 只是 Lazer 风格离线核心子集**：无 ZIP 安装器、无真实 HTTP/WebSocket/socket、无文件沙箱、无 timer/player/UI/data 授权、无 AES/RSA/KRC；`search/lyrics/stream` 运行时 helper 未接入 GUI/队列/播放。
- **不是完整 Lazer 兼容**：Luau 不是 Lazer 当前使用的 Lua 5.3 VM；不能运行依赖完整 host 能力的市场插件。
- 本轮没有重新跑全量个人曲库、长期内存曲线、第二台机器/Windows 10 验证；仅做 3 首 WAV 夹具的打包冒烟与界面状态验证。
- 未做 MSI 安装器、代码签名或自动更新；仍为免安装便携 ZIP。
- 当前界面仅展示 Lua 加载/describe 结果；provider 结果接入与授权 UI 尚未实现。
- 模式按钮在非默认模式下 target 会带模式后缀（如 `bar_mode_shuffle`）；自动化若缓存了旧 target，需要先读取 `ui inspect` 或当前 `play_mode`。
