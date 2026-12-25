# Sulafat / 天琴 Windows x64 原生测试版 — 验证记录

> **历史快照**：本文记录已打包的 `0.2.0-beta.1`（2026-12-24 白天）。同日晚间的共享
> backend / Snapshot / Event 与 Lazer 风格离线 Lua 子集是后续源码改动，验证结果与
> 未打包说明见 [README](../README.md) 的“续作”一节和 [ARCHITECTURE](ARCHITECTURE.md) §6；
> 不要把本文的 Lua“仅加载与展示”旧边界套到当前源码上，也不要把以下 beta.1 ZIP
> 校验和当作新构建产物。

- 发行标签：`0.2.0-beta.1`
- 应用版本：`0.2.0`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows 11 x64（NT 10.0.26300），窗口逻辑尺寸 1480×920、最小 1360×740；实测截图 1850×1150 物理像素（125% 缩放）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1；Windows 目标 `winui3-windows`（XAML Islands）
- 品牌资产：Sulafat V2 天琴座图标（`sulafat-icons-png-svg/sulafat-dark-v2.png` → `lilt/assets/sulafat.png`）
- 测试日期：2026-12-24

## 1. 本轮范围（用户确认）

用户提供的页面规范覆盖：首页（推荐、最近播放、每日推荐）、搜索（歌曲/专辑/艺术家/来源）、音乐库（本地音乐/我喜欢/专辑/艺术家 + 自定义排序）、专辑详情、播放队列、正在播放、歌单、设置（外观/音频/插件/存储）；左侧导航、底部常驻播放栏、右侧可展开队列；AI 直接操作真实控件；主题强调色跟随专辑。

用户确认本轮节奏：**先补齐本地版完整页面 + 动态专辑主题色；在线歌词/封面补全与在线歌单下一轮**。Lua 方面用户确认本轮**只做开关 + 本地插件加载与清单展示**，不提供音源。

## 2. 已实现并实测的功能

