# Sulafat / 天琴 UI/UX 规划

> 版本：2026-12-24 · 范围：原生 Rust + Bern（WinUI 3 / XAML Islands）主线
> 依据：当前 `lilt/lilt-ui` 的实现、已打包截图与用户反馈（随机播放图标错误、默认按钮为直角）。
> 这不是另起 Web 设计系统：所有改动仍落在 Bern 原生控件与 `style!` 令牌内，不引入浏览器、WebView 或 Node。

## 1. 范围与设计判断

本规划不添加未经用户确认的使用时段、使用场景或用户画像。直接依据只有：

1. 现有界面事实：动态专辑强调色、大封面、左侧导航、底部播放栏与原生 Bern 控件。
2. 用户本轮明确反馈：**随机播放图标错误**；**把按钮控件改成圆角**，并规划 UI/UX。

当前可确认的问题是**控件形状与状态表达不一致**：卡片、封面和播放按钮已经很圆润，默认文字按钮/图标按钮却沿用目标平台的直角外观；播放模式按钮固定显示循环图标，与实际状态（随机播放）矛盾。本轮先修正这些确定问题，其他视觉方向不在缺少确认时擅自定调。

## 2. 设计令牌（本轮已落地）

### 颜色

保留并明确现有的语义色，不另造一套色板：

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| Ink / 主底色 | `#111116` | 主内容背景 |
| Side / 侧栏 | `#0B0B0F` | 全局导航与底栏 |
| Panel | `#16161D` | 次级面板、设置卡 |
| Panel border | `#272732` | 面板分隔与层级边界 |
| Text primary | `#F3EDE7` | 标题与正文 |
| Text secondary | `#A9A3B4` | 辅助说明、时间与元信息 |
| Accent | 当前专辑主色；无封面回退 `#F0646C` | 主按钮、进度、选中项；`on_accent` 由引擎保证对比度 |
| Hero 深红底 | `#1E1419` | 首页主推横幅 |

原则：强调色只出现在可交互或当前状态的关键处；普通面板使用中性边界，避免整屏被高饱和色淹没。

### 圆角层级

圆角表达触感与嵌套深度，而不是“所有东西一个数”：

| 层级 | 圆角 | 用于 |
| --- | --- | --- |
| 紧凑内容 | `8` | 紧凑轨道行等密集可点击内容 |
| **默认按钮** | **`10`** | 普通 `Button`、`IconButton`（本轮新增全局基础规则） |
| 导航项 | `11` | 侧栏导航、品牌标记等与默认按钮同级的控件 |
| 卡片/设置 | `16` | 专辑卡、设置卡、列表容器 |
| 主视觉/胶囊播放 | `22` | Hero、正在播放封面、圆形播放控制 |

规则：带有内嵌圆角的卡片里，子按钮的圆角应小于或等于父容器；原生窗口保持系统标题栏行为。新增按钮必须先继承默认圆角，再按需使用命名变体，不允许无意落到直角默认值。

### 字体与字阶

继续使用 Bern 的系统原生字阶（`title` / `headline` / `body` / `caption` / `code`），不引入远程字体或第二套字体文件。中文界面保持短句、动词开头；技术状态与调试数据用 `code` 或次级说明，不与主操作竞争。

### 布局

```text
┌─────────────┬──────────────────────────────────┬──────────────┐
│ 230 侧栏    │ 主内容滚动区                      │ 360 队列抽屉 │
│ 品牌/导航   │ 首页 / 搜索 / 曲库 / 详情 / 设置   │ （按需展开） │
│             │                                  │              │
├─────────────┴──────────────────────────────────┴──────────────┤
│ 底部常驻播放栏：当前曲目 | 播放控制/模式 | 进度 | 音量/队列     │
└────────────────────────────────────────────────────────────────┘
```

- 内容左对齐，主操作在视觉上集中；首页横幅是唯一“大画面”区块，其余页面使用有节奏的分组。
- 播放栏始终可达；队列用右侧抽屉，不打断播放。
- 设置继续用两列分类卡片，进入子页后保持清晰的返回路径。

## 3. 交互与状态原则

1. **状态必须真实可见**：播放模式同时显示文本与对应图标——列表循环 `repeat`、单曲循环 `repeat.1`、随机播放 `shuffle`、顺序播放 `list.bullet`；不把循环图标固定套在随机模式上。
2. **语义唯一**：同一图标不承担两个相反含义；播放/暂停、上一首/下一首与模式按钮保持足够间距。
3. **反馈靠形状和强调色**：悬停/按下只做轻微表面亮度变化；选中的导航用圆角底板和左侧标题层级表达；不新增无关的弹跳/漂浮动画。
4. **空状态给下一步动作**：曲库为空、搜索无结果、队列为空都要说明下一步（扫描、清除搜索、去曲库选歌），不使用“暂无数据”四个字结束。
5. **可达性**：每个图标按钮保留明确的中文 label 与英文对应；焦点态、缩放、最小窗口宽度下不裁切；颜色不是唯一的状态线索。
6. **规划不越界**：在线歌词/封面、Lua provider 结果接入和网络授权尚未实现，UI/UX 规划只做占位级别描述，不把它们画成已完成功能。

## 4. 自查与取舍

对照 frontend-design 的校准清单后，本轮做了以下取舍：

