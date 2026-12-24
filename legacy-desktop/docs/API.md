# Sulafat / 天琴 本地接口与对象模型

> **架构状态更正（2026-12-24）**：本文档描述的 `desktop/` 本地 HTTP 服务属于已冻结的 Node + Edge/Chrome 旁路试验，只作为功能与对象模型的参照，不是正式实现。正式主线是 `lilt/` 的 Rust + Bern 原生方案；不得用 Node/Chromium/WebView 壳替代。见 [ARCHITECTURE.md](ARCHITECTURE.md)。

> 产品名 **Sulafat / 天琴**（soo-lah-FAHT，7 个字母）。
> 阶段 2 预览的后端沿用「接口保持稳定、一切皆对象」的 NT 设计取向：
> 为兼容旧数据与调用方，内部 id、环境变量 `LILT_*`、Rust crate、`lilt/` 与
> `lilt.cmd` 别名保持不变；新的主要命令行入口是 `sulafat.cmd`。
> 页面只消费有稳定 id、类型和字段的对象，不把抓屏或像素状态写进协议；
> 新需求通过**新增对象字段与资源端点**扩展，不移除旧字段。
> 旧的 Rust / Bern 原型接口仍在 `lilt/lilt-protocol`，本文件描述桌面预览的
> 本地 HTTP 服务（默认 `127.0.0.1:43110`）。

## 1. 对象一览

| 对象 | `kind` / id | 关键字段 | 来源 |
| --- | --- | --- | --- |
| Track（曲目） | `source: local \| online`，`id: local-… \| online-…` | `title, artist, album, durationMs, cover, coverKind, lyrics{available,synced,source,lineCount}, favorite, favoriteRank, enrichment, preview, format, bitrateKbps, sampleRate, bitsPerSample, file…` | 扫描本地文件或 iTunes Preview |
| Album（专辑） | `kind: album`，`id: album-…` | `name, artist, year, trackCount, durationMs, cover, formats[], description` | 本地曲库按专辑名 + 专辑艺术家分组 |
| Artist（艺术家） | `kind: artist`，`id: artist-…` | `name, trackCount, albumCount, playCount, cover, description` | 本地曲库按歌手字段（支持多歌手分隔）分组 |
| Playlist / Collection（歌单 / 集合） | `kind: local \| album \| user \| online`，`id` 对应 `daily`、`album-…`、`user-…`、`lua-…` | `name, subtitle, description, source, count, durationMs, cover, coverTracks[], tracks[]` | 内置动态歌单、本地专辑、用户歌单、Lua 在线歌单 |
| Queue（播放队列） | `id: main`, `kind: queue` | `items[Track], trackIds[], currentId, currentIndex, length, mode` | 播放引擎实时状态 |
| Source（搜索来源） | `kind: source`，`id: local \| online \| matched` | `name, description, count, icon` | 搜索时按当前结果实时汇总 |
| Settings（设置） | `id: lilt.settings` | `appearance{theme,accentFollowsAlbum,lyricsSize}`, `audio{volume,mode}`, `plugins{luaEnabled,source,playlistCount,trackCount}`, `storage{musicFolder,localCount,onlineCount,coverFiles,lyricFiles,cacheDirectory}` | `settings.json` + 当前运行状态 |
| Playback（播放状态） | 不单独存储，随 `/api/bootstrap` 返回 | `current, currentId, queue[], queueIds[], queueAt, mode, playing, desiredPlaying, waitingForUi, positionSec, positionMs, durationMs, progress, volume, playNonce, seekNonce, error` | 引擎意图 + 界面 `<audio>` 回报 |
| UI Session / Control | session `main`；control `target` | `target, window, role, label, enabled, value, checked?, reason?` | 渲染进程上报的真实挂载控件 |

### 字段约定

- **一切皆对象**：`/api/tracks`、`/api/albums`、`/api/artists`、`/api/queue`、
  `/api/settings`、`/api/collection/:id` 都返回 JSON 对象（列表对象用
  `{ albums: [...] }`、`{ artists: [...] }` 等包装），而不是 HTML 或裸数组。
- **稳定身份**：本地曲目 id 由规范化后的绝对路径稳定散列；在线曲目 id 来自
  provider + sourceId；专辑 / 艺术家 id 来自规范化名称。删除并重建文件可能
  改变本地曲目 id；专辑与艺术家 id 对同一名称保持稳定。
- **只增不改**：新增字段只向后兼容添加；现有字段名、语义和端点路径保持。
  `/api/search`、`/api/bootstrap` 的原有字段（`local`、`online`、`settings` 等）
  仍然存在，专辑 / 艺术家 / 来源是新增字段。
- **对象不携带播放直链之外的凭据**：缓存只存曲目信息、封面路径、歌词文件与
  在线试听 URL；没有 cookies / Authorization / 账号数据。

## 2. 引擎与读取接口

所有 JSON 响应在失败时为 `{"error":{"code":"…","message":"…"}}` 与相应 HTTP 状态。
`/api/health` 可供启动器和外部工具确认实例。