| 区域 | 实现 | 实测方式与结果 |
| --- | --- | --- |
| 首页 | 推荐主推专辑（选曲目数最多的本地专辑）、每日推荐 8 首（按日期散列稳定选择）、最近播放 6 首（持久化、去重）、本地专辑卡片、扫描状态、重新扫描 | 真实窗口截图 `home.png`；播放后 `recent` 更新；每日推荐 8 首、专辑卡片 12 个 |
| 搜索 | 搜索框 + 歌曲/专辑/艺术家/来源分类 chips；全部/单类切换；中文、英文与拼音搜索；分页 | UI 输入“周杰伦”→ 1 首歌曲、1 张专辑、1 位艺术家；`linkin` → 2 首歌曲、2 张专辑、1 位艺术家；来源页列出本地曲库与 Lua 状态（开/关） |
| 音乐库 | 本地音乐 / 我喜欢 / 专辑 / 艺术家 四个 tab；排序选择器：加入时间、歌曲名、歌手名、收藏时间 | 真实 UI 点击 tab 与排序；`Title` 排序前三为 Believer / 曹操 / 刀马旦；`Artist` 排序按拼音；收藏 LOSER 后“我喜欢”1 首；专辑 16 张、艺术家 13 位 |
| 专辑详情 | 封面、标题、艺术家、年份（有则显示）、曲目数、总时长、格式与位深、按曲序的曲目表、播放专辑/播放全部、返回 | `open_album("BOOTLEG")` → `detail_meta="1 首 · 4:03 · FLAC · 44.1 kHz · 24 bit"`；打开详情、播放专辑均成功 |
| 艺术家详情 | 头像式封面、名称、歌曲数/专辑数、专辑卡片、歌曲列表、一键播放 | 从艺术家 tab 打开“陈奕迅”→ “1 首歌曲 · 1 张专辑”，专辑卡片与歌曲均可播放 |
| 歌单 | 新建、列表、详情、重命名、删除、播放、添加当前播放（去重）、移除、上移/下移、分页 | 真实 UI 输入名称并点击创建 → `p1 / 夜色收藏 · Night`；UI 点击歌单进入详情、点击「添加当前播放」→ LOSER 入单；CLI 验证改名、上移下移、播放；旧数据中 2 首歌单移动后顺序正确、播放队列=2 |
| 播放队列抽屉 | 底部栏右侧按钮展开/收起；当前项高亮、点击播放队列项；按歌曲名/歌手名排序；上移/下移；移除；不打断当前播放 | UI 点击 `player_bar.queue_toggle` 打开；16 首队列截图 `queue.png`；排序后当前曲目仍为 Believer（activeIndex 0）；0→1 交换生效；移除其他位置当前仍在播放；移除当前项会接续下一首（代码路径，未单独截图） |
| 正在播放 | 大封面与占位、标题/艺术家/专辑、格式信息、**动态强调色**、9 行歌词窗口与活动行高亮、喜欢/取消喜欢、查看专辑、播放控制、进度、音量 | UI 点击喜欢 → `current_favorite=true` 且切换为“已喜欢 · 取消收藏”；1:05 时活动行=第 12 行，9 行窗口居中；播放进度继续推进 |
| 设置 | 分类首页卡片 + 外观/音频/插件/存储/关于子页；返回设置 | UI 逐个进入 5 个子页并截图；外观显示当前强调色块与当前专辑；音频音量/模式可改；插件开关可切换；存储可扫描/重新扫描；关于显示 0.2.0 |
| 动态强调色 | 解码当前封面主色 → HSL 归一化（饱和度 ≥0.45、亮度 0.54–0.70）→ `accent`/`on_accent` 语义色板 JSON → `WindowSet(palette:)` | 同一会话切换专辑实测：`1989 (Deluxe)` → `#D5B98F` + `on_accent=#16090C`；`BOOTLEG` → `#EA352A` + `#FFFFFF`；`アイドル` → `#EA2AE9` + `#FFFFFF`；`孤勇者` → 黄绿。截图里主按钮、暂停圆钮、进度条、当前队列项、强调色色块随之变化 |
| 我喜欢 | 本地收藏持久化（收藏时间），正在播放页切换，列表爱心标记，音乐库“我喜欢” | UI 切换成功；CLI 收藏后 Favorites tab 计数 1；`current_favorite` 同步 |
| Lua 测试版 | 设置 → 插件：开关、插件目录、重新加载、清单（名称/版本/id/权限/describe 结果/错误）、`lua.enabled` 持久化；示例插件 `examples/plugins/sulafat-example` | 真实 UI 开关加载示例插件：`Sulafat 示例插件 v0.1.0` / `已加载 · API v1` / `未声明额外权限` / describe 描述与“提供方 1 个”；状态：`已加载 1 个本地插件 · 仅加载与展示，不提供音源`；关闭后列表清空 |
| 持久化 | `state.json`：收藏、收藏时间、加入时间、最近播放、歌单、下一个歌单 id、音量；`lua.enabled`：Lua 开关 | 写入 `<数据目录>/state.json`；重启复核见 §3 |
| AI CLI / 控件 | `bin/lilt.exe` + 生成的 `skills/lilt/SKILL.md`；`ui inspect/activate/edit/submit/set-number/set-bool`、`window screenshot` | 上述所有 UI 交互均通过真实挂载控件的语义 target 完成，未使用截图或坐标 |