- **没有把所有面板都改成同一个大圆角**：卡片 16、按钮 10、紧凑行 8、主视觉 22，形成层级；这样既解决默认按钮直角问题，又不会滑向“所有东西都像 SaaS 卡片”的模板感。
- **没有更换整套配色或引入新字体**：产品已建立“深墨 + 专辑取色”的识别度，本轮优先修正形状语言与状态一致性；大改主题会在后续有完整视觉验收时单独进行。
- **没有为图标修复引入 WebView 或动态图标脚本**：Bern 的 `icon:` 只接受编译期字面量，所以把当前播放模式提升为后端快照里的 `PlaybackMode`，前端按状态选择对应图标。作者层不靠本地化文案猜模式。

## 5. 路线图

| 优先级 | 项目 | 状态/验收 |
| --- | --- | --- |
| P0 | 修正播放模式图标；播放栏、正在播放页、设置页一致 | 本轮：四态映射，原生截图验证随机播放为交叉箭头 |
| P0 | 默认 `Button` / `IconButton` 统一圆角 | 本轮：`style!` 基础规则 `corner: 10`，保留具名变体半径 |
| P1 | 按钮变体收敛：primary / secondary / destructive / plain 的形状与明暗规则 | 下一轮；补键盘焦点与最小窗口截图矩阵 |
| P1 | 设置页信息密度与插件区域的可读性 | 下一轮；真实插件状态、空/错/成功态同屏检查 |
| P1 | 队列抽屉与空状态的动作引导 | 下一轮；与播放模式图标、当前曲目高亮一起验收 |
| P2 | 在线结果、Lua provider 结果与授权状态 UI | 依赖后端能力，不在本轮范围 |

## 6. 本轮验收清单

- [x] 当前播放模式在快照中以枚举暴露，`cycle_mode` 同步更新标签与图标状态。
- [x] 播放栏、正在播放页、设置→音频三个入口的图标随模式改变：随机 `shuffle`、单曲 `repeat.1`、列表 `repeat`、顺序 `list.bullet`。
- [x] 默认按钮/图标按钮获得统一圆角；具名按钮（导航 11、卡片 16、轨道 8、圆形播放 22）不退化。
- [x] 原生构建通过；播放栏切换到随机播放的截图显示交叉箭头图标；UI/UX 截图与打包记录可复核。

### 实测记录（2026-12-24）

- 生成 CLI 驱动原生窗口依次切换：`RepeatAll` → `RepeatOne` → `Shuffle` → `Sequence`；`mode_label` 分别为列表循环、单曲循环、随机播放、顺序播放，`play_mode` 分别为对应枚举值；`ui inspect` 中播放栏模式控件 target 依次为 `player_bar.bar_mode`、`bar_mode_repeat_one`、`bar_mode_shuffle`、`bar_mode_sequence`。
- 随机/单曲循环/顺序/列表循环播放栏截图、圆角按钮截图（原生 `0.3.0-beta.2` 阶段）已随旧 artifacts 在 2026-12-28 工作区清理中移除。
- 本段验证使用 `lilt/target/bern/windows/Lilt/lilt.exe` 开发构建；随后重新打包记录见 [BETA-RELEASE.md](BETA-RELEASE.md)。
- `0.3.0-beta.2` 打包脚本实跑通过，隔离冒烟新增随机模式状态断言；最终 ZIP 解压后再次启动验证 `play_mode=Shuffle` 与 Lua 启停成功；旧冒烟截图已清理。

## 7. 追加参考：Lazer 设置页、音量条与极简侧栏（用户截图）

用户随后给了三组参考并指出“图标不要放这里，元素太多太混乱，下面的天琴[页]去掉，保持简约”：

1. **Lazer 设置页**（界面与布局 / 播放与滚动 / 交互与快捷键 / 性能与调试 / 账户与扩展）：页面由分组标题 + 圆角设置面板组成；每行左侧是标题与一句说明，右侧是下拉、开关或数值；整页没有过多装饰。
2. **Lazer 音量条**：底部只保留一个音量图标，点开后在图标上方出现竖向滑条与 `100%` 数值；不是一直横着占用底栏空间。
3. **并排对比图**：右侧 Sulafat 侧栏顶部同时有品牌图标、`Sulafat` 与“天琴 · 本地音乐”两层文字，显得元素过多。参考图左侧只有简洁的文字字标。

据此本轮追加以下实现（仍为原生 Bern 控件，不引入 Web 组件）：