| 方法 | 路径 | 返回 / 行为 |
| --- | --- | --- |
| GET | `/api/health` | `{ok, app, version, pid, dataDir, ui{connected,view,controls}}` |
| GET | `/api/bootstrap` | 一次读取所需状态：`settings, lua, playback, home, search, view, collectionId, albumId, artistId, section, revision` |
| GET | `/api/state` | `{revision, values:{lilt, lua, library, search, settings, ui}}`；CLI `state` 可裁剪字段 |
| GET | `/api/home` | `features, collections, onlinePlaylists, userPlaylists, recent, releaseAlbums, suggestions, stats, lua, scanning` |
| GET | `/api/tracks?scope=` | `{scope, tracks[]}`；`scope=all\|local\|online\|favorites\|history` |
| GET | `/api/albums`、`/api/albums/:id` | `{albums[]}` 或完整专辑对象（含按曲序排序的 `tracks[]`, `trackIds[]`） |
| GET | `/api/artists`、`/api/artists/:id` | `{artists[]}` 或完整艺术家对象（含 `albums[]`, `tracks[]`, `trackIds[]`） |
| GET | `/api/collection/:id` | 可播放集合对象：动态歌单、`album-…`、`user-…`、`lua-…` |
| GET | `/api/queue` | 当前队列对象 |
| GET | `/api/settings` | 设置对象 |
| PATCH | `/api/settings` | 按命名空间增量更新：`{appearance?, audio?, plugins?, storage?}`；返回完整设置对象 |
| GET | `/api/tracks/:id/cover` | 同源封面字节；缺失 404 |
| GET | `/api/tracks/:id/lyrics` | `{available, synced, source, provider, lines[{timeMs,text,translation?}]}` |
| GET | `/api/tracks/:id/stream` | 本地文件支持 `Range` / `HEAD`；在线试听由本地服务代理并转发 Range |
| POST | `/api/search` | 界面调用：`{query}`，更新共享搜索状态并返回结果 |
| POST | `/api/engine/:command` | 与 CLI 引擎命令共用实现，见 §4 |
| GET | `/api/catalog` | 命令目录 JSON（与 CLI `catalog` 一致） |
| GET | `/api/events` | Server-Sent Events：`refresh {scopes,revision}`、`ui.command`、`shutdown` |

### 搜索对象

`POST /api/search` 和 `POST /api/engine/search` 返回：

```json
{
  "query": "周杰伦",
  "loading": false,
  "localCount": 1, "local": [Track],
  "onlineCount": 16, "online": [Track],
  "results": [Track…本地在前、在线在后],
  "albums": [Album…本地匹配专辑],
  "onlineAlbums": [{ "id":"online-album-…", "kind":"album", "source":"online", "trackIds":[…] }],
  "artists": [Artist…本地匹配艺术家],
  "onlineArtists": [{ "id":"online-artist-…", "kind":"artist", "source":"online", "trackIds":[…] }],
  "albumCount": 16, "artistCount": 13,
  "sources": [{"id":"local",…}, {"id":"online",…}, {"id":"matched",…}],
  "onlineError": ""
}
```

`onlineAlbums` / `onlineArtists` 是当前在线搜索结果的分组对象，带 `trackIds`，
可直接作为一个试听队列播放；本地专辑 / 艺术家对象带自己的 id，由
`/api/albums/:id`、`/api/artists/:id` 展开。Lua 关闭时 `online*` 为 `[]`，
`sources` 只有 `local`。

### 队列命令对象

- `POST /api/engine/play {source,index,playlist?}` 从所选来源第 `index` 首开始
  播放；`source` 为 `Search|Local|Favorites|History|Playlist`。
- `POST /api/engine/play-id {trackId,queueIds,index}` 供界面从任意当前列表
  播放；服务会过滤不允许的 id 并去重，返回与 `play` 相同的 Playback 字段。
- `POST /api/engine/queue-move {from,to}`、`queue-sort {by,direction}`、
  `queue-remove {index}`、`queue-clear {}`。移动 / 排序 / 移除不会打断当前
  歌曲；只有当移除的就是当前项时，才按原播放 / 暂停状态接到下一首。
- 队列排序支持 `title`、`artist`、`album`、`duration`；中文使用
  `zh-Hans-CN` 拼音排序（例如「海阔天空」排在「夜曲」之前）。

### 歌单对象

- `POST /api/playlists {name}` 新建用户歌单。
- `PATCH /api/playlists/:id {name?,description?}` 编辑名称 / 说明。
- `POST /api/playlists/:id/reorder {trackId,direction:"up"|"down"}` 调整曲序。
- `POST /api/playlists/:id/tracks {trackId}`、`DELETE /api/playlists/:id/tracks/:trackId`。
- `DELETE /api/playlists/:id` 删除；歌单里的歌曲仍在曲库。

## 3. 本地数据与在线行为

数据目录默认为 `%LOCALAPPDATA%\Lilt`（沿用旧目录名以兼容已有数据；`LILT_DATA_DIR`
可覆盖普通模式和 `--demo`），演示模式默认是工作区 `.lilt-demo/data`：

- `settings.json`：文件夹、Lua 开关、音量、模式、外观字号、红心顺序、用户歌单、
  历史与上次播放位置。
