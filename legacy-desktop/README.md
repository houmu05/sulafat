# Sulafat / 天琴（本地优先的音乐播放器）

> **归档说明（2026-12-24）**：本文档属于已冻结的 Node.js + Edge/Chrome 桌面预览。
> 预览的全部源码、启动脚本、打包脚本、许可与演示数据已移入 `legacy-desktop/`；
> 正式主线是仓库根目录下的 Rust + Bern 原生实现（见根目录 `README.md`）。
> 下文相对路径以 `legacy-desktop/` 为根；设计截图仍在仓库根的 `artifacts/desktop/`。

> **2026-12-24 复盘：架构偏离，`desktop/` JS 桌面壳已冻结为一次性参照。**
> 本文 §0–§6 的 Node + Edge/Chrome 预览只保留作 UX 与功能参照，**不是 Sulafat 的正式实现，不得继续扩展或作为产品交付**。正式主线回到 `lilt/` 的 Rust + Bern 原生方案：默认必须保持原生单二进制、无 Node / Chromium / WebView 运行时，并以实测包体与 RSS 作为门禁。原因、取舍与迁移顺序见 [架构纠正记录](docs/ARCHITECTURE.md)。下面的结果仍是当时的实测记录，但不再代表产品方向。
>
> 2026-12-24 · 阶段 2 Windows 预览。Rust / Bern / Luau 原型保留在 `lilt/`；
> 本阶段新增了可运行的桌面壳，优先完成用户可见的音乐库、音源补全、专辑取色
> 和 AI 控制。**未验证的内容在本文最后单列，不把设计当成结果。**
>
> 2026-12-24 续作：已补实测的 Windows 启动链路、品牌图标与开始菜单入口；
> 详见 §3「Windows 桌面启动与入口（本轮续作）」。
>
> **产品名：Sulafat / 天琴**，读音 **soo-lah-FAHT**（7 个字母）。Sulafat 是天琴座 γ 星的传统名，源自“龟甲”——赫尔墨斯用龟甲造出第一把里拉琴；“琴”与“星”同体；中文“天琴”既是星座名，也是壮族乐器名。为兼容旧数据与命令，内部应用 id、环境变量 `LILT_*`、Rust crate 和 `lilt/` 文件夹保持不变；`lilt.cmd` / `start-lilt.cmd` 保留为 `sulafat.cmd` / `start-sulafat.cmd` 的别名。

## 0. 现在能运行什么

桌面预览由两部分组成：

- `desktop/`：本地 Node 服务（HTTP + SSE，仅监听 `127.0.0.1`）+ 原生 HTML/CSS/JS 界面；
- Microsoft Edge / Chrome 的应用窗口（`--app`）负责显示界面与解码/播放音频。
  不需要下载 Electron，也没有把界面画成位图或依赖截图自动化。

为什么没有直接在旧 Bern 原型里继续：旧原型只有原生的初始表单排布，距离参考
UI 的视觉、歌词舞台与动态主题很远，也没有可运行的在线音源。阶段 2 选择新壳、
保留旧 Rust 工程与已有测试；这是一次显式架构决定，不是删除前作。旧原型仍可
在 `lilt/` 里按原方式构建（见 §7）。

### 已落地的需求

1. **本地音乐也有封面和歌词。** FLAC、MP3、M4A、AAC、OGG、Opus、WAV 会扫描标签；
   内嵌封面 / 同名图片、内嵌歌词 / 同名 `.lrc` 先在本机读取。Lua 音源开启时，
   缺少的封面与逐行同步歌词按歌名、歌手、专辑、时长做保守匹配：
   NetEase 为主，LRCLIB 做歌词回退，iTunes 做封面回退。
2. **和在线歌单在同一个曲库里搜索。** 搜索返回歌曲、专辑、艺术家、来源四类；
   本地结果与在线试听歌曲共用歌曲列表与播放队列。曲库有本地音乐、在线试听、
   我喜欢、专辑、艺术家五个分类，支持歌曲名 / 歌手名 / 专辑名 / 加入时间 /
   收藏时间排序。
3. **关掉 Lua 就是纯本地播放器。** 开关收在设置 → 插件与音源（设置首页分类卡片进入）。关闭后中止在途网络
   请求并阻断后续补全 / 在线搜索 / 在线歌单 / 在线播放；不显示匹配得到的封面
   与歌词，只保留本地媒体和本地来源。重启后仍保持关闭，直到再次开启。
