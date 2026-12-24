---
name: sulafat
description: "操作运行中的 Sulafat / 天琴 本地优先音乐播放器（产品名 Sulafat / 天琴；内部 id 仍为 lilt，0.2.0）。读取界面控件、搜索本地与 Lua 在线音源、播放歌曲、管理队列/歌单/页面。"
---

# Sulafat / 天琴 播放器

Sulafat / 天琴 用本地 Node 服务承载引擎与曲库，用 Edge / Chrome 应用窗口显示界面。
命令行参考 Enji 的两层结构：**引擎命令**直接读写共享状态，**UI 会话命令**
读取并操作运行中界面挂载的真实语义控件。二者输出 JSON，不使用截图或坐标。

## 命令入口

- 项目根目录：`sulafat.cmd`（推荐给 AI / 终端；`lilt.cmd` 为兼容别名）；`start-sulafat.cmd` 打开桌面界面。
- 从本文件所在位置：`..\..\..\sulafat.cmd`。
- 直接调用：`node desktop\src\cli.js`。
- 先运行 `sulafat open` 或 `sulafat open --demo`；`sulafat state` 只读取已运行的实例，
  不会启动第二个实例。
- 服务只监听 `127.0.0.1:43110`（可用 `LILT_PORT` / `LILT_API` 覆盖）。

每次运行等待结果并打印 JSON。退出码：`0` 成功，`1` 命令失败
（stderr 为 `error[code]: message`），`2` 用法错误，`3` 应用未运行或连接中断。
参数写成 `--name value` 或 `--name=value`。

`sulafat open` 只有在界面发回心跳后才返回成功；已在线实例返回 `alreadyRunning:true`
且不重复开窗。浏览器都未连回时 stderr 是 `error[ui_not_connected]`、退出码 1，
浏览器尝试与退出原因写到数据目录 `service.out.log`。`LILT_DATA_DIR` / `LILT_PORT`
可隔离实例，`LILT_BROWSER` 指定唯一浏览器候选。受限 DSH 工具沙箱会阻止子进程
浏览器，桌面启动需在普通 Windows 终端或开始菜单快捷方式中运行。

```sh
sulafat --help
sulafat catalog
sulafat sessions
sulafat state
```

## 交给 AI 的最短流程

```sh
sulafat search search --text "夜曲"
sulafat play --source Search --index 0
sulafat state lilt.current lilt.playing lilt.queue_at
sulafat page --name now
```

`search` 同时搜索本地曲库和 Lua 在线音源（若开启）。结果的歌曲顺序是
`local` 在前、`online` 在后，`--index` 使用这个统一顺序。`play` 会从选中的
歌曲开始播放，直到队列结束，保持播放模式。

纯 UI 控件流程：

```sh
sulafat ui inspect
sulafat ui edit --target main.search.input --value "晴天"
sulafat ui submit --target main.search.input
sulafat ui activate --target main.nav.library
sulafat page --name library
```

## 引擎命令

`sulafat <command> [--param value]...`：

| 命令 | 参数 | 说明 |
| --- | --- | --- |
| `search search` | `--text` | 统一搜索，输出本地 / 在线歌曲、专辑、艺术家、来源 |
| `search clear` | — | 清空当前搜索词与结果 |
| `play` | `--source` `--index` `[--playlist]` | 来源：`Search`、`Local`、`Favorites`、`History`、`Playlist` |
| `play-queue` | `--index` | 播放队列中的某一首 |
| `remove-from-queue` | `--index` | 移除队列项；移除当前项时保持原播放/暂停状态接续 |
| `move-in-queue` | `--from` `--to` | 移动队列项，不中断当前歌曲 |
| `queue-sort` | `--by` `[--direction]` | 按 `title` / `artist` / `album` / `duration` 排序，当前播放不断 |
| `clear-queue` | — | 清空队列并停止播放 |
| `toggle` | — | 暂停 / 继续 |
| `next-song` / `previous-song` | — | 下一首 / 上一首 |
| `next-mode` | — | 列表循环 → 单曲循环 → 随机 |
| `set-mode` | `--mode` | `loop` / `one` / `shuffle` |
| `seek` | `--progress` | 0–1 的播放比例 |
| `set-volume` | `--volume` | 0–100 |
| `toggle-like` | — | 喜欢 / 取消喜欢当前歌曲 |
| `set-favorite` | `--trackId` `--favorite` | 指定歌曲喜欢状态 |
| `set-lyrics-size` | `--size` | `standard` / `large` / `xlarge` |
| `set-lua` | `--on` | 开启或关闭 Lua 在线音源；关闭后立即停止在线播放且后续不触网 |
| `rescan` | `[--folder]` | 后台增量重新扫描当前或指定文件夹 |
| `add-folder` | `--folder` | 切换音乐文件夹并开始扫描 |
| `page` | `--name` | 通过运行中界面的导航控件切页（见下） |