- `library.json`：本地曲库对象与每个曲目的本地 / 匹配媒体摘要与匹配状态。
- `online.json`：在线歌单、在线曲目与封面缓存索引。
- `covers/`：内嵌 / 同名图片封面、NetEase 匹配封面、iTunes 在线封面。
- `lyrics/`：本地内嵌 / 同名 LRC 解析结果与匹配歌词（带翻译），JSON 格式。
- `server.log` / `service.out.log`：本地服务日志；不写音频文件或账号凭据。

扫描流程（`scanner.js`）：递归收集受支持扩展名（FLAC/MP3/M4A/AAC/OGG/Opus/WAV），
按 `path+size+mtime` 复用未改变曲目，不跟随符号链接。本地媒体优先级：

1. 封面：内嵌图片 → 同名图片 → 目录 `cover/folder/front`；Lua 开启且本地无封面时才
   使用匹配音源封面；
2. 歌词：同名 `.lrc` → 内嵌歌词（含 SYLT）→ 匹配音源。Lua 开启时若本地只有未同步
   歌词而匹配音源有逐行歌词，则展示匹配的同步歌词；否则保留本地媒体。

匹配（`providers.js`）只用歌名、歌手、专辑和时长做保守评分；翻唱 / 钢琴版 /
伴奏 / 现场版若不在本地标题中则扣分，歌手不同则拒绝；时长超出容差则拒绝。
NetEase 提供主要匹配与歌词；LRCLIB 做歌词回退；iTunes 提供封面回退与在线试听。

Lua 开关关闭时，`setLua(false)` 会：

- 中止当前网络请求并递增 `networkEpoch`，阻断后续补全 / 在线搜索 / 歌单刷新；
- 清空在线搜索结果、在线歌单列表与当前在线播放；在线队列项被移除；
- 本地曲目只展示 local 来源的封面与歌词；`/api/tracks/:id/stream` 拒绝在线 id；
- 设置落盘，之后重启也不会主动触网，直到重新开启 Lua。

在线曲目预览长度按约 30 秒记入 `durationMs`（`fullDurationMs` 保留来源完整时长），
这样进度条、拖动和自动下一首与真实可播放片段对齐。

## 4. 引擎命令与 UI 会话

CLI 的引擎命令表在 `desktop/src/catalog.js`（`sulafat catalog` 可读；`lilt catalog` 为兼容别名）。它们调用
`POST /api/engine/:command` 并由 `LiltEngine` 实现；命令与 UI 共用同一状态，
通过 SSE 刷新渲染。

外层的 `sulafat open` 由 `desktop/src/launcher.js` 处理：优先 Edge 的应用窗口，失败回退
Chrome；`LILT_BROWSER` 指定唯一候选，`LILT_PORT` / `LILT_DATA_DIR` 隔离实例。
启动参数隔离每个浏览器配置并带自动播放策略、禁用首次运行同步推荐。返回
`ok:true` 前必须等到 `/api/ui/heartbeat`；两个浏览器都未连回时抛 `ui_not_connected`
（CLI exit 1）并在数据目录 `service.out.log` 保留启动 / 退出诊断。已有在线 UI 时
返回 `alreadyRunning:true`，不重复派生窗口。

UI 会话是运行中的界面：每 2 秒向 `/api/ui/heartbeat` 发心跳，并在控件变化时向
`/api/ui/controls` 上报真实挂载控件的可访问角色、名称、状态与值。外部工具：

1. `GET /api/ui/inspect` 拿到 `ControlInfo[]`（控件 target 稳定、按当前页面动态）；
2. `POST /api/ui/action {target,action,value?}` 派发 `ui.command` SSE；
3. 渲染进程找到该控件，确认可见、可用，然后执行真实 DOM 交互（`click()` /
   原生 setter + input 事件 / `requestSubmit()` / 改变 range 值并触发 change）；
4. 渲染进程调用 `POST /api/ui/result {id,ok,code?,error?}`；等待方得到结果或
   `ui_timeout`。没有界面心跳时返回 `requires_ui_session`。

`ui inspect` 不读取截图、不使用屏幕坐标；`page` 也一样——它选择当前控件表中的
导航 / 返回 target 并走同一条 `ui activate` 通道。这套桥也由 `sulafat ui inspect/activate/edit/submit/set-bool/set-number/focus` 使用。

## 5. 兼容与未完成边界

- 预览采用 Edge / Chrome 应用窗口 + 本地 Node 服务；旧 Rust / Bern / Luau 工程
  保留在 `lilt/`，没有删除，也没有被本服务加载。
- 当前「Lua 在线音源」是内置适配器，UI 和 CLI 的 Lua 开关控制触网行为；真正
  的 Luau 沙箱与远程插件直链播放仍未接入此界面（见 `TODO.md` B 节）。
- 仅有 Windows 预览验证记录；Android/Linux 桌面壳未验证。
- 接口扩展保持当前 `/api/*` 字段兼容；若未来更改字段语义，将通过新增字段或
  版本化端点完成，不静默破坏现有 CLI / 页面。