| 区域 | 调整 | 说明 |
| --- | --- | --- |
| 侧栏品牌区 | 只保留 `Sulafat` 字标；删除品牌图标与“天琴 · 本地音乐”副标题 | 导航项的图标保留（与 Lazer 参考一致），减少的是品牌区的重复元素；窗口/任务栏图标仍保留应用图标资源 |
| 设置 → 音频 | 改成 Lazer 式分组设置行：上方面板外的“播放”分组标签；面板内“音量 / 播放模式 / 音频输出”三行，各行左标题+说明、右数值/滑条/模式按钮，行间分隔 | 本轮的落点先覆盖音频子页；外观/插件/存储等子页仍是旧布局，后续按同一规则收敛，不宣称所有设置子页已完成 |
| 底栏音量 | 横滑条移除，改为默认关闭的 `PopoverButton`（session `volume_open` 控制）：点按 `speaker.wave.2` 后显示 64×144 圆角音量卡，卡内是竖向 `Slider(axis: vertical)` 与 `{volume}%`；设置页仍保留横向滑条与精确数值 | 对应 Lazer 音量条参考；占用的常驻底栏空间更少，滑条仍由 backend 的 `set_volume` 权威保存。Bern 0.7.1 WinUI `PopoverButton` 的 flyout 最小宽 240 DIP，因此给它页面同色 `PopoverButton { background: #111116 }`，让 240 DIP presenter 融进页面、只在中央显示 64×144 的小卡；实测截图 `bar-volume-open.png`。首版 56 DIP 宽 Column 仍被撑成大灰方块，已废弃 |
| 在线搜索 | 搜索页新增“网易云搜索”按钮与“网易云”结果 tab；结果列表显示标题/歌手/专辑/时长/来源，点击即缓存并播放 128 kbps（详见 [PLUGINS-NETEASE.md](PLUGINS-NETEASE.md)） | 没有真实插件或 Lua 关闭时只显示说明，不显示在线结果；结果来源不在本地结果里伪装成本地曲库 |
| 账户页 | 设置总览新增“账户与扩展”卡片；账户页显示音乐平台状态（已登录账号/未登录），未登录时提供遮罩的 Cookie 输入框 + Cookie 登录 + 检查状态，登录后提供退出登录 | 只接 Cookie 登录；扫码/手机号/密码登录与导出 Cookie 未接入；Cookie 不进入快照/事件/日志；未用真实凭据验证登录 |

**自查**：这些改动只依据用户截图和明确反馈，不推断使用时段/用户画像；圆角仍按“按钮 10 / 卡片 16 / 主视觉 22”的层级，不为追求模板感把设置面板改成过度装饰。设置行采用现有深色面板和系统字体，未引入第二套字体或配色。竖向音量卡在原生 1850×1150 截图中确认为小尺寸圆角卡，关闭状态只剩底栏音量图标；不再有大灰色方块。

**待验证 / 未做**：

- 本轮新增的竖向音量 Popover、设置分组行、极简侧栏、账户页已经过 `bern check`（19 components / 1 window）与 release 构建，并在短 ASCII 路径实例完成原生截图复核（音量关闭/打开、搜索、正在播放、账户页、音频设置）。125% 系统缩放/其它 DPI 的逐像素复核未做。
- Lazer 参考中的下拉选择器/开关样式，Sulafat 现有对应控件已经具备；主题皮肤、启动自动续播、独立播放、无缝衔接、定时关闭等只是参考图里的其它软件功能，**没有照搬进 Sulafat**，也不在本次范围。
- “搜索 → 网易云”整条链路已通过插件运行时的真实网络搜索/歌词/取流测试；完整 GUI→插件→缓存→播放的单一自动化因当前测试环境的控制通道发现/权限限制仍需在最终包中复核（记录见 [BETA-RELEASE.md](BETA-RELEASE.md)）。

## 8. 正在播放页重设计（2026-12-25，用户参考图）

### 8.1 参考与问题

用户给出的参考图把舞台完全交给正在播放的音乐：整幅画面是当前封面的模糊色调，左侧放大封面、标题和歌手，右侧是不带外框的大字歌词，当前行最大、最亮。另一张底栏参考图要求：**点击底栏的当前曲目封面应当进入正在播放页**。

旧实现的准确问题是：页眉同时堆叠“NOW PLAYING · 歌词舞台”、强调色图例和曲目元信息；左栏在封面下又放了说明卡；歌词被包在独立面板中，封面、歌词、控件像三个并排设置块，既没有参考图的沉浸感，底栏封面又只是静态图片、不可点击。

### 8.2 设计决定与自查

仍使用既有深墨 / 暖白与封面强调色，不新增颜色体系或字体。改变的是层级和留白：让封面本身成为背景与主视觉，次要说明退到 caption。

| 角色 | 决定 | 理由 |
| --- | --- | --- |
| 底幕 | `Stack.now_stage`：当前封面 `fit: cover, blur: 72` 全幅铺底，叠加 `surface.canvas` 0.72 阅读遮罩与 `accent` 0.07 薄染 | 保留专辑色彩与亮暗外观的可读性，同时避免高饱和封面干扰歌词 |
| 左栏（400） | 400×400 封面、22 圆角；下方标题 36 bold / 行高 44、歌手 19、专辑 body；收藏与查看专辑为 plain 图标按钮；再下方是上一首 / 暂停 / 下一首 / 播放模式与进度 | 对照参考图的“封面—曲目信息—喜欢”重心；保留旧页的全部播放能力，不再使用信息便签卡 |
| 右栏（600） | `padding_y: 72`，九行歌词直接排在底幕上，无面板边框、无“歌词”页眉；活动行 `title3` 30 bold / 行高 40 / `accent`，其余 24 / 行高 33 / secondary；末尾单独给歌词来源 caption | 参考图的核心视觉；用字阶和强调色区分活动行，减少卡片与装饰线 |
| 空/异常态 | 无当前曲：同一舞台内居中显示图标、说明和“从第一首播放”；无歌词：右栏只显示简短说明与真实来源提示，不再写“在线歌词将在后续版本接入”的旧文案 | 空状态给下一步动作；恢复已存在的在线歌词边界 |
| 底栏入口 | 有当前曲时，封面/无封面占位包在 `Button(variant: barcover)` 中，`bar_open_now` → `go(Page::NowPlaying)`；标签包含当前曲名；无当前曲时不渲染该入口 | 封面成为明确可点击目标；悬停/按下态提示可操作；不把“尚未播放”的占位误做成入口 |

