# Sulafat / 天琴

本地优先的音乐播放器：**Rust 引擎 + Bern 生成的原生界面**。一个可执行文件完成扫描、标签与封面读取、逐行歌词、搜索、收藏、歌单、队列与播放，不携带 Node.js、Chromium 或 WebView。

> 状态（2026-12-24）：**Windows x64 原生测试版 0.2.0-beta.1** 已可构建、实测并打包。
> 唯一正式主线是 [`lilt/`](lilt)。旧的 Node.js + Edge/Chrome 桌面预览已整体移入
> [`legacy-desktop/`](legacy-desktop)，仅作设计与功能参考，不参与构建或交付。
> 本轮范围经用户确认：**本地版完整页面 + 动态专辑主题色优先；在线歌词/封面补全与在线歌单下一轮**。
> Lua 本轮按用户确认**只做开关 + 本地插件加载与清单展示**，不提供音源。

![Sulafat 首页（原生版）](artifacts/native-beta/home.png)

## 页面与功能

| 页面 | 本测试版实现 |
| --- | --- |
| 首页 | 「推荐」主推专辑横幅（选曲目最多的本地专辑）、**每日推荐**（按当天日期从本地曲库稳定挑选 8 首）、**最近播放**（持久化、去重、可回放）、本地专辑卡片网格、重新扫描 |
| 搜索 | 歌曲 / 专辑 / 艺术家 / 来源 四个分类（可切换“全部”）；本地全拼与拼音首字母、中文名、英文名匹配；分页；来源页列出「本地曲库」与 Lua 插件状态 |
| 音乐库 | 本地音乐 / 我喜欢 / 专辑 / 艺术家；排序可选**加入时间 / 歌曲名 / 歌手名 / 收藏时间**；录音室/专辑卡片和艺术家卡片 |
| 专辑详情 | 大封面、专辑名、艺术家、年份（有标签时）、曲目数、总时长、音频格式与位深、按曲序排列的曲目列表、播放专辑/播放全部 |
| 艺术家详情 | 艺术家头像式封面、歌曲数与专辑数、该艺术家的专辑卡片、热门曲目式的歌曲列表与一键播放 |
| 歌单 | 新建、列表、详情、重命名、删除、播放歌单、把当前播放加入歌单（去重）、从歌单移除、上移/下移曲序；持久化到本机 |
| 播放队列 | 底部播放栏右侧按钮展开/收起右侧队列抽屉；列出当前队列与正在播放项；按歌曲名/歌手名排序、上移/下移、移除、点击队列项播放；操作不打断当前播放 |
| 正在播放 | 大封面、标题/艺术家/专辑、格式信息（如 `FLAC · 44.1 kHz · 24 bit`）、**强调色跟随当前专辑封面**、歌词舞台（9 行窗口 + 活动行强调色）、收藏、查看专辑、完整播放控制、进度与位置 |
| 设置 | 分类卡片：**外观 / 音频 / 插件 / 存储 / 关于**；外观说明当前强调色来源；音频含音量、播放模式；插件含 Lua 开关/目录/清单；存储含文件夹扫描与数据说明；关于含版本与测试版边界 |

**交互取舍**：左侧栏做全局导航（首页、搜索、音乐库、正在播放、歌单、设置）；底部播放栏始终提供播放控制、进度、音量与队列开关；右侧播放队列在桌面端可展开/收起（默认收起）。

### 本轮已实测的本地能力