4. **AI 能直接用。** AI 控制台与 Lua 开关都收在设置页，顶栏只保留返回；整台播放器只有一个搜索框，放在搜索页内（侧栏“搜索”进入，Ctrl+K 直达）。自带 `sulafat.cmd` 命令行，形状参考
   [Enji](https://github.com/MCDFsteve/Enji)：引擎命令（`search search --text`、
   `play --source Search --index 0`、`state`）加 UI 会话命令（`ui inspect`、
   `ui activate/edit/submit/set-bool/set-number/focus`）。运行的界面把实际挂载的
   语义控件（角色、可访问名称、状态、值）上报给引擎；CLI 读取这些控件并
   把操作派回界面执行真实的 DOM 点击 / 输入。**没有截图，没有坐标。**
5. **界面参考截图，主题强调色跟随专辑。** 深色侧栏 + 独立的搜索页搜索框 + 底部常驻
   播放栏 + 右侧可展开/收起的播放队列；首页、搜索、曲库、专辑详情、艺术家、
   歌单、正在播放（歌词舞台）、设置分类页均已实现。主题不是固定色：每张
   专辑封面在 canvas 上取主色，派生导航、按钮、进度条、歌词高亮与氛围光；
   按钮实色自动校准到 4.5:1 对比度，彩色封面取下主色，单色/无封面时由专辑
   名稳定派生。
6. **设置页参考。** 设置首页是两列分类卡片（圆角图标块 + 标题 + 说明 + 右箭头），
   对应外观与布局、音频与播放、插件与音源、存储与曲库、AI 控制台、关于 Sulafat / 天琴；
   点击进入各自的设置子页，子页可返回分类。
7. **后端是稳定对象接口。** Track、Album、Artist、Playlist/Collection、Queue、
   Source、Settings 等均有稳定 id 与 JSON 形状；新需求只增字段，不移除旧字段。
   详见 [`docs/API.md`](docs/API.md) 与 [`desktop/skills/sulafat/SKILL.md`](desktop/skills/sulafat/SKILL.md)。
8. **Windows 桌面入口可验证。** `sulafat open` 在普通桌面优先用 Edge 的应用窗口，
   失败可回退 Chrome；`LILT_BROWSER` 可指定一个浏览器。重复 `open` 发现界面在线
   时不重复开窗。全新 Edge 配置不再被同步提示挡住；窗口未连回会明确失败并写退出码
   日志，不再报成功。品牌图标、favicon 与开始菜单快捷方式见 §1 和 §3。

### 页面模型（按新增规范）

| 页面 | 实现内容 |
| --- | --- |
| 首页 | 精选专辑横幅、为你推荐（每日推荐 / 私人漫游 / 心动模式 / 反复聆听 / 深夜电台）、Lua 在线歌单、最近播放、本地专辑 |
| 搜索 | 一致结果显示：歌曲（本地 + 在线）、专辑、艺术家、来源；来源可筛选歌曲结果；历史 / 歌手快捷搜索 |
| 音乐库 | 本地音乐、在线试听（Lua 开启时）、我喜欢、专辑、艺术家；排序：歌曲名 / 歌手名 / 专辑名 / 加入时间 / 收藏时间 |
| 专辑详情 | 专辑封面与氛围、艺人、年份、曲目数、总时长、音频格式、加入日期、按曲序排列的曲目列表；可播放 / 随机 / 打开艺术家 |
| 艺术家详情 | 圆形头像 / 封面、歌曲与专辑数量、累计播放、专辑卡片、热门曲目列表；可播放 / 随机 |
| 播放队列 | 右侧抽屉；当前项、按歌曲名 / 歌手名 / 专辑名 / 时长排序、上移 / 下移、移除；操作不打断正在播放的歌 |
| 正在播放 | 大封面、专辑 / 年份、歌曲格式与码率、专辑名称、同步歌词与翻译、自动滚动、点击歌词跳转；播放 / 暂停 / 上下一首 / 模式 / 进度 / 喜欢都在本页可用 |
| 歌单 | 新建、添加 / 移除歌曲、编辑名称与说明、调整曲序、两段确认删除、播放 / 随机播放；用户歌单和内置动态歌单共用集合页 |
| 设置 | 分类卡片首页 + 外观 / 音频 / 插件 / 存储 / AI / 关于子页；外观含真实歌词字号设置与实时色板，音频含模式与音量，存储含文件夹、扫描、缓存计数 |

交互约定：左侧导航负责全局导航；底部播放栏始终提供播放控制；右侧队列桌面端
可展开收起。窄窗口下侧栏收成图标、设置网格变为一列，内容不横向溢出（目标宽度
为 1600–1700 CSS px；本机验证窗口见 §3 的说明）。

## 1. 启动与使用

环境：Windows + Node.js（本机实测 v26.15.0；用到内置 `fetch`、`WebSocket` 不需要）
+ Microsoft Edge 或 Chrome。依赖只在 `desktop/node_modules` 里（`music-metadata`），
已随工作区安装；重建时可：

```powershell
Set-Location "C:\Users\houmu\Documents\deepseek-harness\播放器"
cd desktop
$env:npm_config_cache = "..\.tools\npm-cache"
npm install --no-audit --no-fund
```

日常使用（读取默认音乐文件夹 `%USERPROFILE%\Music`）：

```powershell
cd "C:\Users\houmu\Documents\deepseek-harness\播放器"
.\sulafat.cmd open            # 启动本地服务与应用窗口；已在线时不重复打开
.\sulafat.cmd page --name library
.\sulafat.cmd stop            # 停止本地服务
```

想用一份 16 首的策展示例曲库（不额外复制 450 MB，脚本从本机 Music 建硬链接）：

```powershell
.\scripts\setup-demo.ps1
.\sulafat.cmd open --demo
```

安装当前用户的开始菜单快捷方式（不需要管理员权限，也不创建开机任务；`-Desktop` 额外建桌面快捷方式，`-Uninstall` 可移除）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Desktop
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Uninstall
```

快捷方式调用本项目的 `start-sulafat.cmd`，使用 [`desktop/public/favicon.ico`](desktop/public/favicon.ico)。
品牌原稿在 [`desktop/public/assets/sulafat.svg`](desktop/public/assets/sulafat.svg)，PNG / ICO 由
[`scripts/build-brand-assets.py`](scripts/build-brand-assets.py) 从同一组几何生成。

手工兜底：如果桌面会话不允许 launcher 直接起浏览器，可先启动服务（隐藏窗口）：

```powershell
node -e "import('./desktop/src/launcher.js').then(m=>m.openApp({demo:true,noBrowser:true})).then(r=>console.log(r.apiUrl))"
```

然后在 Edge / Chrome 打开 `http://127.0.0.1:43110/`。任何浏览器窗口都可以作为
界面会话，只要它能访问这个本地地址。

### 命令行速查

```powershell
.\sulafat.cmd --help
.\sulafat.cmd state lilt.current lilt.playing lilt.queue_at
.\sulafat.cmd search search --text "夜曲"
.\sulafat.cmd play --source Search --index 0
.\sulafat.cmd page --name now
.\sulafat.cmd ui inspect
.\sulafat.cmd ui activate --target main.nav.library
.\sulafat.cmd ui edit --target main.search.input --value "晴天"
.\sulafat.cmd ui submit --target main.search.input
.\sulafat.cmd set-lua --on false
.\sulafat.cmd set-lua --on true
.\sulafat.cmd queue-sort --by artist --direction asc
.\sulafat.cmd catalog
```

完整命令、字段、控件说明见 [`desktop/skills/sulafat/SKILL.md`](desktop/skills/sulafat/SKILL.md)
（可直接交给 AI 阅读）和 [`docs/API.md`](docs/API.md)。CLI 输出均为 JSON；退出码
`0` 成功 / `1` 命令失败 / `2` 用法错误 / `3` 应用未运行，与 Enji 相同。
`sulafat open` 只有界面发回心跳才返回 `ok:true`；试完候选浏览器仍无界面时退出码为
`1`，stderr 是 `error[ui_not_connected]`，并把浏览器退出原因写入数据目录的
`service.out.log`。这能在受限环境或首次运行提示挡住窗口时暴露问题，而不是报假成功。

> Windows 注意：本机继承的 `PATH` 里有一个多余引号，会导致 `.cmd` 里 `node`
> 找不到；`sulafat.cmd` 等启动脚本已先去掉引号再调用 `node`。若在自己的终端里跑
> `npm test` 遇到「'node' 不是内部或外部命令」，先执行
> `$env:PATH = $env:PATH.Replace('"','')`。这不是 Sulafat / 天琴 项目脚本的问题。
>
> 另：DSH 的受限 PowerShell 工具会拦掉子进程浏览器，冷启动可能返回上述
> `ui_not_connected`（日志里能看到 Edge / Chrome 的非零退出码）。日常使用请在
> 普通 Windows 终端或开始菜单快捷方式中运行；不要在受限工具沙箱里判断桌面窗口不可用。

## 2. 数据、音源与隐私

- 数据目录：默认 `%LOCALAPPDATA%\Lilt`（沿用旧名以保存已有数据）；`--demo` 默认用
  工作区 `.lilt-demo/data`。`LILT_DATA_DIR` 可覆盖普通与 `--demo` 两种模式。保存
  `settings.json`、`library.json`、`online.json`、`covers/`、`lyrics/`、独立浏览器配置
  与服务日志。
- 本地媒体优先：内嵌 / 同名封面、同名 LRC / 内嵌歌词优先；只有当本地没有时
  才下载匹配音源媒体。规则和缓存细节见 [`docs/API.md`](docs/API.md) §3。
- 匹配保守：翻唱 / 钢琴版 / 伴奏 / 现场版若不在本地标题里会被扣分，歌手不匹配
  或时长超出容差直接拒绝。会存在匹配不到的歌，不会为凑数随便贴封面或歌词。
- 在线试听：内置适配器使用 iTunes Preview，每首约 30 秒（`durationMs` 记为试听
  长度，`fullDurationMs` 保留来源完整时长）。在线歌单是 6 张编辑歌单 × 6 首。
- Lua 开关的语义：这是**内置在线适配器的开关**，不是已加载真实 Luau 插件。
  真正 Luau 沙箱和远程插件直链播放仍未接入桌面预览（见 `TODO.md` B 节）。
- 服务只监听回环地址；没有云端账号、Cookie、遥测或同步。Lua 开启时只把匹配所需
  的歌曲元数据（歌名、歌手、专辑、时长）发给音源，封面 / 歌词下载到本机缓存。

## 3. 本轮验证记录（截至 2026-12-24）

### 自动化测试（纯 Node，in-process）

```powershell
cd desktop
$env:PATH = $env:PATH.Replace('"','')   # 仅本机 PATH 引号问题
npm test
```

结果：**20 / 20 通过**（`lyrics` 4、`providers` 7、`server/server` 4、`launcher` 5，共 20 个 `node:test` 用例）。
覆盖：

- LRC 多时间戳、翻译合并、逐字标签清理、未同步歌词、二分定位；
- 错误翻唱 / 钢琴版拒绝，原版优先，iTunes 预览映射与 `600x600` 封面升级；
- 纯假音源下的完整 NetEase→LRCLIB 回退链路；
- 本地扫描、统一搜索、纯本地零网络（测试断言 provider 请求数不增）、Range 流媒体、
  播放状态回报与喜欢；
- 专辑 / 艺术家对象及详情、搜索专辑 / 艺术家 / 来源、队列移动 / 排序 / 移除 / 清空、
  设置 PATCH 与校验、歌单改名 / 说明 / 重排 / 移除 / 删除；
- CLI 的 `search search`、`play --source Search --index`、`state` 裁剪，以及
  `ui inspect/activate/page` 在无界面时返回 `requires_ui_session` / 用法错误码；
- 启动器：`LILT_BROWSER` 覆盖与内置候选都是 `{key,exe}`；Edge 退出码后回退 Chrome
  并记录尝试；全部未连回时抛 `ui_not_connected`（不再是 `ok:true`）；已在线复用不
  再派生浏览器；启动参数包含配置隔离、禁用同步提示与无手势自动播放。

### Windows 桌面启动与入口（本轮续作）

以下“普通桌面”指不经过 DSH PowerShell 文件沙箱的 Windows 进程（经工具审批），仍是
本机真实桌面，不是 mock 浏览器。隔离数据目录用 `LILT_DATA_DIR` 指向 `.tools/tmp/` 下的
演示数据副本（不含旧浏览器 profile），确认是冷启动、全新配置。完整汇总另存于
[`artifacts/desktop/launcher-brand-2026-12-24.md`](artifacts/desktop/launcher-brand-2026-12-24.md)。

- **Edge 首次冷启动（修复后）**：`sulafat open --demo` 在 **1.778 s** 返回，
  `browserKey: "edge"`、`uiConnected: true`、服务 PID 7456。真实 Edge 应用窗口
  1658×934、71 个语义控件，地址为 `http://127.0.0.1:43113/?desktop=1`。
  全新 profile 下没有上一轮出现的阻塞性“同步用户配置”提示（加入 `--disable-sync`
  并禁用 Edge 首次运行/同步推荐特性后）。
- **无手势播放（Edge）**：窗口在前台，冷启动后直接 `sulafat play --source Local --index 2`
  **1.118 s** 返回，`desiredPlaying=true`、`playing=true`、`waitingForUi=false`、
  `error=""`；位置 **0.543 → 2.152 → 4.278 s**，暂停后 `playing=false`。
- **Chrome 覆盖分支**：修复前 `LILT_BROWSER=<chrome.exe>` 会报 `internal_error`，
  734 ms 退出且留下服务；修复后**全新数据目录 1.342 s 上线**，窗口 1658×934、
  71 控件、`browserKey: "chrome"`。CLI 播放《刀马旦》**1.147 s** 返回 `playing=true`，
  位置 **0.485 → 2.076 → 3.678 s**。普通 Edge 失败后的 Chrome 回退由新增自动化
  用例覆盖；实际桌面本轮分别验证了 Edge 与显式 Chrome 两条分支。
- **已在线复用**：新实例再次 `sulafat open --demo` **210 ms** 返回 `alreadyRunning:true`、
  `browserLaunched:false`，没有新窗口。
- **受限沙箱的诚实失败**：在 DSH 的受限 PowerShell 工具内冷启动，Edge / Chrome 子进程
  分别以 `2147483651 (0x80000003)` / `4294930433 (0xFFFF7001)` 退出；修复后命令
  **1.038 s、退出码 1、`error[ui_not_connected]`**，`service.out.log` 含 launched /
  exited 两行。修复前此处会错误地 `ok:true`、退出码 0。这也把上一轮“启动器未验证”
  收敛为明确的沙箱限制：普通桌面可用，受限工具内需用普通终端 / CUA 打开。
- **品牌与快捷方式**：新增深墨底、玫红—暖金琴翼、浅金四芒星图标，SVG 源与
  `favicon.ico`（16/24/32/48/64/128/256）及 PNG 均由同一几何脚本生成；
  HTML 已改用这些资源，运行中的实例返回 200 与正确的 `image/svg+xml` / `image/x-icon`。
  `scripts/install-shortcuts.ps1` 在暂存目录成功创建开始菜单与桌面 `.lnk`，回读的
  Target / Arguments / WorkingDirectory / IconLocation / Description 正确；用保存的
  同一 `cmd.exe` 参数启动 demo，1.684 s 后服务上线、71 控件、退出码 0。当前用户的
  开始菜单已安装 `Sulafat 天琴.lnk`（普通模式；未建桌面快捷方式，也未创建计划任务）。

> 后台自动播放边界：第一次 Edge 窗口被其他窗口遮挡时，CLI `play` 曾停在
> `waitingForUi`；把刚启动的窗口切到前台后 850 ms 内开始并持续回报位置。上述
> 1.118 s / 1.147 s 是通过数据，不表示被完全遮挡的窗口也会立即播放。

### 真实外部音源（非 mock）

- 演示曲库 16 首本地 FLAC 扫描成功；**15 首**自动匹配到逐行同步歌词并写入缓存
  （NetEase 为主，LRCLIB 回退），1 首（OneRepublic《Sunshine》）保守地未匹配；
  本地内嵌封面优先保留。数据目录 `.lilt-demo/data`，扫描 / 匹配进度可在
  `lilt state lua.enrichment` 与设置 → 插件与音源查看。
- **把《孤勇者》复制到 `.tools/enrich-proof/library`，用 music-metadata 删掉内嵌封面
  与歌词（实测 before pictures=1 → after pictures=0、lyrics=0）再启动真实音源**：
  匹配到 NetEase 同一首歌（sourceId 1901371647，score 1），下载的匹配封面为
  6,822,036 字节、`coverKind: "matched"`，并得到 **67 行逐行同步歌词**（source `netease`）。
  随后 `setLua(false)`，同一首本地数据返回 `cover: null`、`lyrics.available: false`、
  `enrichment.state: "off"`、在线数量 0。这验证了「本地缺封面歌词时由音源补全；
  关掉 Lua 只剩本地媒体」。
- 真实在线歌单：6 张 × 6 首 = 36 首 iTunes Preview 试听，带本地缓存封面；
  30 秒试听长度修正后进度 / 拖动使用可播放片段。

### 实机界面与播放（经 CUA 的真实 Chrome 窗口）

- 在本机 DSH 会话里通过 CUA 打开 Chrome 窗口并加载本地服务；实际 UI 连接数为 1，
  `lilt ui inspect` 在曲库页得到 81 个真实控件，切换分类、打开专辑、艺术家、
  搜索分类、来源筛选、播放队列、设置分类、编辑歌单与移动曲序均通过控件操作走通。
- 真实音频：本地 FLAC《LOSER》经 UI 播放，状态从 `playing=false` 变为
  `playing=true`，位置由 19.245 s 前进到 21.263 s，暂停后回报 21.750 s；
  在线试听《屋頂》经界面点击播放，回报 `playing=true`、位置 19.55 s、时长 0:30。
  （只核对了界面与引擎回报，没有做人工听感确认。）
- 正在播放页加载到 42 行 NetEase 同步歌词（含中文翻译），按播放位置高亮 / 滚动；
  专辑强调色实测随封面切换：BOOTLEG 暖红、1989 (Deluxe) 琥珀、曹操 暗红，
  面板色板与按钮同步变化。设置页分类网格、外观子页字号切换落盘为 `large`
  也已通过 UI 控件验证。
- 最终布局按追加意见收紧：顶栏不再放搜索框、AI CLI 按钮或 Lua 开关；整台播放器
  只有搜索页里的一个搜索框（侧栏“搜索”或 Ctrl+K 进入），AI 控制台与 Lua 开关
  收在设置页的“AI 控制台 / 插件与音源”分类里。最终检查的四个页面均在此布局下
  重新截图。

### 最终截图（应用内容，已裁掉浏览器自带的标签栏 / 地址栏）

- [首页](artifacts/desktop/home.png)
- [统一搜索：歌曲 / 专辑 / 艺术家 / 来源](artifacts/desktop/search-unified.png)
- [正在播放：同步歌词与专辑主题](artifacts/desktop/now-playing.png)
- [设置分类网格：AI CLI / Lua 已收起](artifacts/desktop/settings.png)

### 未验证 / 已知限制

- **`sulafat open` 的沙箱边界已定位**：本 DSH 会话的受限 PowerShell 工具会拦掉子进程
  启动的 Edge / Chrome（退出码见上），因此在该工具里 `open` 会失败；已通过不经过
  该沙箱的同一桌面进程实测 Edge 优先、Chrome 覆盖与重复复用，并把结果写入 §3。
  未验证的是受限环境内部——不要把它当作桌面 launcher 不可用。自动化会话里直接
  ShellExecute 一个暂存 `.lnk` 会挂起，故快捷方式只验证了回读属性与保存的完整启动
  参数；普通资源管理器双击未作为自动化通过项宣称。
- 浏览器自动播放策略：launcher 带 `--autoplay-policy=no-user-gesture-required`，
  Edge（修复后）与 Chrome 的冷启动前台窗口都已实测 CLI 首次播放成功并推进进度。
  无该参数的普通 Chrome 窗口仍可能收到 `NotAllowedError`（`playback_error` 会说明），
  点击播放按钮会走用户手势重试；窗口被遮挡时，自动播放可能等窗口回到前台（见上方）。
- 全量个人曲库（约 1584 个音频）没有跑完整扫描 + 补全；真实数据只验证了 16 首
  策展 FLAC + 1 份剥离媒体证明。首次全量补全受网络限速与音源响应影响，会花费
  较长时间，可随时关闭 Lua 中止并保留已完成的缓存。
- 在线专辑 / 艺术家的搜索分组只来自当前在线搜索结果（可整组作为试听队列播放），
  没有独立的在线专辑 / 艺术家详情页；完整详情页目前面向本地专辑 / 艺术家。
- 在线试听为 30 秒片段，不是完整在线曲库 / 会员歌曲播放；没有下载 / 登录。
- 只实现深色主题；设置网格在 CSS 窄宽度下变为单列。截图验证窗口约为 1286×817
  和 2560×1440 物理像素（Chrome 用户配置缩放 125%），未专门跑 1600×1000 等
  常见窗口尺寸截图矩阵。
- 旧 Rust / Bern / Luau 原型的已知限制保持原样（见 §7 与 `TODO.md`）；
  Android / Linux / iOS 均没有本阶段验证，不宣称完成。
- 本预览的 AI 控件读取来自渲染进程上报的 DOM / ARIA 语义控件，不是 Windows UIA
  对原生 Bern 控件的直读；同样没有截图、没有坐标。

## 4. 工程结构

```
播放器/
├─ README.md                     本文件
├─ TODO.md                       可执行清单与剩余事项
├─ sulafat.cmd / start-sulafat.cmd   内置 AI CLI / 打开窗口（Windows CMD；lilt.cmd 为兼容别名）
├─ desktop/
│  ├─ package.json               仅依赖 music-metadata；npm test
│  ├─ src/
│  │  ├─ scanner.js              FLAC/MP3/… 元数据、内嵌/同名封面歌词、增量扫描
│  │  ├─ providers.js            NetEase / LRCLIB / iTunes 适配与保守匹配评分
│  │  ├─ engine.js               曲库、匹配队列、Lua 开关、播放、队列、歌单、搜索结果
│  │  ├─ server.js               本地 HTTP/SSE、Range 流、对象接口、UI 控件桥
│  │  ├─ launcher.js             服务启动、Edge→Chrome 应用窗口（独立配置、退出诊断）
│  │  ├─ cli.js / catalog.js     命令行、参照 Enji 的两层命令
│  │  └─ online.js               6 张在线歌单的编辑定义
│  ├─ public/                    index.html、style.css、app.js、icons.js、theme.js、字体、favicon.ico
│  │  └─ assets/                 sulafat.svg 品牌原稿与 16–512 px PNG 图标
│  ├─ skills/sulafat/SKILL.md    交给 AI 的完整使用说明
│  ├─ test/                      lyrics/providers/server/launcher 测试与纯 Node runner
│  └─ bin/sulafat.cmd
├─ docs/API.md                   对象模型、稳定接口、数据与在线行为
├─ docs/reference-lilt.png       用户提供的 UI 参考图副本
├─ scripts/setup-demo.ps1        从本机 Music 建 16 首演示硬链接
├─ scripts/build-brand-assets.py 生成 SVG / PNG / ICO 品牌资产（Pillow + NumPy）
├─ scripts/install-shortcuts.ps1 安装 / 卸载当前用户的 Sulafat 快捷方式
├─ artifacts/desktop/            最终截图与本轮记录（见文件）
├─ .lilt-demo/                   演示模式本地数据与曲库（非发布内容）
├─ .tools/                       工具链、Enji 0.7.4 参考材料、剥离媒体证明数据
└─ lilt/                         旧 Rust / Bern / Luau 工程（保留）
```

## 5. 对 AI / 自动化调用方的约定

- 启动 Sulafat / 天琴 后，`sulafat.cmd` 的每次调用只返回 JSON；成功不等于界面一定已被操作，
  `ui` 命令的 `ok` 来自界面实际执行结果，`page` 会等到 `ui.view` 变化后才返回。
- `sulafat open` 成功要求真实界面心跳：没有 UI 连回时 stdout 无成功 JSON，stderr 为
  `error[ui_not_connected]`、退出码 1，浏览器尝试与退出原因在 `service.out.log`。
  `LILT_PORT`、`LILT_DATA_DIR`、`LILT_BROWSER` 可用于隔离实例 / 指定浏览器。
- 执行 `search search --text` 后若界面在线，会激活 `main.nav.search`；`play`
  通过引擎共享状态让界面自动加载 `<audio>`。`ui inspect` 的控件目标只在当前
  页面有效，切页或开弹层后请重新 inspect。
- 推荐 AI 流程：`state` 看当前 → `search search` → `play --source Search --index N`
  → 需要操作页面时 `ui inspect` / `ui activate` → `state` 验证结果。
- 稳定接口的字段契约与新增策略在 [`docs/API.md`](docs/API.md)；不要让 AI 依赖
  截图或控件屏幕坐标，也不要依赖一次 `ui inspect` 的快照跨页面使用。

## 6. 阶段 2 的关键决定与取舍

- 先交付可运行、可验证的 Windows 预览，而不是继续把时间花在 Bern 原生生成器
  的薄 UI 上；旧原型保留以免丢失已测的音频 / Luau 策略资产。
- 在线试听选 iTunes Preview 而不是试图绕过 NetEase 版权限制：约 30 秒试听可稳定
  播放、有封面与元数据；NetEase 只用于本地歌曲的封面 / 歌词匹配（再加 LRCLIB
  回退）。这样「本地补全」是真实网络匹配，「在线搜索 / 歌单」也是真实可播放的
  源，二者都不会假装提供完整会员曲库。
- 匹配宁缺毋滥；每首结果写入本机缓存与可解释的匹配字段（provider、score、title、
  artist），便于后续手动改配或排查。
- 控件桥选择真实 DOM 事件而非直接调用后端命令：这样页面变化、弹层、队列项、
  输入草稿都与人类操作走同一路径；引擎命令层仍保持与 UI 解耦，支持没有界面时
  的后端测试 / 后续接入。

## 7. 旧 Rust / Bern / Luau 原型（保留）

旧工程在 `lilt/`，基线摘要（详细历史状态以下方各 crate 与 `TODO.md` 为准）：

- Bern 0.7.1 + XAML Islands 已在 Windows 构建并启动（旧产物约 8.4 MB）；旧界面
  可扫描 `%USERPROFILE%\Music`、播放 WAV 夹具、显示进度并切歌，记录在
  `artifacts/lilt/windows-0.1.png`。
- `lilt-domain` 3 个单测、`lilt-audio` 3 个单测、`lilt-lua` 5 个单测（清单 /
  调度 / host JSON / 网络出口策略纯函数）在旧 README 里记录为通过；本轮没有删除
  或回退这些源码，但也没有在桌面预览中运行它们。
- 旧原型仍未完成：真正 Luau ZIP 插件闭环 / HTTP 客户端 / 运行时限额、SQLite
  持久化、Android/Linux 验证、Opus 支持确认等。**不要因为桌面预览里的「Lua 开关」
  就把这些当成完成。**
- 旧的 `lilt/Cargo.toml`、`lilt/Bern.toml` 与原命令仍可用于继续 Rust 路线：

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\播放器"
$tools = "$root\.tools"
$env:RUSTUP_HOME = "$tools\rustup"; $env:CARGO_HOME = "$tools\cargo"
$env:TEMP = "$tools\tmp"; $env:TMP = "$tools\tmp"
$env:PATH = $env:PATH.Replace('"','') + ";$tools\cargo\bin;$tools\bern-cli"
cd "$root\lilt"
cargo test -p lilt-domain -p lilt-audio -p lilt-lua
cargo check -p lilt-core
```

## 8. 参考

- Lazer Lua 插件开发文档：<https://lazer.naominet.dev/docs> — 已核对并记录其 API v1 / manifest schema 1 / 独立 Lua 沙箱 / host 能力 / 歌词与播放模型，作为后续 Luau 插件实现的参考入口。本预览没有加载真实 Luau 运行时。

- 用户提供的 UI/UX 参考图：[`docs/reference-lilt.png`](docs/reference-lilt.png)；
  设置页分类卡片参考本轮用户消息中的 Lazer 设置截图。
- Enji 的命令行设计：<https://github.com/MCDFsteve/Enji>（下载 v0.7.4 便携包核对
  `bin/enji.exe --help` 与 `skills/enji/SKILL.md`；本机参考材料在 `.tools/enji-ref/`）。
- 本地接口：[`docs/API.md`](docs/API.md)；AI 说明：[`desktop/skills/sulafat/SKILL.md`](desktop/skills/sulafat/SKILL.md)。
- 音源：NetEase 公开搜索 / 详情 / 歌词接口、LRCLIB API、iTunes Search API；
  界面字体 Manrope 与 Instrument Serif（SIL OFL，随应用打包）。
- 旧阶段参考：Bern 0.7.1 源码副本 `.tools/bern-src/Bern-0.7.1/`（只读）。