布局概念（主内容视口，底栏始终在最下方）：

```text
┌ 侧栏 230 ┬ 正在播放舞台（当前封面模糊背景 + 阅读遮罩 + 强调色薄染）────────────┐
│          │  ┌ 封面 400×400 ┐    ┌ 歌词 600（无卡片，九行窗口）────────────┐ │
│          │  │              │    │ 前文…                                  │ │
│          │  └──────────────┘    │ 当前行（30 bold · accent）              │ │
│          │  标题 36 bold / 行高 44│ 后文…                                 │ │
│          │  歌手 + 专辑 + ♥ / ▦  │                                       │ │
│          │  ◀  ⏸  ▶  ↻ 模式标签   │ 来源 caption                           │ │
│          │  ───── 进度条 ─────   │                                       │ │
│          │  格式/音质 caption    └───────────────────────────────────────┘ │
│          ├──────────────────────────────────────────────────────────────────┤
│          │ 底栏：[封面按钮] 曲名/歌手   控制/进度   音量/队列                │
└──────────┴──────────────────────────────────────────────────────────────────┘
```

自查：没有把所有东西继续做成相同圆角卡片；唯一的“大画面”就是专辑本身。页眉、swatch 图例、说明卡和歌词面板边框都被去掉，但保留了动态强调色、喜欢/查看专辑、完整控制、进度、九行歌词与歌词来源。空状态修复时额外确认：空分支也必须保留可伸缩的 `ScrollView`，否则舞台只按内容高度收缩、底栏会停在页面中部。

### 8.3 实测记录（Windows 原生）

证据目录原为 `artifacts/native-now-playing-20261225/`（旧截图已于 2026-12-28 清理）；真实窗口截图为 1850×1150 px，应用、CLI 与隔离数据目录均置于短 ASCII 测试目录，使用隔离的 `LILT_DATA_DIR`。当前保留的最新原生截图为 `artifacts/native-now-playing-20261227/`。

- 参考主图：`now-playing-idol-dark.png` / `now-playing-idol-light.png`（专辑《アイドル》，高饱和封面，亮暗各一张）。
- 深色封面与歌词：`now-playing-lyrics-dark.png` / `now-playing-lyrics-light.png`（Enemy 封面；歌词来自隔离曲库里为排版测试准备的合成同名 LRC，不是实际歌词，也未联网）。
- 无歌词态：在加入合成歌词夹具前，真实原生窗口中核对过右栏“这里会显示逐行同步歌词”的说明；最终构建的主验收图使用有歌词夹具，未另列无歌词截图。
- 空播放态：`now-playing-empty-dark.png`，底栏保持贴底，中央给“从第一首播放”，无当前曲时不存在 `bar_open_now`。
- 底栏入口：`home-bar-before-click.png` 是点击前（アイドル，首页，底栏有封面）的实拍；真实控件 `ui inspect` 显示 `player_bar.bar_open_now`，标签为“打开正在播放页：アイドル”。`ui activate` 后 `state.page` 从 `Home` 变为 `NowPlaying`；在 `Library` 对 Enemy 重复，同样进入 `NowPlaying`。
- 页面控件：`ui inspect` 含 `now_page.now_favorite`、`now_page.now_open_album`、`now_page.now_prev`、`now_page.now_pause`、`now_page.now_next`、`now_page.now_mode`、`now_page.now_seek`。收藏按钮使 `current_favorite` 从 `false` 变 `true` 后已恢复；暂停→`playing=false`，恢复→`playing=true`。
- 最小窗口 1360×740：`now-playing-min-dark.png` 显示舞台仍完整占宽、底栏仍贴底，左栏需要垂直滚动才能看到下方控制；没有把它写成完整一屏无滚动。默认 1480×920 下整页信息与控件同屏。
- 最终构建验收：`cargo fmt --all --check` 通过；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` 为 **62 passed / 2 ignored live**；`bern check --target windows` 为 **19 components / 1 window**；`bern build --target windows --release` 通过。

未做：全量个人曲库回归、100%/125%/150% 独立缩放矩阵、真实网易云歌词/账号在此次 UI 测试中的回归，以及新发行包。本次只验证 Windows 原生构建和上述隔离数据夹具。

## 9. Android 竖屏布局（2026-12-25，已随后续版本发布）

### 9.1 设计判断

- 此前 Android 只有桌面外壳：侧栏 + 三列底栏 + 队列抽屉在竖屏宽度下不可用（侧栏吃宽度、表格列溢出、控件目标过小）。本轮用 Bern 响应式能力解决，而不是做第二套界面：`Bern.toml` 新增 `[layouts] compact_below = 900`，手机竖/横屏（<900 dp）自动走 compact 分支；Windows `min_width = 1360`、Linux 桌面不会低于断点，**桌面渲染路径不变**。
- 竖屏范式取移动端音乐 App 共识：底部 5 tab 导航（首页/搜索/音乐库/歌单/设置，专辑与艺术家折叠进“音乐库”tab、歌单详情折叠进“歌单”tab，不增设 tab）；播放条常驻 tab 上方（迷你条，非全宽底栏）；正在播放页是独立全幅舞台页（从迷你条封面进入）；队列用原生 `BottomSheet` 而不是抽屉。
- 触摸优先：tab/迷你条按钮 ≥30 px 高、图标+短标签；列表行在 compact 下把“艺术家/专辑”独立列折叠为标题下第二行（`艺术家 · 专辑`，超宽截断），避免横向列；专辑卡 `Grid(min_width: 190/260)` 在 Compose 上按屏宽自然降为 1–2 列，无需分支。
- 保持跨端同一动作语义：compact 的迷你条/播放页/设置仍调用与桌面完全相同的命令（`toggle_pause`、`next_track`、`set_volume`、`cycle_mode` 等），expanded 路径的控件 id 全部保留，自动化脚本不受影响。

### 9.2 结构与关键 id

```text
Adaptive(root_shell)
├─ expanded  侧栏 + 页面/正在播放 + 底栏 + 队列抽屉（原有）
└─ compact   Column
   ├─ page ScrollView（NowPlaying 时是 now_page 全幅舞台）
   ├─ mini_bar   mini_open_now(封面→正在播放) mini_prev mini_play/pause mini_next mini_queue
   ├─ tab_bar    tab_home tab_search tab_library tab_playlist tab_settings（各 _on 高亮变体，accent 底色）
   └─ queue_sheet BottomSheet(detents: large, drag_indicator:)  复用 queue_sort_*/queue_play_row/queue_up/queue_down/queue_remove