- **本地曲库**：扫描 `%USERPROFILE%\Music` 或任意文件夹，支持 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；读取标题、艺术家、专辑、时长、采样率、位深、曲目号与年份；中文拼音全拼/首字母搜索；分页（每页 50 首）。
- **本地封面与歌词**：读取音频内嵌封面并缓存到本机；按专辑分组展示卡片、大封面与小封面。读取内嵌歌词或同名 `.lrc`（多时间戳、逐字标签清理、UTF-8/UTF-16 BOM）；正在播放页显示活动行前后共 9 行并跟随高亮。
- **动态主题强调色**：开始播放带内嵌封面的歌曲后，Rust 引擎解码当前封面、提取主色并做饱和度/亮度归一化，生成语义色板（`accent` / `on_accent`），经 `WindowSet(palette:)` 更新原生窗口强调色；主按钮、暂停按钮、进度条、开关、歌词活动行、当前队列项与强调色色块随之变化；无封面时回退 Sulafat 品牌玫红。实测：`1989 (Deluxe)` → `#D5B98F`（深色文字）、`BOOTLEG` → `#EA352A`、`アイドル` → `#EA2AE9`、`孤勇者` → 黄绿色。
- **我喜欢**：正在播放页「喜欢这首 / 已喜欢 · 取消收藏」切换；本地收藏持久化，音乐库「我喜欢」按排序显示；曲目行有爱心标记。
- **持久化**：`%LOCALAPPDATA%\Lilt\state.json` 保存收藏、收藏时间、加入时间、最近播放、用户歌单、音量；`lua.enabled` 保存 Lua 开关。可用 `LILT_DATA_DIR` 重定向整个数据目录。
- **Lua 插件（用户确认的测试版范围）**：设置 → 插件有启用开关、插件目录、重新加载；启用后校验 `manifest.json`，在隔离 Luau 运行时调用 `describe`，列出名称、版本、id、权限摘要、描述或错误；关闭后插件列表清空。示例插件在 [`examples/plugins`](examples/plugins)。**只加载与展示，不提供搜索、歌词、流媒体或播放。**

### 测试版边界（明确未做，下一轮）

- **在线歌词/封面补全、在线歌单与在线统一搜索尚未接入**（用户确认下一轮）。当前是纯本地应用：不发起任何在线请求。
- Lua 开关的语义保持「关 = 纯本地」，但本测试版即使打开也只加载本地插件，不产生在线音源（用户确认）。
- 固定**深色**主题与系统字体；强调色随专辑变化，但没有浅色主题或字体选择。
- 未签名；只交付免安装便携 ZIP（无 MSI 安装器）。
- 首次扫描会逐个解析音频标签并缓存封面原图；没有曲库索引缓存、封面缩略图或扫描取消/进度百分比。
- 歌单编辑通过「添加当前播放」加入歌曲，暂无“从搜索结果/曲库多选加入”；删除歌单不弹二次确认。
- 列表未虚拟化：音乐库/歌单/搜索每页 50 首、专辑与艺术家各最多显示 60 个、首页专辑 12 个；更大规模分页/虚拟化列在 [TODO.md](TODO.md)。

## 快速开始（发行包）

从 [artifacts/release](artifacts/release) 取 `Sulafat-0.2.0-beta.1-windows-x64.zip`：

1. 完整解压 ZIP（不要只在压缩包内运行）。
2. 双击 `lilt.exe`。需要 Windows 10 2004+ x64；VC++ 运行库已随包附带。
3. 默认扫描当前用户的 `Music` 文件夹；可在「设置 → 存储」指定其他文件夹并重新扫描。
4. 数据目录是 `%LOCALAPPDATA%\Lilt`（`state.json`、`covers/`、`plugins/`、`lua.enabled`）；可用 `LILT_DATA_DIR` 重定向，用 `LILT_LIBRARY_DIR` 在开发/测试时覆盖默认音乐文件夹。

包内另有 `使用说明.txt`、`BUILD-INFO.json`、`THIRD-PARTY-NOTICES.md`、`licenses/`、`examples/plugins/`、`skills/lilt/SKILL.md`、`docs/BETA-RELEASE.md` 与配套 CLI。

## 从源码构建与打包