### 2.1 自动化与静态检查

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-core -p lilt-protocol` | 通过：domain 3 + audio 3 + lua 5 + core 3（LRC 多时间戳/逐字标签 1、三位毫秒 1、色板 JSON 与对比度 1）= **14**；protocol 0 |
| `bern check --target windows` | 通过：`Checked lilt for winui3-windows (18 components, 1 windows)` |
| `bern build --target windows --release` | 通过：生成原生 `lilt.exe`、CLI `bin/lilt.exe`、`skills/lilt/SKILL.md` |
| `cargo fmt --all` | 通过 |

### 2.2 全量真实曲库

| 项目 | 实测 |
| --- | --- |
| 曲库 | `C:\Users\houmu\Music`：**1584 首 / 1038 张专辑** |
| 扫描耗时 | 首次（冷）**14.5 s**；在文件缓存已热的另一数据目录 **4.4 s** |
| 封面缓存 | 1285 个文件、**466.0 MB**（原图，未压缩） |
| 首页 | 主推 `X4:Foundations Original Soundtrack / Alexei Zakharov`，每日推荐 8 首，专辑卡片 12 张；音乐库 32 页 × 50 首 |
| 内存（扫描后首页） | Working Set ≈ **108.6 MB**，Private ≈ **85.1 MB** |
| 演示 16 首播放时内存 | Working Set ≈ **101.7 MB**，Private ≈ **76.6 MB** |

> 内存为 `Get-Process` 的单点读数，不是 10 分钟空闲/连续切页曲线；没有做长期泄漏测试。

### 2.3 持久化重启复核

- 用数据目录 `.tools/tmp/ui-docs`（16 首演示 FLAC）完成：播放 2 首、创建歌单 `p1 夜色收藏 · Night` 并加入当前曲目、开启 Lua 并加载示例插件、关闭进程。
- 同一 `LILT_DATA_DIR` / 曲库重启后：`lua_enabled=true`、`plugins=1`、`recent=2`（LOSER、孤勇者）、每日推荐 8 首、`state.json` 存在（2861 字节）；`open_playlist p1` 仍为 1 首《LOSER》。收藏与音量的持久化使用同一 `state.json` 字段并已在会话内通过 UI 验证。

## 3. 发行包与冒烟测试

- 便携 ZIP：`artifacts/release/Sulafat-0.2.0-beta.1-windows-x64.zip`
- 校验和：`artifacts/release/Sulafat-0.2.0-beta.1-windows-x64.zip.sha256`
- 构建入口：[`scripts/build-windows-beta.ps1`](../scripts/build-windows-beta.ps1)
- 包内：`lilt.exe` + `msvcp140.dll` / `vcruntime140.dll` / `vcruntime140_1.dll` + `bin/lilt.exe`（CLI，附 vcruntime）+ `resources/assets/sulafat.png` + `skills/lilt/SKILL.md` + `examples/plugins/` + `docs/BETA-RELEASE.md` + `README.md` + `licenses/` + `使用说明.txt` + `BUILD-INFO.json` + `THIRD-PARTY-NOTICES.md`。
- 冒烟测试在暂存后的包目录上运行，使用隔离 `LILT_DATA_DIR` 与复制的 3 首 WAV 夹具；系统临时目录用于 IPC（避免中文长路径触发 Bern 的 100 字节套接字路径限制）；用 `UseShellExecute=false` 直接启动 exe 避免安全警告弹窗。
- 自动断言：扫描 3 首 → `play-first` 启动并确认进度推进 → 通过 `ui activate` 原生控件暂停/继续 → `lilt set-lua --enabled true` 列出示例插件且 `ok=true`、名称正确 → 关闭后列表清空 → 截取窗口 PNG。
- 最终实测（2026-12-24）：`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=128040 bytes`，脚本退出码 0。
- ZIP：**5,800,662 字节**（22 个条目，含 `lilt.exe` 11,912,192 字节 ≈ 11.4 MiB）。
- SHA-256：`82f2434f6cc695953b51b4f05fbf7b6b35472fa2ae56b2b18d335760461accbb`（已与 `.sha256` 文件双向核对）。
- 包内 `BUILD-INFO.json`：product `Sulafat / 天琴`，version `0.2.0-beta.1`，appVersion `0.2.0`，rustc 1.100.1，bern 0.7.1，builtAt `2026-12-24T10:12:50Z`，`executableSha256=6e6ad65670ca8f094c73282dfaea1ac6b599005a5dbf22d32d0824e8e2543fdc`，记录的 `sourceCommit=5bf50d6`（打包时本轮改动尚未提交；随后提交见 git 历史）。
- 冒烟截图：`artifacts/release/smoke-0.2.0-beta.1.png`。

## 4. 截图（原生最终构建，1850×1150 物理像素）

- [首页：推荐 / 每日推荐 / 最近播放 / 本地专辑](../artifacts/native-beta/home.png)
- [音乐库：本地音乐 + 分类 chips + 排序选择器](../artifacts/native-beta/library.png)
- [搜索：歌曲 / 专辑 / 艺术家 / 来源分类](../artifacts/native-beta/search.png)
- [专辑详情：BOOTLEG（动态强调色 #EA352A）](../artifacts/native-beta/album.png)
- [艺术家详情：陈奕迅](../artifacts/native-beta/artist.png)
- [播放队列：16 首，右侧抽屉展开](../artifacts/native-beta/queue.png)
- [歌单详情：新建歌单 + 添加当前播放](../artifacts/native-beta/playlist.png)
- [正在播放：封面 + 主题跟随专辑（红线）](../artifacts/native-beta/now-playing.png)
- [正在播放：同名 .lrc 同步歌词，活动行=第 12 行](../artifacts/native-beta/now-lyrics.png)
- [设置：分类首页](../artifacts/native-beta/settings.png)
- [设置 → 插件：Lua 开关与示例插件清单](../artifacts/native-beta/settings-plugins.png)

## 5. 复现步骤

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\播放器"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

测试用隔离曲库：

```powershell
$env:LILT_DATA_DIR  = "C:\...\播放器\.tools\tmp\dev-data"
$env:LILT_LIBRARY_DIR = "C:\...\播放器\legacy-desktop\.lilt-demo\library"   # 16 首带封面 FLAC
Start-Process .\lilt\target\bern\windows\Lilt\lilt.exe
```

> 运行应用前不要把 `TEMP` 指向很长的中文路径（例如工作区 `.tools\tmp`）：Bern IPC 套接字路径上限 100 字节。打包脚本已处理这一点；手工运行请使用系统 `%TEMP%`。

## 6. 未验证 / 已知限制

- **没有做第二台“干净机器”安装验证**：只在同一开发机上用独立数据目录与复制的夹具曲库验证便携包；未在无开发工具链的另一台 Windows 上解压运行。
- 未在 Windows 10 上单独运行（最低版本来自 Bern 目标要求 Windows 10 2004+）；仅在 Windows 11 build 26300 实测。
- 未签名；没有证书签名流程；没有 MSI 安装器（`bern package` 在当前中文路径工作区失败：makecab DDF 编码 + msi_pack 的 MsiOpenDatabase 1631；本轮交付便携 ZIP）。
- 只在 125% 缩放的 1850×1150 物理像素窗口实测；未做 100%/150% 缩放、最小宽度 1360 的逐页截图矩阵、浅色主题或键盘焦点审计。
- **在线能力全部未接入**：在线歌词/封面自动补全、在线歌单、在线搜索与在线播放会在下一轮实现；当前应用不发起在线请求。
- 封面为原图缓存（全库 466 MB）；没有缩略图或 LRU。
- 没有曲库索引缓存：每次启动都重新解析标签；扫描没有取消或百分比进度。
- 列表未虚拟化：音乐库/歌单/搜索分页 50；专辑与艺术家各最多显示 60；首页专辑 12。更大的列表性能未测。
- 音频格式矩阵未逐个实听：已实放 WAV 与 24-bit FLAC；M4A/AAC/OGG/Opus 仅走扫描路径。未验证音频设备切换/独占/错误恢复。
- 歌词只读本地内嵌与同名 `.lrc`；未做翻译合并、逐字标签渲染、自动居中滚动（当前为 9 行窗口跟随）。
- 动态强调色只影响原生 `accent`/`on_accent` 语义角色（主按钮、播放按钮、进度条、开关、活动歌词、强调色文字/色块、当前队列项），侧栏选中项的暗玫红底是固定品牌样式，不随专辑变化。
- 歌单只能通过「添加当前播放」加入歌曲，UI 没有搜索多选/拖拽排序；删除歌单无二次确认（按钮为 destructive 样式）。
- Lua 只完成启用开关、插件目录扫描、清单校验、`describe` 展示与错误展示；不提供 `search`/`resolve` 到 UI/引擎的接入，无 ZIP 安装、host HTTP、存储权限或运行时限额兑现。
- 未做人工听感确认；仅验证引擎状态、进度推进、窗口截图与原生控件操作结果。