```

- 各页 compact 变体：`home_hero`（118 封面两列 + 全宽播放）、`daily_row`/`recent_row`/`track_row`/`online_track_row`/`playlist_track_row`（两行折叠）、`library_header`/`library_controls_row`（分类与排序分行）、`album_hero`（132 封面窄栏 + 按钮行）、`playlist_hero_row`（操作按钮 `Flow` 换行）、`now_layout`（单列 280 封面、28 px 标题、控件/进度同列、新增 `now_queue`，歌词活动行 24/33、其余 19/27）、设置 `appearance_mode_row`/`settings_volume_row`/`settings_mode_row`/`storage_scan_row`（堆叠式）。
- BottomSheet 关闭：scrim 点击或系统返回手势，动作 `draft.queue_open.set(false)`；`queue_open` 是 session draft，不写快照。

### 9.3 存储与权限 UI（关联改动）

- 设置→存储文案去硬编码：平台名来自快照 `platform_label`（如 `Android arm64` / `Windows x64`），路径来自运行时 `data_dir`；Android 额外显示“共享存储权限”块，`grant_storage_btn`（“前往授权”）跳系统所有文件访问页，已授权时按钮禁用并说明。（2026-12-27 FEAT-017 更新：Android 改用系统文件夹选择器 SAF 选择媒体库，设置→存储显示 `folder_label` 与 `pick_folder`/`rescan_folder_android`，不再申请全部文件访问，上述权限块已移除；预览图 `vibe_images/sulafat-android-saf-storage-preview.png`，真机未验证。）
- 扫描输入框在 compact 下全宽、按钮分行；未授权扫 `/storage/` 返回 `storage_denied` 提示而不是空扫描。

### 9.4 验证边界（诚实记录）

- 已验证：`cargo fmt --all --check`；测试 **64 passed / 2 ignored**（backend 新增 `library_folder` 往返与 `platform_label` 两测）；`bern check` windows 与 android 均 **23 components / 1 window**（DSL 语法、id 唯一性、属性合法性在 check 期校验）。
- **未验证**：本机无 adb 设备，compact 布局没有真机/模拟器实拍；Windows 端宽度恒 ≥1360，expanded 实拍只证明桌面路径无回归。APK 构建（`bern package --target android`）与 Windows release 本轮未重跑。tab 触达区域、BottomSheet 拖拽手感、系统返回关闭、授权跳转回流都待真机确认。

## 10. Android 紧凑端统一视觉（2026-12-31，设计预览待确认）

### 10.1 问题（用户真机截图）

用户反馈“目前 Android 界面太割裂了”。对照两张 1080×2400 级真机截图与 `lilt-ui` 源码，割裂不是单点配色，而是**两套界面语言同时存在**：

1. **正在播放页**是整屏专辑染色（封面模糊背景 + 0.82 画布遮罩 + 0.05 强调色染色），**其他页**是米白纸面；顶部的 `Sulafat · 天琴` 系统标题栏又是纯白，与两者都不一致。
2. **底部 Chrome**：迷你播放条与标签栏是两张各自带阴影、各自圆角的悬浮卡片，压在页面内容上；而页面内的列表、设置、歌单又是另一种圆角描边卡片。
3. **选中态语义混用**：标签栏选中是强调色实心胶囊且横向撑开（切换时整排位移），分类胶囊选中又是深色实心（与强调色无关），正在播放是整屏染色 + 强调色按钮。
4. **手机宽度下的网格退化**：专辑网格 `min_width: 190` 在约 350dp 内容宽度下只能是 1 列，搜索结果里的专辑封面被拉到整屏宽；艺术家网格 `min_width: 260` 同样退化。首页推荐卡仍是桌面四联拼图卡，手机端被挤压。
5. **信息重复**：正在播放页先有大封面 + 标题/歌手/专辑，下面又重复一行封面 + 曲名 + 红心；搜索页章节标题右侧显示一次“第 1 / 1 页”，翻页行再显示一次；多处有“滚动歌词与翻译可在右上角切换”“点选一行即可从这首歌开始播放”这类说明句。
6. **控件堆叠**：正在播放紧凑端把音量图标塞进传输控制行（Android 有系统音量键）；“音质 / 下载 / 专辑”与“喜欢 / 播放控制 / 队列”是两套并行的操作行，主播放键不够突出。

### 10.2 统一系统（预览已按此绘制）

保留 Sulafat 既有的识别：暖瓷/深墨画布 + 专辑封面取色强调 + 原生控件。不引入新字体、不更换主色板。

| 令牌 | 浅色 | 深色 | 用途 |
| --- | --- | --- | --- |
| canvas | `#F5F1EC` | `#111116` | 每页唯一画布 |
| surface | `#FFFCF8` | `#17171F` | 卡片、列表、输入框、播放台 |
| ink / muted / line | `#251F1D` / `#6D605B` / `#E6DDD3` | `#F3EDE7` / `#A9A3B4` / `#272732` | 正文 / 次级 / 1px 描边 |
| accent / on_accent | 封面取色（截图样例 `#C61527`，无封面回退 `#F0646C`） | 封面取色（样例 `#F0646C`） | 唯一选中/播放色 |
| well | `#F3E5E1`（文字 `#B43745`） | `#23161C`（文字 `#FFB3AF`） | 无封面占位 |