`page --name` 支持：`home`、`search`、`library`、`favorites`、`settings`、
`now`、`back`。`page` 实际派发的是对当前控件注册表里对应导航 / 返回按钮的
点击，不是改变后端页面变量；窗口未开时返回 `requires_ui_session`。
`back` 会点击 `main.top.back`（若存在），可返回上一页、返回设置分类或收起歌词页。

## 只读查询

`state` 输出结构：

```json
{ "revision": 12, "values": { "lilt": { }, "lua": { }, "library": { }, "search": { }, "settings": { }, "ui": { } } }
```

常用字段：

- `lilt.current`、`lilt.current_id`、`lilt.playing`、`lilt.desired_playing`、
  `lilt.waiting_for_ui`、`lilt.playback_error`
- `lilt.queue`、`lilt.queue_ids`、`lilt.queue_at`、`lilt.mode`、`lilt.progress`、
  `lilt.position_ms`、`lilt.duration_ms`、`lilt.volume`
- `lilt.local`、`lilt.local_count`、`lilt.online_count`、`lilt.scanning`、
  `lilt.favorite_ids`、`lilt.history`
- `lilt.page`、`ui.view`、`ui.collection_id`、`ui.album_id`、`ui.artist_id`、
  `ui.section`、`ui.connected`、`ui.controls`
- `search.query`、`search.local`、`search.online`、`search.results`、
  `search.albums`、`search.online_albums`、`search.artists`、
  `search.online_artists`、`search.sources`
- `lua.enabled`、`lua.loading`、`lua.error`、`lua.playlists`、
  `lua.enrichment`、`settings.appearance`、`settings.audio`、
  `settings.plugins`、`settings.storage`

`state` 可只取字段：`sulafat state lilt.current lilt.playing search`，或使用
`--path` / `--fields`。`sessions` 列出有心跳的界面；`catalog` 输出完整命令目录
（运行中的实例会返回含新命令的目录）。

## 驱动运行中界面的真实控件

```sh
sulafat ui inspect
```

输出数组，每个 `ControlInfo` 包含：

- `target`：稳定控件身份，来自界面实际挂载的控件（如 `main.nav.library`、
  `main.search.input`、`main.library.track.0.play`、`main.queue.item.2.remove`）
- `window`：`main`
- `role`：`button`、`textbox`、`searchbox`、`slider`、`switch`、`combobox` 等
- `label`：解析出的可访问名称
- `enabled`、`value`，开关还有 `checked`

操作命令：

| 命令 | 参数 | 作用 |
| --- | --- | --- |
| `ui activate` | `--target` | 像用户一样点击按钮 / 链接 / 导航 / 卡片 / 歌词行 |
| `ui edit` | `--target` `--value` | 改写文本输入框草稿（不提交）；重复执行幂等 |
| `ui submit` | `--target` | 提交文本框（例如提交搜索） |
| `ui set-bool` | `--target` `--value` | 设置开关 / 复选框（是否切换由当前状态决定） |
| `ui set-number` | `--target` `--value` | 设置滑块并提交（音量、进度等 0–100 界面值） |
| `ui focus` | `--target` | 聚焦控件 |

错误包括 `requires_ui_session`、`target_not_found`、`target_unavailable`、
`ui_timeout`。隐藏或禁用的控件不会被激活；输入 `ui edit` 后需要 `ui submit`。

### 页面与主要控件