环境：Rust 1.100.1、Bern 0.7.1 CLI、MSVC 生成工具。本工作区工具链在 `.tools/`（未入库），脚本自动优先使用；本地 registry 缓存完整时脚本保持离线（`CARGO_NET_OFFLINE=true`），避免受限 shell 里的 schannel 证书问题。

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\播放器"
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-windows-beta.ps1
```

脚本依次执行：Rust 单元测试 → `bern check --target windows` → `bern build --target windows --release` → 组装原生便携目录 → 在隔离数据目录上运行冒烟测试（扫描 3 首 WAV 夹具、播放并确认进度推进、通过原生控件暂停/继续、启用/关闭 Lua 并列出示例插件、截取窗口 PNG）→ 生成 ZIP 与 `.sha256`。已有同名发布时拒绝覆盖；改 `-Version` 或先清理旧产物。

手工调试命令（上下文重启后可直接用）：

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\播放器"
$tools = "$root\.tools"
$env:RUSTUP_HOME = "$tools\rustup"; $env:CARGO_HOME = "$tools\cargo"
$env:TEMP = "$tools\tmp"; $env:TMP = "$tools\tmp"
$env:CARGO_NET_OFFLINE = 'true'
$env:PATH = $env:PATH.Replace('"','') + ";$tools\cargo\bin;$tools\bern-cli"
cd "$root\lilt"

cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-core -p lilt-protocol
& "$tools\bern-cli\bern.exe" check --target windows
& "$tools\bern-cli\bern.exe" build --target windows --release

# 运行（当前构建产物）；注意不要在启动应用时把 TEMP 指到很长的中文路径：
# Bern 的 IPC 套接字位于 %TEMP%\bern-<16hex>\，路径上限 100 字节。
$env:LILT_DATA_DIR = "$tools\tmp\dev-data"
$env:LILT_LIBRARY_DIR = "$root\legacy-desktop\.lilt-demo\library"   # 16 首带封面的 FLAC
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

> CLI 细节：内置命令是 `state`、`ui …`、`window …`、`catalog`、`sessions`；
> 协议命令必须带命名空间，如 `lilt play-first`、`lilt go --page Home`、`lilt seek --permille 500`、
> `lilt create-playlist --name "…"`。`ui inspect` 返回的 `target` 是真实挂载控件的语义标识。

## 实测摘要（2026-12-24，最终构建）

完整记录与截图见 [docs/BETA-RELEASE.md](docs/BETA-RELEASE.md)。

| 项目 | 结果 |
| --- | --- |
| 原生构建 | `bern check`：`Checked lilt for winui3-windows (18 components, 1 windows)`；release 成功 |
| Rust 测试 | domain 3 + audio 3 + lua 5 + core 3（LRC 2 + 色板 1）= **14** 通过（protocol 0） |
| 主可执行文件 | `lilt.exe` ≈ **11.4 MB**（XAML Islands 前端 + Rust 引擎 + Luau + 封面解码；无 WebView2/Chromium/Node） |
| 演示 16 首 FLAC（`legacy-desktop/.lilt-demo/library`） | 16 首 / 16 张专辑；16 张内嵌封面全部缓存；`BOOTLEG / LOSER` `FLAC · 44.1 kHz · 24 bit`，4:03 正常播放；首页主推、每日推荐 8 首、专辑卡片、专辑/艺术家详情、歌单、我喜欢、队列与设置子页全部走通 |
| 真实个人曲库 `C:\Users\houmu\Music` | **1584 首 / 1038 张专辑**；全量扫描实测 **14.5 s**（冷） / **4.4 s**（热）；封面缓存 **1285 文件 / 466.0 MB**；音乐库 32 页、每页 50 首 |
| 动态主题色 | 同一会话随专辑切换：`1989 (Deluxe)` → `#D5B98F`（`on_accent` 深色）、`BOOTLEG` → `#EA352A`、`アイドル` → `#EA2AE9`、`孤勇者` → 黄绿；无封面回退品牌 `#F0646C` |
| 同步歌词 | 内嵌歌词与同名 `.lrc` 均支持；实测 1:05 定位活动行=第 12 行、9 行窗口居中；UTF-8/UTF-16 BOM、多时间戳、逐字标签清理 |
| 播放控制 | 播放、暂停/继续、上一首/下一首、进度、音量持久化、循环模式、播完自动下一首均通过真实 UI 控件或 CLI 验证 |
| 数据与持久化 | 收藏/我喜欢列表、收藏时间、最近播放、歌单（创建/改名/添加/移除/移动/播放/删除）、音量、Lua 开关写入 `state.json`/`lua.enabled`；重启复测见 docs |
| Lua | 示例插件 `Sulafat 示例插件 0.1.0`（id `example.sulafat.listing`）经真实开关加载：`已加载 · API v1`、未声明额外权限、describe 描述与提供方数量显示；关闭即清空，明示不提供音源 |
| 内存 | 演示 16 首播放：WS ≈ 101.7 MB / Private ≈ 76.6 MB；全库 1584 首首页：WS ≈ **108.6 MB** / Private ≈ **85.1 MB** |
| 发行包 | `Sulafat-0.2.0-beta.1-windows-x64.zip`（隔离冒烟测试通过；SHA-256 见发行目录） |