- **形状层级**：卡片/列表 `16`；输入框、按钮、迷你封面 `14`/`10`；专辑封面 `14`（正在播放 `22`）；分类/标签胶囊 `999`（标签选中胶囊高 `29`、宽 `50`）。底栏不再有圆角与阴影。
- **唯一选中色**：标签栏选中 = 实心强调色胶囊 + 强调色标签文字；分类胶囊选中 = 强调色实心；正在播放行 = 强调色 8.5% 浅底 + 强调色标题；当前进度/主播放键/红心 = 强调色。其余一律次级文字色。
- **页头**：手机端只保留“页面标题 + 一行摘要（可无） + 右侧最多一个图标动作”；移除 `SULAFAT · LYRA`、`LIBRARY` 这类眉标；空状态文案缩为一句说明 + 一个下一步动作（沿用既有空状态原则）。
- **播放台**：贴底、全宽、`surface` 底、顶部 1px 描边；上排迷你条（42dp 封面 + 曲名/歌手 + 播放键 + 下一首 + 队列，高 60dp），下排五等分标签（图标 + 文字，选中为强调色胶囊，高约 62dp），最下留给系统手势安全区。页面滚动区在播放台上方截止，不再浮在卡片下面。
- **缩略图与网格**：手机端专辑 `Grid(min_width: 140)`、艺术家 `min_width: 160`；桌面维持 `190`/`260` 不变。每日推荐卡改为“顶部 4 联封面条 + 名称/一行说明 + 播放键”的紧凑卡，手机端 2 列。
- **正在播放**：沿用同一画布，仅顶部保留极淡的强调色径向晕染（实现可用模糊封面 + 更重的画布遮罩近似）；页头：返回 + 歌词切换 + 歌曲信息；封面 320dp / 圆角 22；信息区只出现一次（标题 26/32 bold、歌手 16 强调色、专辑 13 次级）；工具行：音质胶囊、下载（仅在线）——右侧喜欢、查看专辑；进度条 + 时间；控制行：播放模式、上一首、主播放/暂停（64dp 强调色圆）、下一首、队列。移除紧凑端音量按钮、移除“滚动歌词与翻译可在右上角切换”提示与重复的曲目行。

### 10.3 落地清单（确认后实施）