| 页面 | 导航方式 | 主要目标示例 |
| --- | --- | --- |
| 首页 | `main.nav.home` | `main.home.hero.play`、`main.home.mix.daily.open`、`main.home.hero.next` |
| 搜索 | `main.nav.search` | `main.search.input`、`main.search.tab.albums`、`main.search.tab.artists`、`main.search.tab.sources`、`main.search.source.online`、`main.search.album.0` |
| 曲库 | `main.nav.library` | `main.library.tab.local/online/favorites/albums/artists`、`main.library.sort`、`main.library.album.0`、`main.library.artist.0`、`main.library.track.0.play` |
| 专辑 | `main.library.tab.albums` 后激活 `main.library.album.N` | `main.album.play`、`main.album.shuffle`、`main.album.artist`、`main.album.track.0.play`、`main.album.back` |
| 艺术家 | `main.library.tab.artists` 后激活 `main.library.artist.N` | `main.artist.play`、`main.artist.shuffle`、`main.artist.album.0`、`main.artist.track.0.play` |
| 歌单 / 专辑集合 | `main.sidebar.playlist.N` 或卡片控件 | `main.collection.play`、`main.collection.shuffle`、`main.collection.edit`、`main.collection.track.0.more` |
| 正在播放 | `main.player.expand` 或 `main.now.toggle`（激活后进入） | `main.now.toggle/prev/next/mode/progress/like`、`main.now.lyric.0…`（点击歌词跳转）、`main.now.back` |
| 设置 | `main.nav.settings` | `main.settings.open.appearance/audio/plugins/storage/ai/about`、各节 `main.settings.back` |
| 播放队列 | `main.player.queue` | `main.queue.sort`、`main.queue.item.N.play/up/down/remove`、`main.queue.close` |

切换控件后请重新 `ui inspect`；列表、弹层、歌词行等目标会随页面变化。
`ui inspect` 只读实际运行的控件，不需要屏幕录制权限。

### 通过 UI 编辑歌单

```sh
# 先打开一个用户歌单，然后：
sulafat ui activate --target main.collection.edit
sulafat ui edit --target main.playlist.edit.name --value "Night Drive"
sulafat ui activate --target main.playlist.edit.save

# 打开曲库里某首歌的 ⋯ 菜单，查看可添加的歌单：
sulafat ui activate --target main.library.track.0.more
sulafat ui activate --target main.modal.playlist.0
```

删除歌单是两段确认：第一次激活 `main.playlist.edit.delete` 只显示确认文字，
第二次才会删除；歌单里的歌曲仍保留在曲库。

## 状态与行为说明

- `play`、`ui activate main.now.toggle` 等由界面真实 `<audio>` 播放，状态中
  `playing` 是界面回报的实际播放；`desired_playing` 是引擎期望值。
  如果浏览器拦住自动播放，`playback_error` 会说明，点击播放即可重试。
- 在线音源当前是 iTunes Preview 的约 30 秒试听；播放队列里的在线曲目
  `preview: true`，`durationMs` 是试听长度，`fullDurationMs` 保留完整曲目时长。
- Lua 关闭时：`lua.enabled=false`、在线结果 / 歌单不可用、本地歌曲只显示
  内嵌或同名封面歌词；没有在线请求。用 `sulafat set-lua --on false` 或
  设置页控件切换：先 `sulafat ui activate --target main.nav.settings`，再
  `sulafat ui activate --target main.settings.open.plugins`，最后
  `sulafat ui set-bool --target main.settings.lua --value false`。
  AI 控制台的 UI 入口同样在设置页（`main.settings.open.ai` 或
  `main.settings.ai.open`），顶栏不再放 AI CLI / Lua 开关。
- 当前预览的在线音源为内置适配器；旧 Rust `lilt-lua` 沙箱没有接入此界面。
- 界面只有一个搜索框，位于搜索页（`main.nav.search` 进入，Ctrl+K 直达）；
  先在搜索页再操作 `main.search.input` / `main.search.submit`。顶栏只提供返回，
  AI 控制台与 Lua 开关分别收在设置页 `main.settings.open.ai` 和
  `main.settings.open.plugins` 内。
- 曲库与对象接口见项目 `docs/API.md` 与 `README.md`。

## 参考

- Lazer Lua 插件开发文档（插件包、清单、沙箱、host 能力、歌词与播放模型）：https://lazer.naominet.dev/docs 。本预览的在线音源仍是内置适配器，尚未接入真实 Luau 运行时；该文档用于后续插件接口实现。