> Bern IPC 注意事项：控制通道套接字位于 `BERN_IPC_DIR` 或 `TEMP` 下；Windows 上若把 `TEMP` 指向很长的中文路径，路径超过 100 字节会报 `control channel path is too long for a Unix socket`。打包脚本只在 Cargo 构建期间使用工作区内的临时目录，启动应用和冒烟测试前会恢复系统 `TEMP`/`TMP`，并用 `UseShellExecute=false` 直接启动 exe，避免安全警告弹窗阻断自动化。

## 仓库结构

```
播放器/
├─ README.md               本文件（原生主线）
├─ TODO.md                 原生主线待办
├─ scripts/
│  └─ build-windows-beta.ps1   原生测试版构建/冒烟/打包脚本
├─ lilt/                   唯一正式主线（Rust + Bern）
│  ├─ Bern.toml           应用元数据、深色主题、IPC 通道、图标与资源
│  ├─ assets/sulafat.png  Sulafat 图标（V2 dark 1024 源图）
│  ├─ lilt-protocol/      页面、曲目、专辑、艺术家、歌单、队列、歌词、色板状态与命令契约
│  ├─ lilt-core/          扫描、封面/歌词/色板提取、搜索、收藏、歌单、队列、音频控制、Lua 清单
│  ├─ lilt-ui/            Sulafat 设计的 Bern 原生界面（18 个组件）
│  ├─ crates/             lilt-domain / lilt-audio / lilt-lua
│  └─ target/bern/        生成并构建的产物（未入库）
├─ examples/plugins/      Lua 插件示例（manifest.json + entry.lua）与接入边界说明
├─ sulafat-icons-png-svg/ Sulafat 品牌图标源（V1、V2；PNG + SVG）
├─ docs/
│  ├─ ARCHITECTURE.md     架构纠正记录与主线边界
│  ├─ BETA-RELEASE.md     测试版验证记录、截图与已知限制
│  └─ reference-lilt.png  UI 参考图
├─ artifacts/
│  ├─ native-beta/        原生测试版实测截图（首页/音乐库/搜索/专辑/艺术家/队列/歌单/正在播放/歌词/设置）
│  ├─ desktop/            旧 JS 预览截图（仅设计参考）
│  └─ release/            生成的发行目录、ZIP、校验和与冒烟截图（未入库）
├─ licenses/              Bern 与 Fluent 图标许可
└─ legacy-desktop/        冻结的 Node.js + Edge/Chrome 预览（归档，不参与构建）
```

## 历史与归档

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)：为什么回到 Rust + Bern 原生单二进制，以及旧 Node/Edge 壳被冻结的原因。
- [legacy-desktop/README.md](legacy-desktop/README.md)：原桌面预览的完整说明（含已实测的旧功能）。它不再是交付物；其中的脚本只服务于旧预览。
- 旧预览的许可与字体：`legacy-desktop/licenses/`；旧演示数据：`legacy-desktop/.lilt-demo/`（未入库）。