1. **样式令牌**（`lilt/lilt-ui/src/lib.rs` `style!`）：`Stack.mobdock`/`Stack.mobmini` 合并为贴底播放台样式（去掉 shadow 与圆角、统一 surface/border）；`Button.tab`/`tab_on` 改为固定等分槽位 + 选中强调色胶囊（不再靠文字撑开）；`Button.mobchip_on` 从深色实心改为强调色实心；新增紧凑页头/工具行/迷你条的命名样式避免散落硬编码。
2. **`mobile_shell` / `tab_bar` / `mini_bar`**：`mobile_shell` 内边距从 `18` 改 `20` 左右、去掉播放台的 `padding_x/padding_y` 悬浮；`mini_bar` 高度 60、封面 42、去阴影；`tab_bar` 五等分、固定图标胶囊；保留全部既有控件 id（`tab_home`/`tab_search_on`/`mini_pause` 等）与命令绑定，CTA 与自动化不受影响。
3. **页头统一**：`search_page`、`home_page`、`library_page`、`playlists_page` 的 compact 分支改为“标题 + 一行摘要”；首页 `发现音乐` 改为 `首页` 或与标签统一；`library_page` 去掉表头行与“点选一行…”说明；`playlists_page` compact 分支收敛新建歌单卡与分组标题。
4. **搜索页**：compact 搜索框改为软填充（或保留原生输入但收敛描边/圆角，具体取决于 Bern `TextInput` 可覆盖令牌）、搜索键为强调色方按钮；分类胶囊一行可横向滚动；`app.page_label` 只在 `has_prev || has_next` 时渲染翻页行，并从章节标题移除重复页码。
5. **网格与卡片**：`AlbumCard` 调用点按 `window.compact` 分支使用 `min_width: 140`；艺术家使用 `min_width: 160`；首页推荐数组改为紧凑变体；列表行保持固定 44dp 红心列与 40dp 更多列（不重复 `FIX-069` 的问题）。
6. **`now_page` 紧凑分支**：`now_stage` 背景收敛（模糊封面保留但遮罩更重 / 染色更淡，或直接画布 + 顶部染色近似）；重排 `now_actions_compact` 与 `now_controls_compact`；删除紧凑分支里的迷你曲目行与说明句；保留 `now_collapse`、`now_show_lyrics`/`now_show_cover`、`now_info_toggle`、`now_open_artist`、`now_quality_picker`、`now_download`、`now_open_album`、`now_favorite`/`now_unfavorite`、`now_seek`、`now_play`/`now_pause`、`now_prev`/`now_next`、`now_mode*`、`now_queue` 等既有 id 与命令（如去掉紧凑端 `now_volume`，仅移除该 compact 入口并同步测试脚本）。
7. **Android 去掉白色 `Sulafat · 天琴` 系统标题栏**：拟仅 Android 使用 `chrome: unified`（Bern Compose 后端在 unified 窗口下不自动画 TopAppBar），桌面 `Window` 维持原 chrome；需 `bern check --target android` 与 `bern eject --target android` 核对生成 Kotlin 传入 `unified = true`，并实机/原生预览确认状态栏区域配色。若该路在 Android 上不可行，退路是接受系统标题栏但把页面内容与状态栏颜色对齐，不修改桌面窗口外观。

### 10.4 预览与验证边界

- 预览文件：`vibe_images/sulafat-android-unified-mockup.html`（可重复渲染的源）、`vibe_images/_shared/shinedown-threat.jpg`（从用户截图裁出的封面，仅作示意）、`vibe_images/sulafat-android-unified-light-preview.png`（首页/搜索/音乐库/歌单/正在播放）、`vibe_images/sulafat-android-unified-dark-preview.png`（首页/搜索/正在播放）、`vibe_images/sulafat-android-unified-search-preview.png`、`vibe_images/sulafat-android-unified-now-playing-preview.png`、`vibe_images/sulafat-android-unified-now-playing-dark-preview.png`。
- 预览为 390×844 dp 静态 HTML 示意（用无头 Chrome 渲染），**不是 Android 实机截图**；示例曲目/歌单名仅作占位，库统计与歌单数量仅示意排版。实际控件文案、空状态与数据以 `lilt-ui` 实现为准。
- 本轮**未改 `lilt-ui`、未跑构建/测试、未在真机验证**；用户确认方向后才进入实现与原生验证（`bern check --target windows`/`android`、Android `cargo check`、必要的 Windows release 构建与截图/真机 APK）。

### 10.5 实现结果（2026-12-31，用户已确认；10.2/10.3 的细节以本节为准）

按用户连续确认与追加意见落地，最终版本与 10.2/10.3 的差异如下：

1. **正在播放紧凑页结构**（`now_layout` 的 compact 分支，最终）：
   ```text
   返回          …（更多）

   大封面（280 dp）居中

   歌词预览（最多 4 行：当前行 + 后 3 行；当前行强调色，其余次级色；
             每行按开关附翻译 / 罗马音）

   [剩余空间]

   曲名 / 歌手链接 / 专辑
   音质 ▾   下载（仅在线）            ♥    ▦
   ───── 进度条 ───── 时间
   模式   上一首   播放/暂停（强调色圆）   下一首   队列
   ```
   - 封面视图不再整屏染色：紧凑端不再绘制模糊封面与画布遮罩，直接用 `now_stage` 的统一画布（桌面大/中/展开布局保持原模糊封面氛围）。
   - 删除紧凑端底部重复的“小封面 + 曲名 + 红心”行与音量按钮；曲目信息与工具行从封面下方下移到进度条上方，进度条与播放控件（含进度条）固定在页面底部，上半区（封面 + 歌词预览）可滚动。
   - 无歌词时不渲染任何空歌词提示（删除“这里会显示逐行同步歌词 / 本地文件中没有找到逐行歌词 / 本地歌曲先读取内嵌歌词或同名 .lrc…”三段），只保留大封面与底部曲目信息。
   - 歌词视图（完整逐行歌词）仍由菜单切换；在该视图只显示歌词滚动区与底部进度/播放控件，曲目信息与工具行隐藏。
2. **`…` 更多菜单**：`now_more` 从原生 `Menu` 改为 `PopoverButton` + 自绘选项（`now_more_open` session 状态；`Watch` 监听封面/歌词、翻译、罗马音、歌曲信息状态变化后自动收起）。选项顺序：封面 / 歌词（勾选当前视图）→ 分隔 → 翻译（仅当 `has_lyrics_translation`）→ 罗马音（仅当 `has_lyrics_romanization`）→ 分隔 → 歌曲信息。label 使用“翻译”“罗马音”，不再使用“翻译显示”；没有对应歌词轨道时该项不渲染，而不是禁用。`now_show_cover` / `now_show_lyrics` / `now_lyrics_translation` / `now_lyrics_romanization` / `now_info_toggle` 仍保留为控件 id。
3. **歌词预览与罗马音数据**：
   - `lilt-protocol`：`LyricLine` 新增 `romanization: String`；`Snapshot` 新增 `lyric_preview: Vec<LyricLine>`、`has_lyrics_translation`、`has_lyrics_romanization`。
   - `lilt-backend`：`LyricEntry` 新增 `romanization: Option<String>`（serde default）；`parse_online_lyrics_value` 支持 `romanization` / `romanLyric` / `romaji` / `rlyric` 字符串轨道并按时间戳差 ≤1 秒与原文行对齐；`sync_lyrics_inner` 按当前行截取最多 4 行生成 `lyric_preview`（第一行 `active=true`，其余 `active=false`），并刷新两个轨道可用性标记；无当前歌词时清空预览与标记。
   - 显示开关：`Persist.lyrics_hide_translation`（默认 false，保持翻译默认显示）与 `Persist.lyrics_show_romanization`（默认 false）；`Backend` 初始化时写回状态；新增命令 `set_lyrics_translation(visible)` / `set_lyrics_romanization(visible)`（`lilt-protocol` ↔ `lilt-core` delegate ↔ `lilt-backend`）。翻译/罗马音开关同时作用于桌面三档歌词行、紧凑完整歌词行与 4 行预览。
4. **其他页面最终落点**：搜索分类用自绘 `mobchip`/`mobchip_on`（强调色实心选中）；专辑/艺术家网格在 compact 下分别 `min_width: 140/160`（桌面保持 `190/260`）；艺术家卡片 compact 为竖排头像 + 名字 + 曲目数（避免双列横排截断）；首页推荐 compact 为 4 列小拼图 + 名字 + 播放键，仍按 `has_rec_*` 隐藏空组；单页结果在 compact 隐藏翻页条；音乐库 compact 去掉列表表头；歌单/设置页头隐藏眉标。`Stack.panel` 圆角改为 16。
5. **Android 顶栏与底色**：`cfg` 属性不能加在 Bern 组件上（collector 限制），且无法用 `chrome: unified` 做仅 Android 条件；改为在 `scripts/patch-android-runtime.py` 追加构建期补丁：把 `BernRuntime.kt` 中自动顶栏条件 `val bar = !unified || sheet || …` 改为 `val bar = sheet || …`，使主窗口（无显式 title/back/toolbar）不绘制系统顶栏，同时 sheet、自带标题/返回/工具栏的窗口不受影响；该补丁只由 `scripts/linux-cargo-wrapper.sh` 在 Android glue 构建时注入，桌面代码不变。`lilt-backend::make_palette` 在 `cfg!(target_os = "android")` 分支追加 `surface.canvas`、`surface.panel`、`surface.raised`、`text.primary`、`text.secondary`、`control.border`、`selection.background`、`selection.foreground` 角色，让 Compose 的 Scaffold/状态栏区域使用画布色而非动态壁纸色。
6. **验证记录**：`cargo fmt --all --check` 通过；离线 `cargo test --locked --offline --workspace` **186 passed / 4 ignored**（backend 115、lua 57 等；新增 `lyric_preview_keeps_current_and_next_line_with_source_flags`，扩展罗马音解析断言）；`cargo clippy --locked --offline --workspace -- -D warnings` 通过；`cargo deny --offline check` 为 `advisories ok, bans ok, licenses ok, sources ok`；`bern check --target windows` / `--target android` 均 **52 components / 3 windows**；Android `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过。Windows release 以临时 412 dp 窗口 / 紧凑断点构建隔离实例（8 张真实专辑 + 1 首带封面与 LRC 的 Shinedown 测试曲；构建后恢复 `Bern.toml` 与窗口尺寸），原生截图核对：首页四组推荐、搜索（含竖排艺术家卡）、音乐库、歌单、设置、正在播放 4 行歌词预览、翻译关闭后即时隐藏、无歌词只显示大封面、深色外观；`ui inspect` 核对弹出层在存在翻译时列出「翻译」、当前歌词无罗马音时不出现「罗马音」，并在关闭翻译后确认弹出层自动收起。**未做**：Android 真机/模拟器实拍（含运行时顶栏补丁、Android palette 角色在真实 Compose 构建与设备上的显示）、用真实在线插件验证罗马音轨展示（只有单测与解析级验证）、Linux 实测、Android APK 打包。
7. **预览文件**：设计示意源 `vibe_images/sulafat-android-unified-mockup.html`（浅色 6 屏：首页/搜索/音乐库/歌单/正在播放/更多菜单；深色 3 屏）与 `vibe_images/sulafat-android-unified-{light,dark,search,now-playing,now-playing-menu}-preview.png`；原生紧凑布局截图合成 `vibe_images/sulafat-android-native-light-preview.png`（首页/搜索/音乐库/正在播放/歌词视图/无歌词）与 `vibe_images/sulafat-android-native-dark-preview.png`（首页/搜索/正在播放）。示例曲目、歌单名与库统计仅作排版示意；原生截图为 Windows WinUI 3 以 412 dp 宽度渲染的 compact 分支，**不是 Android 真机截图**。10.2/10.3 中关于“正在播放工具行仍在封面下”“只有菜单禁用态”“拟用 chrome: unified”的描述已被本节取代。
