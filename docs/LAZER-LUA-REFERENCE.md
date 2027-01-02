# Lazer Lua 插件参考（Sulafat 核对稿）

> **核对日期：2026-12-24（Asia/Shanghai）**
>
> 范围：§1–5 是资料核对；§6.1–6.3 是核对时写的现状对照与落地建议，保留作为决策依据；**实际落地结果见 §6.4**。  
> 约定：**【Lazer 文档】** 表示上游规定；**【Sulafat · 计划/未验证】** 表示建议或推断。
> 除注明“Sulafat 现状”的部分外，文中“应做到 / 暂不做”都是计划，不是完成声明。

---

## 0. 取证与来源

所有链接均于 **2026-12-24** 访问。

| 代号 | 资料 | 链接 | 说明 |
| --- | --- | --- | --- |
| **D** | Lazer Lua 插件开发文档（官方站） | <https://lazer.naominet.dev/docs> | 权威入口；页眉为 API `v1` / 清单 `schemaVersion 1`。下文 `#anchor` 均指同一页面。 |
| **S** | 文档站源码 `docs/index.html` | <https://github.com/chuxuehaocai/lazer-web/blob/main/docs/index.html> | 与 D 同一份页面；该文件最近提交 `0cd5c6be`（2026-12-02）。仓库 README 说明 `/docs` 由本仓库构建。 |
| **R** | 当前 Lazer 仓库运行时参考 `docs/lua-plugins.md`（`nextgen`） | <https://github.com/Sunrise-codes/Lazer/blob/nextgen/docs/lua-plugins.md> | 文件最近提交 `2ba58841`（2026-12-06）。仓库 README 写明 Lazer 已迁移到 Sunrise-codes/Lazer。 |
| **R0** | 旧仓库 `echodevlab/Lazer` 同名文档 | <https://github.com/echodevlab/Lazer/blob/nextgen/docs/lua-plugins.md> | 文件提交 `87ef3dba`（2026-12-05）。含已被 R 删除的 `roles` 段，见 §7。 |
| **P** | Lazer `nextgen` 的 `pubspec.yaml`、pub.dev | <https://github.com/Sunrise-codes/Lazer/blob/nextgen/pubspec.yaml> · <https://pub.dev/packages/lua_dardo_plus> | `lua_dardo_plus: ^0.3.1`；pub.dev 描述为 “Lua 5.3 virtual machine written in pure Dart”。这是**仓库事实**，D 未规定方言。 |
| **W** | Sulafat 现状代码 | `lilt/crates/lilt-lua/src/lib.rs`、`lilt/crates/lilt-lua/Cargo.toml`、`lilt/lilt-protocol/src/lib.rs`、`TODO.md` | 仅用于 §6 的差距对照，不是 Lazer 规定。 |

**取证限制与补救**

- 用 `web_fetch` 抓 D 返回 HTTP 200，但正文在 `#connections` 一节之后被截断。随后从 **S 的 GitHub raw 原文**按 `<section id>` 取到了 `#settings`、`#menu`、`#pages`、`#layout`、`#theme`、`#events`、`#permissions`、`#grants`、`#market`、`#release`、`#examples`、`#compat`、`#faq` 全文；这些段落与 D 是同一份 HTML。
- R / R0 用 raw Markdown 全文读取；GitHub 的代码搜索 API 当时返回 401（需登录），未使用。
- 站点 S 的最后一次文档提交（2026-12-02）早于 R 的最近一次提交（2026-12-05/06）。二者不同的地方单独列在 §7，**不能把 R 的全部新增内容都当成 v1 站点契约**。
- 文中引用的 `code`、`apiVersion` 等标识符为文档原文；长示例代码与商业平台密钥、签名盐、Cookie 一律不抄。

---

## 1. 速览：最容易记错的 14 条

1. Lazer API v1 是 **ZIP 插件 + `manifest.json` + 入口返回 `{ call = function(operation, args) ... end }`**。宿主只调用 `call`；音乐平台操作是一张操作名表（`describe` / `session` / `search` / …），不是 HTTP 路径表。
2. `manifest.json` 的 `apiVersion` 只能是数字 `1`；**遗漏时默认 0，整包拒绝**。页面页眉的 “schemaVersion 1” 不是 manifest 的字段名；市场索引文件才有 `schemaVersion`。
3. 清单校验失败 **整包拒绝**，而且报错**不告诉你是哪个字段**（原文）。
4. 多平台插件以 `describe.providers[].id` 作为后续的 `args.platform`；manifest 的 `provider` 是单平台回退值。
5. 跨 Lua/宿主边界只允许 `nil`、布尔、数字、字符串、数组、字符串键表。深度上限 48，单表键数上限 100000；函数、协程、userdata 会报 `Only data can cross the plugin boundary`。
6. 每个插件独立 VM / isolate、**同一插件调用串行**；单次调用 **250000 条指令** 或 **40 秒墙钟** 超限都按超时（code 408）处理并重建 VM（原生端）。
7. `stream` 是用户正在等的那次调用：用默认预算，超时后客户端会在新 VM 上**重试一次**。`scrobble`、`playStats`、`lyrics`、`song` 各只有 10 秒预算。
8. 沙箱移除 `io`、`os`、`package`、`debug`、`dofile`、`loadfile`、`load`、`loadstring`；普通插件里 `print` 为 `nil`；`require` 被改成“只从 ZIP 加载 `.lua`”。
9. 失败分两层：Lua `error` → 当前调用失败（界面只说“插件请求失败”）；返回 `{ error = { ... } }` → 预期内失败。`session` 可以用 `nil` 表示未登录；**`stream` 的 `nil` 不是 code 70**。
10. `40 / 41 / 44` 或 HTTP `401` = 登录失效；`403` 本身不等于登录失效；`429` = 限流；`70` = 当前歌曲或音质不可用（**唯一**触发降档音质尝试的业务码）；`408` 是宿主调用超时，不是上游 HTTP 408。
11. `code` 落在 400–599 会被当成 HTTP 状态；业务错误码请用范围外的数字。错误对象里有 `httpStatus` 时它优先于 `code`。
12. 权限是“声明 + 运行时授权”：`network` / `socket` / `websocket` / `filesystem` / `data` 都要授权；`storage`、`appearance` 只声明、不弹窗。`host.permissions()` **只列 `permissions.data` 的声明与授权**；`host.info().permissions` 只是声明，不是实际成功授权。
13. 无网络即可实现的 host 工具：`json_*`、`url_*`、`log`、`info`、`resource*`、`cookie_*`、`now`、`random_hex`、`storage_*`、`crypto`。但 `storage_*` 需要声明 `storage: true`，并且**未声明时读静默返回 `nil`/空表、写抛错**。
14. Sulafat 当前 `lilt-lua` 是旧的自定义简化契约：Manifest 只有 6 个字段，`search` 用 `provider/query/cursor/limit`、`resolve` 是自有操作，`host` 只有 `log` 与 `json_*`，没有移除标准库、没有预算、没有 `args.platform`。**现状不能称为 Lazer API v1 兼容。**

---

## 2. 插件包与 manifest schema 1

来源：D [`#package`](https://lazer.naominet.dev/docs#package)、[`#manifest`](https://lazer.naominet.dev/docs#manifest)、[`#local`](https://lazer.naominet.dev/docs#local)；S 对应段。

### 2.1 ZIP 布局

```text
my-plugin.zip
├── manifest.json      # 必需；唯一清单来源，必须在 ZIP 根目录
├── main.lua           # 必需；entry 指向它（默认 main.lua）
├── api.lua            # 可选；require("api") 加载
├── sign.lua           # 可选
├── data/keys.json     # 可选；host.resource("data/keys.json") 读
├── frontend/index.html
├── README.md
└── LICENSE
```

| 限制 | 数值 | 说明 |
| --- | --- | --- |
| ZIP 大小 | 16 MB | 超过直接拒绝安装 |
| 解压后总量 | 8 MB | 所有文件累计 |
| 单文件 | 2 MB | 任意文件 |
| 文件个数 | 256 | 压缩包内**有效**条目 |
| 路径长度 | 200 | 相对路径字符数 |

- **允许的类型**：`manifest.json`、`*.lua`、`.json` / `.md` / `.txt` / `.html` / `.css` / `.js` / `.svg` 文本资源，以及**根目录的** `LICENSE`。出现其他扩展名时**整包拒绝**，不会只安装认得出来的部分。
- **路径规则**：只能安全相对路径——不含反斜杠、盘符、开头的 `/`；不允许 `.` 与 `..` 段；不允许以点或空格结尾的段；不允许 `< > " | ? *` 与控制字符。路径**按小写去重**，`Api.lua` 与 `api.lua` 冲突。（Windows 资源管理器写出的反斜杠路径会被规范化。）
- **打包杂物直接忽略**（不算错误）：`__MACOSX/`、`.DS_Store`、`Thumbs.db`。
- **单层目录自动提升**：ZIP 内所有文件都在同一个顶层目录下时，客户端会把这一层提升为根。若同时还有根目录的 `README.md` 之类文件，不会提升，安装报“ZIP 根目录缺少 manifest.json”。
- **安装顺序**：解压到临时目录 → 校验清单、文件类型、路径、入口存在 → 用临时 VM 跑入口（启动握手 40 秒）→ 全部通过才替换旧版本。任一步失败保留旧版本，正在运行的旧插件不受影响。**这一步（校验清单）不执行任何 Lua**。

### 2.2 manifest 字段（schema / API v1）

| 字段 | 类型 | 必填 | 规则 |
| --- | --- | --- | --- |
| `id` | string | 是 | `^[a-z][a-z0-9_.-]{2,79}$`：小写字母开头，共 3–80 位。建议反写域名。 |
| `name` | string | 是 | 显示名称，非空且 ≤100 字符。 |
| `version` | string | 是 | 语义化版本（如 `1.4.2`、`2.0.0-beta.1`）；必须与市场清单里的 `version` 完全一致。 |
| `apiVersion` | number | 是 | **只接受 `1`**；写成别的值，或遗漏（默认 0），一律拒绝。 |
| `type` | string | 否 | `gateway`（音乐平台）/ `theme`（主题）/ `other`。省略或未知值按 `gateway` 处理。 |
| `provider` | string | gateway 必填；其他可省 | 非空时须符合 `^[a-z][a-z0-9_-]{1,39}$`，且**不得为 `local`**。多平台网关以 `describe.providers[].id` 作为 `args.platform`。 |
| `entry` | string | 否 | 入口 Lua 文件，默认 `main.lua`；必须是安全相对路径且以 `.lua` 结尾。 |
| `description` | string | — | 一句话说明，显示在插件详情。 |
| `author` | string | — | 作者或团队名。 |
| `capabilities` | string[] | — | 默认平台能力。名称不区分大小写与 `-` / `_`。订阅播放广播要写 `player_events` 或 `player-events`（只在 `describe` 里写不算）。 |
| `auth` | string[] | — | 登录方式 `qr`、`sms`、`password`、`cookie`；同一数组中的 `exportCookie` 打开导出入口。 |
| `permissions` | object | — | 权限声明，见 §5.1。未声明的权限不会弹窗，也不会生效。 |

**能力名与操作对照（D `#describe` 能力表）**

| `capabilities` 名 | 需要实现的操作 |
| --- | --- |
| `search` | `search` |
| `browseAlbums` | `albums`、`album`、`albumSongs` |
| `savedAlbums` | `savedAlbums` |
| `playlists` | `playlists`、`playlist`、`playlistSongs` |
| `editPlaylists` | `createPlaylist`、`addToPlaylist`、`removeFromPlaylist` |
| `favorites` | `favorites`、`setFavorite` |
| `favoriteState` | `favoriteState`（Sulafat 扩展，见 §4.4） |
| `lyrics` | `lyrics` |
| `scrobble` | `scrobble`、`playStats` |
| `recommendations` | `recommendations` |
| `comments` | `comments`、`setCommentLiked` |
| `listenTogether` | `listenTogether` |
| `radio` | `radio` |
| `charts` | `charts`、`playlistSongs` |
| `homeFeed` | `homeFeed` |

- 能力名大小写与分隔符不敏感：`listenTogether`、`listen_together`、`listen-together` 等价；无法识别的名字**被忽略**，不会让描述失败。
- `exportCookie` 属于 `auth` 标记，不是平台能力；`player_events` 只认**清单**里的写法，不认 `describe` 里的声明。
- `favoriteState` 是 Sulafat 扩展能力（Lazer 未定义）：未识别它的客户端会忽略该能力并继续使用 `favorites`/`setFavorite`。

### 2.3 网络白名单语法（`permissions.network`）

- 是 **HTTPS 主机白名单**，最多 **32** 条；每条是主机名，可带端口，可用 `*.` 前缀通配子域。
- `api.example.com`：只允许这个主机（不含子域）。`*.example.com`：允许 `example.com` 本身及其所有子域。`api.example.com:8443`：主机同且端口恰为 8443。
- 端口不写时要求目标端口为默认 `443`；写了就要求精确相等。
- `*.com`、`*.co.uk` 拒绝安装：通配必须落在**可注册域名**上（客户端有内小张公共后缀表，如 `co.uk`、`com.cn`、`co.jp`）；要覆盖国别域名下子域写 `*.example.co.uk`。
- 请求必须用 `https`，URL 不能带用户名或密码；**重定向不自动跟随**，`3xx` 原样返回插件。跳到未声明域名需自行处理并同样受白名单约束。
- `permissions.media` **不是** Lazer 的键。封面/音频的“公共素材规则”是在 `describe` 顶层返回 `media`（见 §4.4），其 `host` 超出 `permissions.network` 范围的规则会被忽略。

### 2.4 校验失败的提示（文档原文）

- `ZIP 根目录缺少 manifest.json`：常见于多包了一层目录，或自动提升不满足。
- `清单无效`：字段不满足规则（常见是 `apiVersion` 没写、`provider` 大写、`id` 混入大写）。
- `缺少插件入口`：`entry` 指向的文件不在包里，或大小写不一致。
- `插件仅支持 Lua 源码与说明文件`：混入 `.png` / `.exe`。
- `Entry must return a table` / `插件缺少 call 入口`：入口返回值不符合入口契约。

### 2.5 Sulafat 现状（读代码，事实）

- `lilt/crates/lilt-lua/src/lib.rs` 的 `Manifest` 只有 `id`、`name`、`version`、`apiVersion`、`entry`、`permissions{network, media, storage}` 六个部分；没有 `type`、`provider`、`description`、`author`、`capabilities`、`auth`，也没有 `data` / `socket` / `websocket` / `filesystem` 等权限键。
- `permissions.media` 是 Sulafat 自定义字段，**不是 Lazer 的 manifest 键**；Lazer 的 `describe.media` 才是素材规则。
- 当前 `PluginSource::load_dir` + `scan_plugins` 遍历 `plugins/` 目录；没有 ZIP 安装、ZIP 大小/类型/路径校验，也没有顶层目录提升逻辑。
- `validate_manifest` 只做点分隔 ASCII 段、非空 name/version、`apiVersion == 1`、entry 相对路径等校验；没有 `id` 的完整 3–80 regex、SemVer、`type`/`provider` 规则。
- 结论：**清单不是 Lazer schema 1**。上面 2.1–2.3 的规则目前只是本参考的“应做”清单。

---

## 3. 入口、生命周期、沙箱、预算

来源：D [`#entry`](https://lazer.naominet.dev/docs#entry)、[`#lifecycle`](https://lazer.naominet.dev/docs#lifecycle)、[`#sandbox`](https://lazer.naominet.dev/docs#sandbox)、[`#errors`](https://lazer.naominet.dev/docs#errors)、[`#compat`](https://lazer.naominet.dev/docs#compat)、[`#faq`](https://lazer.naominet.dev/docs#faq)。

### 3.1 入口与 call 契约

```lua
return {
  call = function(operation, args)
    -- operation: string（大小写敏感）
    -- args: table（普通平台调用一定带 args.platform）
    return nil
  end,
}
```

- 入口文件**只执行一次**，必须 `return` 一个 table，`call` 是其中唯一的入口函数。此后宿主的所有调用都走它：平台操作、事件回调、计时器。
- `operation` 是字符串，大小写敏感，按文档写成驼峰或全小写。
- `args` 是参数表。由客户端发起的调用会额外带 `args.platform`（单平台回退为清单 `provider`；多平台为 `describe.providers[].id`）。**事件回调不带 `args.platform`**，需要平台时插件自己从会话取。
- 返回类型按操作而定：`session` 可返回 `nil`；`stream` 等要求对象的操作不接受 `nil`。未实现的操作应 `error(...)`，不要静默 `nil`（客户端只会说“插件返回了无效数据”）。
- `pcall` 是异步版本，能包住会挂起的 `host.http` 等宿主调用。

**跨边界数据规则**

| 规则 | 限制 |
| --- | --- |
| 可传类型 | `nil`、布尔、数字、字符串、数组、字符串键表；函数 / 协程 / userdata → `Only data can cross the plugin boundary` |
| 嵌套深度 | 48 层 |
| 单表键数 | 100000 |
| 表键类型 | 只能字符串或整数；其他报 `Invalid table key` |
| 数组语义 | 整数键恰好覆盖 `1..n` 按数组；否则按字符串键表 |
| 数字 | 整数保持整数，浮点保持浮点；`NaN` 与无穷不可传递 |

返回里不能有函数或循环引用；序列化失败整次调用报错，界面上只会显示“插件请求失败”。

**`host.log` 不是 `print`**：普通插件里 `print` 为 `nil`；诊断写 `host.log(level, message, data)`，日志会脱敏并截断，**不要放 Cookie / 令牌**。

### 3.2 生命周期（串行步骤）

1. **解包与校验**：检查 ZIP 体积、文件类型、路径安全、清单字段、`entry` 存在。不执行 Lua。
2. **临时 VM 启动**：在隔离环境加载入口并跑一遍 bootstrap；入口必须返回带 `call` 的 table。**启动上限 40 秒**。
3. **替换与注册**：启动成功才替换旧版本。停用、更新或卸载前，先停掉该插件的请求和关联播放会话。
4. **describe**：启用后第一次调用，得到平台列表、名称、登录方式、能力。旧式单平台网关可省略 `providers`，沿用清单的 `provider` / `capabilities` / `auth`。
5. **注册扩展**：设置项、插件页面、播放器菜单项在入口执行时注册；同插件同 `id` 再注册是更新，不新增（幂等）。
6. **会话与调用**：`session` 返回已登录账号或 `nil`；之后每次搜索、取流、取歌词都是一次 `call`；**同一个插件的调用串行执行**。

**状态与持久化**：键值存储、设置值、文件沙箱按插件隔离。多平台插件应自行把 `args.platform` 放进会话键名。选择本地音乐不触发 `logout`；切换平台不会清空其他平台会话。`logout` 只清除当前 `args.platform` 的凭据；清空整个插件用 `host.storage_clear()` 或卸载。

### 3.3 Lua 沙箱

每个插件跑在**独立 VM 和独立 isolate**，有自己的调用队列和时间预算。

| 被移除 | 后果 |
| --- | --- |
| `io`、`os` | 没有文件、环境变量、时钟和进程接口 |
| `package`、`debug` | 不能加载 C 模块，也不能操作调用栈 |
| `dofile`、`loadfile`、`load`、`loadstring` | 不能执行动态生成的代码 |
| `print` | 普通插件里为 `nil`；用 `host.log` |
| `require` | 被重新实现为“只从 ZIP 内加载 `.lua`” |

**`require` 语义**

| ZIP 内路径 | 写法 |
| --- | --- |
| `api.lua` | `require("api")` |
| `lib/util.lua` | `require("lib.util")` |
| `vendor/sign/rsa.lua` | `require("vendor.sign.rsa")` |

- 模块名 = 文件路径去掉末尾 `.lua`，再把 `/` 换成 `.`。
- 同一模块只执行一次，结果缓存；加载不存在的模块报 `unknown module: <name>`；模块没有返回值时按 `true` 处理。
- **入口文件本身不能被 `require`**，它由宿主单独加载。
- 插件拿不到 Dart 对象、Flutter Widget、宿主文件路径、进程和动态库，也读不到别的插件的数据；文档明确说这一点**没法用配置放开**。

### 3.4 执行预算与超时

| 项目 | 数值 | 超限之后 |
| --- | --- | --- |
| 单次调用指令数 | 250000 | 按超时处理（code 408），VM 重建 |
| 单次调用墙钟 | 40 秒 | 按超时处理（code 408），VM 重建 |
| 启动握手 | 40 秒 | 插件启动失败 |
| `host.http` 单次 | 30 秒 | 调用失败 |
| `host.sleep` | 0–60000 ms | 按 60000 处理 |
| socket / websocket `receive` | 0–30000 ms | 超时返回 `nil`，不报错 |
| 后台操作 `scrobble` / `playStats` / `lyrics` / `song` | **各 10 秒** | 该次调用失败（后台不堵住取流） |
| `stream` | 默认预算（40 秒） | 超时后在**新 VM** 上重试一次 |
| `player_event` 回调 | 1500 ms | 与播放请求共用串行队列 |

补充：

- 指令预算比看上去容易用完：不要在 `call` 里对几千条数据逐条拼字符串或嵌套排序；批量数据交给 `host.json_decode`，由宿主完成。
- 死循环的报错文案是“插件响应超时，已自动重启插件。”——会话还在，这次调用丢了。
- R（当前仓库）为 `host.http` 增加了可选 `timeoutMs`（500–20000）：限制单次请求从建立连接到读完响应的总时长，超时中止请求并报错；不填沿用宿主默认。**D 的 HTTP 节没有这个参数**（见 §7）。
- D 的 `#compat` 表又说“Web 端超时不重建 VM、原生重建 isolate”。这与 `#sandbox` 的“VM 重建”在 Web 上措辞不一致；Sulafat 是原生路线，此点不影响，但引用时应写明是原生端语义。

### 3.5 错误与超时（概要，详见 §4.9）

- Lua `error("...")` → 当前调用失败，界面只提示“插件请求失败”，错误文本不直接给用户。
- `return { error = { code = 40 } }` 或 `{ error = { code = 40, httpStatus = 401 } }` → 预期内的失败；有 `httpStatus` 时优先。
- 宿主抛出、可用 `pcall` 捕获的文本包括：`Network permission required`、`Network permission denied`、`Plugin data permission denied`（code 403）、`Plugin data permission revoked`、`Storage permission required`、`Filesystem permission required`、`Storage full` / `Filesystem storage full`、`插件响应超时，已自动重启插件。` 等。

---

## 4. Provider 操作表、返回形状与错误码

来源：D [`#describe`](https://lazer.naominet.dev/docs#describe)、[`#auth`](https://lazer.naominet.dev/docs#auth)、[`#catalog`](https://lazer.naominet.dev/docs#catalog)、[`#playlists`](https://lazer.naominet.dev/docs#playlists)、[`#playback`](https://lazer.naominet.dev/docs#playback)、[`#lyrics`](https://lazer.naominet.dev/docs#lyrics)、[`#extras`](https://lazer.naominet.dev/docs#extras)、[`#models`](https://lazer.naominet.dev/docs#models)、[`#error-codes`](https://lazer.naominet.dev/docs#error-codes)。

### 4.1 describe 与平台描述

`describe` 无参数，返回 `{ providers = { ... }, media = {...}, theme = true/skin ... }`。每个 `providers[]`：

| 字段 | 说明 |
| --- | --- |
| `id` | 平台 ID，`^[a-z][a-z0-9_-]{1,39}$`，不能是 `local`，同插件内不可重复。后续调用的 `args.platform` 即它。 |
| `name` | 非空显示名 |
| `auth` | 登录方式数组，可带 `exportCookie`；省略时沿用清单 |
| `capabilities` | 该平台能力数组；省略或传 Lua 空表时沿用清单 |
| `loginHint` / `cookieHint` / `forgotPasswordUrl` | 登录页、Cookie 登录页的说明、忘记密码链接 |
| `experimental` | 原生端读取的布尔标志；Web 端当前不读取 |

- 空表 `{}` 跨边界是对象而不是数组，因此**不会清空**清单已有能力。要缩小某平台能力集，请返回**非空数组**，只列它实际支持的能力。
- 不提供音乐平台的主题/工具插件应显式返回 `providers = {}`。
- `describe` 顶层还可返回 `media`（公共素材请求规则）与 `theme`（别名 `skin`）；它们不属于单个 provider。

**`describe.media`（公共素材规则）**

```lua
media = {
  { host = "*.images.example-cdn.com",
    headers = { ["Referer"] = "https://example.com/" },
    artworkResize = { parameter = "size", value = "{size}x{size}" },
    fallbackHosts = { "images2.example-cdn.com" } },
}
```

`host` 超出 `permissions.network` 范围时整条忽略；`fallbackHosts` 逐项过滤；公共规则只保留字符串头值、头名转小写；`Cookie`、`Authorization`、`Proxy-Authorization`、`Host`、`Content-Length`、`Connection`、`Transfer-Encoding` 会被丢弃。单次取流的头优先于公共规则，公共规则优先于宿主默认值。

### 4.2 登录与会话操作

| 操作 | 参数 | 返回 |
| --- | --- | --- |
| `session` | — | 已登录账号对象；未登录 `nil` |
| `loginCookie` | `cookie` | 账号对象 |
| `loginPassword` | `account`、`password` | 账号对象 |
| `sendCaptcha` | `phone` | 任意值 |
| `loginCaptcha` | `phone`、`captcha` | 账号对象 |
| `qrKey` | — | 二维码 key |
| `qrUrl` | `key`、`web`（bool）、`rich`（bool） | URL 字符串，或 `{url, code, hint, actionUrl}` |
| `qrCheck` | `key` | `800` 过期、`801` 等待扫码、`802` 已扫码、`8821` 待手机验证、`803` 已确认；`803` 后宿主再查 `session` |
| `logout` | — | 任意值 |
| `exportCookie` | — | 当前平台 Cookie 字符串（前提：`auth` 含 `exportCookie`） |

- 账号对象：`{ id, name, avatarUrl, signature?, membership? }`；`id` 是平台原始账号 ID，字符串。
- `session` 在启动、切换平台、刷新时都会被调用，**必须只读、快速、无副作用**；不要在这里发登录请求。
- 失败的登录尝试要保留之前有效的凭据。凭据只能放 `host.storage_*`，不得写日志/错误文本/长期缓存。多平台按 `args.platform` 分开存。
- `qrCheck` 的状态码是 800/801/802/8821/803；只有 `803` 后宿主去查 `session`，账号尚未就绪会继续等待。

### 4.3 目录操作

| 操作 | 参数 | 返回 |
| --- | --- | --- |
| `search` | `query`、`limit`、`offset`，可选 `types` 数组（`songs`/`albums`/`artists`/`playlists`） | `{ songs, albums, artists, playlists }`，四个数组；传入 `types` 时只请求对应分类（宿主本地媒体查找只传 `["songs"]`），未传时保持四类全查 |
| `song` | `id` | 歌曲对象 |
| `album` | `id` | 专辑对象 |
| `albums` | `sort`、`limit`、`offset` | 专辑数组；`sort` 只会是 `newest`（默认）或 `random` |
| `albumSongs` | `id`、`limit`、`offset` | 歌曲数组 |
| `artist` | `id` | 歌手对象 |
| `artistSongs` | `id`、`limit`、`offset` | 歌曲数组 |
| `artistAlbums` | `id`、`limit`、`offset` | 专辑数组 |

**分页约定**：`limit` 与 `offset` 由客户端给，插件只返回当前页。客户端会按 `limit` 截断，并用“返回条数是否够 `limit`”判断还有没有下一页：**返回满 `limit` 条可能意味着还有下一页**；实际只有 30 条不要为了结束翻页而丢条；“只有第一页”的常见原因正是末页返回满了 `limit` 的条数。

**Lua 空表跨边界后是空 map `{}` 而不是 `[]`**。客户端把空 map 视为“没有数据”，不算错误；但非空 map 或标量会被判为无效负载。这一规则也适用于返回数组的操作。

### 4.4 歌单与收藏

| 操作 | 参数 | 返回 |
| --- | --- | --- |
| `playlists` | `limit`、`offset` | 当前账号的歌单数组 |
| `playlist` | `id` | 歌单对象 |
| `playlistSongs` | `id`、`limit`、`offset` | 歌曲数组 |
| `createPlaylist` | `name`、`isPublic` | 新建的歌单对象 |
| `addToPlaylist` | `playlist`、`songs`（歌曲 ID 数组） | 任意值 |
| `removeFromPlaylist` | `playlist`、`indexes`（当前页内位置，从 0 起） | 任意值 |
| `favorites` | `limit`、`offset` | 喜欢歌单的歌曲数组 |
| `setFavorite` | `id`、`favorite`（bool） | 任意值 |
| `favoriteState` | `id` | 布尔值（或 `{ favorite: bool }`）：该曲当前是否已喜欢/收藏 |

- 自己的喜欢歌单要在 `playlists` 里标 `isFavorites = true`，并同时满足 `writable = true` 或 `owner` 等于当前账号 ID，客户端才认它；否则会另造一份本地喜欢歌单。保留服务端原名（如“用户名喜欢的音乐”）。
- `favoriteState` 是 Sulafat 扩展操作：宿主在本地补红心、在线取消/喜欢前先查询；已在目标状态时只建立本地关联或清理本地镜像，不再调用 `setFavorite`。网关应让 `setFavorite` 本身也幂等（状态一致时直接成功、不重复写在线）。未声明该能力的旧插件由宿主回退为直接写入。
- `removeFromPlaylist.indexes` 是**当前页**的 0 基下标，降序删更安全；需要服务端歌曲 ID 请二次查询。
- `writable`、`isFavorites` 只认真正的 `true`（`"true"` 字符串是 `false`）。

### 4.5 播放、取流与上报

**`stream({ id, quality })`** 返回对象：

| 键 | 说明 |
| --- | --- |
| `url` | 必填，必须是 `http(s)` |
| `contentType` | MIME，如 `audio/flac` |
| `suffix` | 文件后缀（缓存命名用） |
| `bitRate` | 码率 |
| `size` | 字节数 |
| `transcoded` | 是否转码流 |
| `headers` | 该 URL 专用的字符串键值表（`User-Agent`、`Origin`、`Referer` 等） |
| `cachePolicy` | 可选；`persistent`（默认，允许完整缓存复用）或 `session`/`session_spool`/`no_store`（仅临时 spool、播完删除，不保留可复用缓存；当前增长文件架构仍需要临时本地 spool，不能承诺零落盘） |

- `args.quality` ∈ `original` / `high` / `medium` / `low`。某档提供不了可返回低一档，但**如实填写 `bitRate`**。
- `headers` 同名不区分大小写；优先级：单次取流 > 公共媒体规则 > 宿主默认值。
- 播放器转发播放请求时会去掉预设 `Range`，由解码器按需请求字节段；下载请求可保留来源的范围提示。
- **队列快照只存曲目标识与元数据，不保存取流 URL 或请求头。** 这一条对 Sulafat 的快照/事件分离很关键（见 §6.3）。

| 操作 | 参数 | 返回 |
| --- | --- | --- |
| `stream` | `id`、`quality` | 上述对象；不可用应返回 `{error={code=70}}` |
| `scrobble` | `id`、`playedMs`、`submission`、`time`（ISO 8601） | 任意值；`submission=false` 只是上报进度、不计播放次数 |
| `playStats` | `limit`、`offset` | `{ records = [{ song, playCount }] }`；每条只读这两项，缺省次数 0 |

`scrobble` / `playStats` 各 10 秒预算，跑在后台；不要在 `scrobble` 里做额外查询。`lyrics`、`song` 也是 10 秒。`stream` 是默认预算，408 后在新 VM 上最多重试一次。

### 4.6 歌词

`lyrics({ id })` 返回 **歌词候选数组**。客户端选**第一个 `synced = true`** 的候选；没有同步候选时取数组首项。原文、翻译、罗马音是三条独立轨道，可只给其中一条。

| 候选键 | 类型 | 说明 |
| --- | --- | --- |
| `synced` | bool | 是否时间轴 |
| `lines` | 数组 | 逐行歌词（下） |
| `lrc` | string | LRC 原文 |
| `translation` / `tlyric` | string | 逐行翻译 |
| `wordTranslation` / `ytlrc` | string | 逐字翻译 |
| `romanization` / `romanLyric` / `romaji` / `rlyric` | string | 逐行音译 |
| `wordRomanization` / `yromalrc` | string | 逐字音译 |
| `wordByWord` / `yrc` | string | 逐字歌词（YRC） |
| `ttml` | string | AMLL TTML（带 `x-roman` / `x-translation` 角色） |
| `pureMusic` | bool | 纯音乐标记 |
| `offsetMs` | number | 整体时间偏移 |

`lines[]` 每项：`text`（必填）、`startMs`（可选；缺省表示无时间的纯文本行）、`translation` / `translatedLyric`、`romanization` / `romanLyric` / `romaji`。

- 普通 LRC 没有明确音译标记时，客户端不会凭语言或重复时间戳去猜音译；要提供音译就给 `romanization` 轨道或 TTML 的 `ttm:role="x-roman"`。
- 歌词由客户端下载并缓存，插件不需要管理本地文件。用户关闭罗马音后，正在播放、桌面歌词和导出都隐藏音译，保留原文与翻译。
- `song` 的 `trackNumber`、`discNumber` 和歌词的 `language` 文档说**不被读取**。

### 4.7 扩展能力（可选）

| 操作 | 参数 | 返回 |
| --- | --- | --- |
| `homeFeed` | — | `{featured, featuredSongs, quick, daily, recommended, playlists, albums, editorialPlaylists}` |
| `recommendations` | `limit` | 歌曲数组 |
| `savedAlbums` | `limit`、`offset` | 专辑数组 |
| `charts` | — | 歌单数组；歌曲用 `playlistSongs` 分页取 |
| `radio` | `kind`、`seed`、`playlist`、`limit` | 歌曲数组 |
| `comments` | `id`、`limit`、`offset` | `{hot, latest, total, hasMore}` |
| `setCommentLiked` | `id`、`commentId`、`liked` | 任意值 |
| `listenTogether` | `operation` + 其它字段 | 见下 |
| `exportCookie` | — | 当前平台 Cookie 字符串 |
| `theme` | — | `{theme = {...}, layout = {...}}` |

- `radio.kind`：`personal`（私人漫游，不传种子）/ `artist`（`seed` 是歌手 ID）/ `heart`（心动模式，传喜欢歌单 `playlist` ID，`seed` 是歌曲 ID）。ID 是平台原始标识。
- 评论 ID 用字符串，时间 Unix 毫秒；`hot` / `latest` 是评论数组；一条评论 `{id, content, author, authorId, avatarUrl, time, location, liked, likedCount, replies}`，回复 `{author, content}`。所有远端 ID 都当**不透明字符串**。
- `listenTogether.operation`：`create`、`createMulti`、`join`、`status`、`leave`、`heartbeat`、`command`，可选 `syncPlaylist` / `syncList`。返回值用 `{roomId, inviterId, members}`（成员 `{userId, name, avatarUrl}`）；`code` 缺失视为成功，非 200 失败。心跳每 5 秒一次，`command` 按 `serverSeq` 去重并按 `userId` 忽略自己的指令。`createMulti` 参数 `songId`、`playedTime`、`nextSongIds`；`heartbeat` 有 `roomId`、`songId`、`playStatus`、`progress`、`playlistVersion`。D 的表没有列 `commands` 子操作，R 提到过可选的 `commands`（见 §7）。

### 4.8 数据模型

所有模型都是普通 table；ID 只要保证“同一个实体总返回同一个 ID”。客户端会把 provider、连接和实体类型编码进 `MusicId`。

- **歌曲**：`id`（string/number，必填）、`title`、`artists`（歌手对象数组，至少每项 `id`+`name`）、`albumId`、`albumName`、`coverUrl`、`durationMs`（缺省按 0 显示 0:00，尽量填）、`starred`、`contentType`、`suffix`、`bitRate`、`translatedTitle`。
- **专辑**：`{ id, title, artists, coverUrl, year, songCount, description }`
- **歌手**：`{ id, name, coverUrl, description, albumCount }`
- **歌单**：`{ id, name, description, coverUrl, songCount, owner, writable, isPublic, isFavorites }`
- 容易踩的点：`id` 必须非空（空 ID 直到被当请求参数用时才炸）；布尔字段只认真正的布尔；`coverUrl`、`owner`、`contentType` 这类可空字段只接受字符串或 `nil`，传数字直接判无效负载；数字字段接受整数与浮点。

### 4.9 错误码与重试矩阵

预期内的失败返回 `{ error = { code, httpStatus } }`。

| 码 | 含义 | 客户端行为 |
| --- | --- | --- |
| `40` | 未登录或登录已失效 | 提示重新登录 |
| `41` | 同上（兼容旧值） | 提示重新登录 |
| `44` | 同上（兼容旧值） | 提示重新登录 |
| `401` | HTTP 未授权 | 提示重新登录 |
| `403` | HTTP 禁止访问 | **单凭此状态不判定登录失效** |
| `429` | HTTP 限流 | 停止尝试其他远端音质，稍后重试 |
| `70` | 当前歌曲或音质不可用 | **只有这个业务码**触发尝试下一档远端音质 |
| `408` | 插件调用超时（宿主产生） | 网关对 `stream` 最多重试一次；不等于上游 HTTP 408 |

- `code` 落在 400–599 会被当成 HTTP 状态解释；业务错误码用范围外的数值（如 70、429 是文档认可的）。
- 实际认证失败判断：业务码 `40` / `41` / `44`，或 `httpStatus = 401`。
- 错误对象里不要放服务端响应正文或凭据（可能显示在界面上）；排查细节写 `host.log`。
- `return nil`：只有 `session` 表示未登录；`stream` 要求对象，`nil` 是无效负载，**不等于业务码 70**。
- `httpStatus` 优先于 `code` 里的状态码。

---

## 5. host 能力：优先级、授权与安全

来源：D [`#http`](https://lazer.naominet.dev/docs#http)、[`#crypto`](https://lazer.naominet.dev/docs#crypto)、[`#utils`](https://lazer.naominet.dev/docs#utils)、[`#storage`](https://lazer.naominet.dev/docs#storage)、[`#files`](https://lazer.naominet.dev/docs#files)、[`#resources`](https://lazer.naominet.dev/docs#resources)、[`#timer`](https://lazer.naominet.dev/docs#timer)、[`#player`](https://lazer.naominet.dev/docs#player)、[`#data-access`](https://lazer.naominet.dev/docs#data-access)、[`#connections`](https://lazer.naominet.dev/docs#connections)、[`#settings`](https://lazer.naominet.dev/docs#settings)、[`#pages`](https://lazer.naominet.dev/docs#pages)、[`#theme`](https://lazer.naominet.dev/docs#theme)、[`#events`](https://lazer.naominet.dev/docs#events)、[`#permissions`](https://lazer.naominet.dev/docs#permissions)、[`#grants`](https://lazer.naominet.dev/docs#grants)。

### 5.1 权限清单与授权模型

| 键 | 类型 | 上限 | 用途 |
| --- | --- | --- | --- |
| `network` | 字符串数组 | 32 | `host.http` 的目标主机（HTTPS 白名单，语法见 §2.3） |
| `socket` | 字符串数组 | 32 | TCP 连接目标；**为空时回退 `network`** |
| `socketServer` | `host:port` 数组 | 16 | TCP 监听地址；为空时回退 `websocketServer` 的绑定声明 |
| `websocket` | 字符串数组 | 32 | WebSocket 连接目标（`ws` / `wss`） |
| `websocketServer` | `host:port` 数组 | 16 | WebSocket 监听地址 |
| `storage` | 布尔 | — | 键值存储 |
| `appearance` | 布尔 | — | 读取 / 修改全局强调色 |
| `filesystem` | 布尔 | — | 文件沙箱（别名 `files` / `file`） |
| `data` | 字符串数组 | 5 | `library`、`profile`、`history`、`native_audio`、`native_control` |

**授权规则（D `#permissions` / `#grants`）**

- `storage` 与 `appearance` **只需在清单声明，不另行弹窗**。
- 网络、连接、文件沙箱和私有数据：**除了声明范围，还须取得对应的运行时授权**。
  - 首次使用网络：对清单允许的目标按插件申请 `network` 授权，不逐域名弹窗；每个请求仍校验目标地址。
  - 首次调用数据接口：触发对应 `data` 权限申请；拒绝则抛错（`Plugin data permission denied`，code 403）。
  - `host.request_permission(scope)` 主动申请，返回布尔；**未声明的 scope 直接 `false`**。不要在启动 / `describe` 阶段申请数据权限，等用户点击按钮 / 菜单项 / 外部前端明确请求后再申请。
  - `host.permissions()` 返回 `{declared, granted}`，**只列 `permissions.data` 的数据权限**，不含网络、文件等授权。
  - `host.info().permissions` 列的是清单声明，**不代表实际授权状态**。
- 授权按插件存储；用户可在插件详情逐项撤销，**撤销不需要重启插件**；正在加载但尚未返回 Lua 的私密数据也会被丢弃。插件更新**重置全部授权**，要重新同意。
- 停用或卸载：关闭该插件所有连接与监听端口。
- 数据权限 scope 语义：`library`=歌单/指定歌单或专辑曲目/本地音乐/搜索/按目录 ID 播放；`profile`=已连接平台与当前账号资料；`history`=最近播放与本机次数/跳过/时长统计；`native_audio`=原生音频格式/输出条件/缓冲欠载/设备名称摘要；`native_control`=桌面/悬浮歌词的设置。

**host 特性探测**：`host.info().features` 是**字符串数组**（用 `ipairs` 检查成员，不是按名称索引的表，也不是授权清单）。例如包含 `http`、`crypto`、`drm`、`storage`、`resources`、`player`、`player_lyrics`、`player_recent`、`data_permissions`、`native_host_v1`、`websocket`、`sleep`、`pages`、`page_edit`、`timer`、`filesystem`、`appearance`、`socket` 等；两端都报 `websocket`，**只有原生报 `socket`**；都没有单独的 `websocket_server` 标志。实际可用性还取决于运行平台、引擎和用户授权。

### 5.2 P0：无网络即可实现（建议最先做）

| 接口 | 事实（Lazer 文档） |
| --- | --- |
| `host.json_encode(value)` / `host.json_decode(text)` | JSON 编解码；解析失败按宿主错误处理。 |
| `host.url_encode(text)` / `host.url_decode(text)` | URL 百分号编码/解码。 |
| `host.now()` | Unix 毫秒整数时间戳。 |
| `host.random_hex(count)` | 安全随机十六进制，`count` 1–1024，默认 16，输出长度 `2×count`。 |
| `host.log(level, message, data)` | 写宿主诊断日志；`level` 默认 `info`；消息截断到 2048 字符；会脱敏。 |
| `host.info()` / `host.plugin_info()` | 清单、运行时类型、可用特性；不含 Cookie、令牌、签名 URL、其他插件数据。 |
| `host.resource(path)` / `host.read_resource(path)` / `host.resource_keys()` | 读包内文本资源（`.json`/`.md`/`.txt`/`.html`/`.css`/`.js`/`.svg`）；不存在返回 `nil`；路径大小写需与 ZIP 一致；**只读、无需文件权限、不能访问宿主 FS**；宿主不执行这些 JS。 |
| `host.cookie_compact(text)` / `host.cookie_field(text, name)` / `host.cookie_merge(previous, updates)` | 纯字符串处理：压成 `名=值`、取字段、合并响应 Cookie；**不发请求**。 |
| `host.storage_get(key)` / `storage_set(key,value)` / `storage_keys()` / `storage_clear()` | 需清单 `"storage": true`。值按 JSON 序列化；`storage_set(key, nil)` 删除键；`keys` 升序；原生端序列化后总 UTF-8 数据超过 **1 MiB** 写入报 `Storage full`。**未声明时 get/keys 静默返回 `nil`/空表，set/clear 抛错。** |
| `host.crypto({operation=..., ...})` | 见下；不需要权限。 |
| `host.drm({operation=..., ...})` | 媒体字节解密，见下；当前原生与 Web 都报 `drm`，**没有单独清单权限或运行时授权项**。 |

**`host.crypto` 操作**（输入统一取 `text` 或 `input`，除特别说明外返回字符串）：

| operation | 额外参数 / 输出 |
| --- | --- |
| `md5` / `sha1` / `sha256` | 小写十六进制摘要 |
| `hmac` | `key`；`algorithm` = `sha1` / `md5` / 其它（默认 `sha256`）；十六进制 HMAC |
| `base64` / `base64_decode` | Base64 编码 / 解码 |
| `xor` | `key`；`encoding=hex` 否则按 Base64 解析输入；`outputEncoding=hex/utf8` 否则 Base64；**`key` 为空时原样返回输入、不做解码** |
| `zlib_inflate` / `zlib_deflate` | 输入先 Base64 解码再解压 / 压缩后 Base64；失败返回空字符串，不抛错 |
| `krc_decode` | KRC 歌词解码；失败返回空字符串 |
| `rsa_modpow` | `modulus`（十六进制）、`exponent`（默认 65537）、`width`（默认 256）、`reverse`、`inputEncoding`；定宽小写十六进制 |
| `aes` | `key`；`mode=cbc`（否则其它）；CBC 必填 `iv`；`decrypt`；`encoding=hex` 或 base64 |

**`host.drm`**：`aes_block`、`aes_samples`、`cenc_sample`、`rsa_decrypt`、`aes_cmac`、`constant_time_equals`；输入 base64 / `hex:` 前缀十六进制 / 字节数组，输出默认 base64；**单次上限 8 MB**。CBC/ECB 要求块对齐，CTR 任意长度，CENC 用 `subsamples = {{clearBytes, encryptedBytes}, ...}`。**错误以 `{error="..."}` 返回，不抛异常**。

> **Sulafat 优先级建议**：`json_*`、`url_*`、`log`、`info`、`now`、`random_hex`、`cookie_*` 最便宜，应先做；`storage_*` 与 `crypto` 次之（它们能离线单测）；`resource*` 取决于是否真的实现包内资源；`drm` 可以更晚。未做 `storage` 时不要接受清单的 `"storage": true` 然后假装能用；至少要在状态里显示“权限未实现/未授权”。

### 5.3 P1：需要网络 —— 必须声明 + 授权，且有白名单

| 接口 | 清单键 / 运行时授权 | 关键规则 |
| --- | --- | --- |
| `host.http(spec)` / `host.http_json(spec)` | `permissions.network` + `network` 授权 | 仅 `https`，URL 不能带用户名密码；主机必须匹配 network（否则 `Network permission denied`）；首次访问清单域名才申请授权。方法 `GET/POST/PUT/DELETE/PATCH/HEAD`。请求头 `host`、`content-length`、`connection` 被丢弃。**不自动跟随重定向**（3xx 原样返回）。请求体 UTF-8 文本最多 2 MiB（默认 Web 中继不向上游发 GET/HEAD 的 body）。响应体原生最多 8 MiB；默认 Web 中继最多读 3 MiB 上游响应、封装 JSON 后最多 4 MiB。超时：原生连接 20 秒、整次调用 30 秒；默认 Web 中继上游 25 秒、浏览器等待 30 秒。返回 `{status, headers, body}`；多个同名响应头用换行合并。`http_json` 解析 body，空 body 返回 `nil`，解析失败抛错。 |
| `host.socket(spec)` | `permissions.socket`（为空回退 `network`）+ 运行时 `socket` 授权 | TCP 主动连接；`connect`（默认，别名 `open`）参数 `host`、`port`、可选 `timeoutMs`，返回 `{id, host, port}`；之后用同一 `id` 调 `send` / `receive` / `close`。`id` 省略为 `"default"`。接收可 `format="binary"` / `"text"`，省略时优先 UTF-8，失败返回字节数组。**仅原生**（Web 的 `socket` 字段为 nil）。 |
| `host.websocket(spec)` | `permissions.websocket`（`ws`/`wss`）+ 运行时 `websocket` 授权 | `open`（默认）`url` → `true`；之后同 `id` 的 `send` / `receive` / `close`；帧按文本或字节数组返回；接收超时 `nil` 不关连接。Web 也可用。 |
| `host.socket_server(spec)` | `permissions.socketServer`（为空回退 `websocketServer`）+ 运行时 `socketServer` 授权 | 仅原生；监听 `host`、`port`；返回 `{id, host, port}`（实际端口）。`accept`、`clients`、`send`、`receive`、`broadcast` 等。 |
| `host.websocket_server(spec)` | `permissions.websocketServer` + 运行时 `websocketServer` 授权 | **必须是独立授权**；只授 `websocket` 不允许监听。Web 不支持（恒定报不支持）。地址只允许明确 IP 或 `localhost`，端口 0–65535，不支持通配域名；`127.0.0.1:11444` 只授权该地址和端口；`0.0.0.0:11444` 才监听全部 IPv4；系统分配端口用 `port=0`（清单如 `127.0.0.1:0`）。`listen` / `accept` / `clients` / `send` / `receive` / `broadcast` 等。 |

**R（当前仓库）补充**：`host.http` 的 `timeoutMs`（500–20000）可中止挂起请求；WebSocket 客户端和服务端 `timeoutMs` 默认 30000、上限 30000；`path` 可限定握手路径；每个插件最多 4 个服务端、每服务端 32 客户端、16 个主动连接；消息最多 1 MB、单接收队列最多 128 条 / 4 MB，超限关闭连接；`socket_server` 仅原生，`websocket_server` 在 Web 报不支持。这些是 R 的补充，D 的连接一节更简略。

> **IP 防护不是 Lazer 文档的明文规定。** D 明确写了：HTTPS、manifest 主机白名单、运行时授权、重定向不自动跟随、重定向后的目标仍须声明；**没有**写“必须拦截私网 / 回环 / 云元数据 IP”或“DNS 重绑定后复核”。Sulafat 若要做 SSRF 防护，应自行在 DNS 解析后逐个地址检查公网单播（现有 `is_public_ip` 只是策略助手，见 §6.1），并处理重定向到未授权主机。
>
> 注意 Lazer 明确允许本地 TCP/WebSocket 监听与连接（本地桥、外部前端是文档功能），所以“对 socket 也禁止本地”是 **Sulafat 更严格的策略**，需要明说，且可能拒绝合法本地桥插件，不能称为 Lazer 的要求。

### 5.4 P2：文件沙箱（独立权限）

- 清单 `"filesystem": true`（别名 `files` / `file`），**第一次调用文件接口时**才申请“文件管理”授权。根目录是**本插件自己的** `files` 目录；只接受相对路径，`..` 越界与符号链接一律拒绝；不能读插件目录/应用目录/其他插件数据。
- 接口 `host.file(spec)`（`host.files` 同义）：`read`、`write`、`append`、`exists`、`stat`、`list`、`mkdir`、`delete`。
  - `read` → 字符串 / 字节数组 / Base64；`write`/`append` → `{path,size}`；`exists` → bool。
  - `stat` → `{path, type, size, modifiedMs}` 或 `nil`；`list` → `[{name, path, type, size}]`；`delete` → 成功 `true` / 不存在 `false`。
  - 缺省 UTF-8 文本；`encoding="binary"` 读字节数组（0–255 整数表）、写按文本；`"base64"` 解码后写。
  - 限额：单文件 **4 MB**、插件总量 **16 MB**、目录项 **2048** 个。`delete` 默认只删空目录，删目录及内容须 `recursive=true`。Web 的 `stat.modifiedMs` 恒为 0。
- 文件沙箱与 `host.resource`（只读包内资源）不同；两者都不要当成宿主文件系统。

### 5.5 P3：timer / player / data / UI

**计时器（无需额外权限，但需要调度器）**

- `host.timer({id, intervalMs})` → `true`；`{operation="list"}` 返回 ID 数组；`{operation="cancel", id=...}` 取消。周期 **100–60000 ms**，每插件最多 **4** 个，同时在途回调最多 **4** 个；同一个 id 已有回调在跑时，本次 tick **直接丢弃、不排队**。
- 回调以 `call("timer", {id = ...})` 回到插件。tick 可能被合并丢弃；不要写死循环，它和普通调用共享指令预算。注册、取消或关闭插件时清理。

**播放器控制**

- `host.player_control(spec)` 命令：`play` / `pause` / `stop` / `toggle` / `next` / `prev` → `true`；`seek`（`positionMs` 或 `fraction` 0–1）→ `true/false`；`volume`（0–1）→ `true/false`；`play_index` → `true/false`；`shuffle`（`enabled`）→ `{shuffle, repeat}`；`repeat`（`mode` = off/all/one）→ `{shuffle, repeat}`；`status` / `queue` / `track` / `lyrics` / `recent`。
- 查询：`host.player_state()`（= `player_status`）、`host.player_queue()`、`host.player_track()`（= `now_playing`，无当前曲目返回 `nil`）、`host.player_lyrics()`、`host.player_recent()`（需 `history` 权限，最多 100 条）。
- 状态表含 `state`、`positionMs`、`durationMs`、`volume`、`bufferedPositionMs`、`audioReady`、`queueIndex`、`queueLength`、`shuffle`、`repeat`、`track`。**通用 `player_control` 会把空结果转 `true`**；判断有无当前曲目请用 `player_track()`。
- `recent`、`player_recent` 需要 `history`（旧别名 `recent_tracks` 等同样需要）。

**资料库 / 账号 / 数据权限**

- `host.library(spec)`（需 `library`）：`playlists`（默认）、`tracks`（`id` 歌单曲目）、`album`（`id` 专辑曲目）、`local`（本地音乐）、`play`（`kind`=song/album/playlist、`id`、`index`）、`search`（同 `host.search`）。
- `host.search(spec)`（需 `library`）：`query` 非空白、最多 256 字符；`tracks`、`playlists`、`albums`、`artists` 各自是一页，例如 `result.tracks.items`。
- `host.user(spec)`：`profile`（默认，返回当前平台/账号基本资料）、`platforms`；`statistics` 的 `range` = `today` / `last7Days` / `last30Days` / `allTime`（需 `history`，本机统计，不是平台的 `playStats`）。
- 分页统一 `{items, offset, limit, total, hasMore}`；`offset` 从 0 起；`limit` 默认 50、上限 200。数据权限被拒绝抛 `Plugin data permission denied`（403）。不会导出 Cookie、密码、令牌、可播放音源 URL 或本地文件路径。
- 主动申请：`host.request_permission(scope)`；查询：`host.permissions()`。

**原生能力**

- `host.native(spec)`（当前仓库称 `native_host_v1`，`host.info().features` 可探测）：`capabilities`（默认，无权限，列出各操作 `supported` 与 `permission`）、`audio.status` / `audio.devices`（`native_audio`）、`lyrics.status` / `lyrics.configure`（`native_control`，`mode`=off/floating/desktop、`locked`、`lines` 1–5）。
- 成功 `{ok=true, supported=true, data=...}`；平台/引擎不支持 `{ok=false, supported=false, error={code=...}}`；**权限拒绝仍是抛 Lua 错误（可用 `pcall` 区分）**。不承诺 DAC 物理读回，设备索引只是临时快照。

**UI（纯数据、宿主渲染，不能注入 Widget）**

- 设置：`host.add_setting(spec)` 返回宿主已持久化的当前值；类型 `toggle`/`select`/`text`/`number`/`action`；最多 64 项，相同 id 更新；`id` 需 `[a-zA-Z0-9_.-]{1,64}`；`title` ≤120；`select` 1–32 个 `{value,label}`；text ≤2048；number 需 `min`、`max`、`step`。变更通过 `setting_changed` 回调（`args.id`/`args.value`，`action` 的 value 为 nil）。
- 播放器菜单：`host.add_player_menu_item({id,label,subtitle,icon})` → 最多 32 项，点击回调 `player_menu`（`args.id`、`args.track`）。
- 页面：`host.add_page(spec)`（`id`、`title`、`icon`、`elements`…）；元素类型 `text`/`section`/`divider`/`spacer`/`button`/`toggle`/`select`/`slider`/`text_field`；每插件最多 16 页、每页 128 控件；`page_event` 回调带 `page`/`id`/`value`。**`text_field` 上限 16384 字符（硬拒绝，不是截断）。**
- 运行时编辑：`host.page(id)`、`host.pages()`、`host.update_page`、`host.set_page_elements`、`host.add_page_element`、`host.update_page_element`、`host.remove_page_element`、`host.move_page_element`。布局键（gap/inset/maxWidth/align/direction/columns/card/header）宿主会校验；无法识别的字段报错。
- 颜色/外观：`host.colors()` / `host.set_colors({mode, accent})` 需清单 `permissions.appearance`；`mode` fixed/nowPlaying/custom，`accent` 形如 `#RRGGBB`。
- 主题：`describe` 声明 `theme=true`（或直接给 `theme` 字段）后，`theme` 操作返回 `{theme, layout}` 令牌；**只是一组数值/字重，没有 Widget 树**，未知字段忽略、越界回退。`layout` 是布局令牌（`compactInset`、`regularInset`、`maxContentWidth` 等）。主题失败只忽略皮肤，不会让平台启动失败。
- 当前仓库 R 还提到 `host.pages.*` 导航（需 `permissions.navigation`）、`host.dev.*` 调试模块等；D 的 `#compat`/`#permissions` 未列 `navigation`，属于 R-only，见 §7。

**事件回调（全部走 `call`，没有 `args.platform`）**

| operation | args | 触发 |
| --- | --- | --- |
| `setting_changed` | `id`、`value` | 用户改设置项（action 的 value 为 nil） |
| `page_event` | `page`、`id`、`value` | 用户操作插件页面控件 |
| `player_menu` | `id`、`track` | 用户点正在播放页菜单项 |
| `player_event` | `type`、`data`（`data` 字段也在 args 顶层） | `track`：曲目录改变；`queue`：队列修订号改变；`lyric`：歌词更新；`status`：播放状态或进度 |
| `timer` | `id` | 计时器 tick |

- `player_events` **必须**在 manifest `capabilities` 中按精确拼写写（`player_events` 或 `player-events`），写进 `describe` 不算订阅。
- 每次 `player_event` 预算 **1500 ms**，与播放请求共用串行队列。拖动进度条不会单独触发 `track`；播放中 `status` 约每秒更新一次，状态变化也广播；`lyric` 含行数组（`text`、毫秒 `startTime` / `endTime`）与 `pureMusic`。
- 事件不带 `args.platform`；需要平台时插件自己从会话中取。

### 5.6 `host.info()` 形状（文档示例）

```lua
{
  runtime = "native",          -- 或 "web"
  plugin = "community.example.music",
  name = "Example Music",
  version = "1.0.0",
  apiVersion = 1,
  provider = "example",
  capabilities = { ... },
  auth = { ... },
  permissions = { network = {...}, data = {...}, storage = true },
  features = { "http", "crypto", "drm", "storage", "resources", "player",
    "player_lyrics", "player_recent", "data_permissions", "native_host_v1",
    "websocket", "sleep", "pages", "page_edit", "timer", "filesystem",
    "appearance", "socket" },
}
```

`features` 是**字符串数组**（`ipairs` 遍历），不是按名称索引的表；它表示本端已注册的特性，不是用户的授权状态。Web 无 `socket`。

### 5.7 兼容性：原生 vs Web（D `#compat`）

| 项目 | 原生 | Web |
| --- | --- | --- |
| `host.info().runtime` | `native` | `web` |
| `host.socket` / `socket_server` | 有 `socket` 特性，获授权可用 | 未注册（字段为 nil） |
| `host.websocket_server` | 可用 | 恒报不支持 |
| `host.websocket` | 可用 | 可用 |
| `host.http` | 原生 HTTP 客户端 | 同源中继 `/api/plugin-http`；大小/超时不同 |
| 键值存储 | UTF-8 JSON 总量 1 MiB | 浏览器存储与配额 |
| `host.file` | 真实文件系统（沙箱） | 浏览器存储；`stat.modifiedMs` 恒 0 |
| 超时处理 | 重建 isolate | 不重建 VM |

- `apiVersion` 目前只有 1，不认识的版本整包拒绝，不会“尽量兼容”。能力名大小写与分隔符不敏感。新客户端跑旧插件：未实现的能力只是不出现入口；旧客户端跑新插件：多出来的操作会被忽略，但清单权限与能力声明仍然生效。

---

## 6. Sulafat 现状与“本轮边界”建议

> **阅读顺序提示**：§6.1–6.2 写于开始实现之前，描述的是当时旧代码与建议；如果你想看本轮最终实际做到了什么、哪些没有做，直接看 **§6.4 实现结果（2026-12-24 晚）**。不要用 §6.1 的旧现状判断当前代码。

> 本节是 **【Sulafat · 计划/未验证】**，不是 Lazer 文档。现状为 2026-12-24 读工作区代码的事实；建议需 lead 确认。

### 6.1 现状对照（事实）

| 维度 | Sulafat 现在的代码 | 与 Lazer v1 的差距 |
| --- | --- | --- |
| manifest | `Manifest { id, name, version, apiVersion, entry, permissions{network, media, storage} }`（`lilt-lua/src/lib.rs` 16–36 行）；`validate_manifest` 61–94 行 | 缺 `type`、`provider`、`description`、`author`、`capabilities`、`auth` 和多数权限键；`permissions.media` 不是 Lazer 键；校验规则偏弱（无完整 id regex、SemVer、provider 正则）。 |
| 安装 | `PluginSource::load_dir` + `scan_plugins` 扫目录（backend 1203–1299 行） | 没有 ZIP 安装、16 MB / 8 MB / 2 MB / 256 文件 / 路径规则、顶层目录提升、旧版本保留。 |
| 入口 | `PluginRuntime::new` 用 `mlua` 加载 entry，检查 `call` 为 function（127–177 行）；提供 `describe()`、`search(provider, query, cursor, limit)`、`resolve(provider, id)`（194–214 行） | 声明是 `call` 契约，但**封装层是自家操作**：`provider/query/cursor/limit` 而不是 `args.platform` + `query/limit/offset`；是 `resolve` 不是 `stream`；没有 `song`/`album`/`albums`/歌单/歌词。 |
| host | 只注入 `host.log`（空实现）和 `host.json_encode` / `json_decode`（129–159 行）；无 `host.url_*`、`storage_*`、`crypto`、`info`、`resource`、`http`… | 文档要求的 host 面没有开。 |
| 沙箱/预算 | `Lua::new()` + `mlua`（Cargo.toml feature `luau`）；代码中没有标准库移除、没有替代 `require`、没有 250000 指令 / 40 秒预算、没有 VM 重建、没有 `pcall` 异步宿主语义。`scan_plugins` 在 UI 命令线程同步执行 `PluginRuntime::new` + `describe`（TODO.md 50 行自述）。 | 不可称沙箱/预算已做。 |
| 网络策略助手 | `allows_host`、`is_public_ip`、`CROSS_ORIGIN_STRIP_HEADERS` 有单测（220–344 行），但全仓库检索只看到定义与测试，**未接到任何 HTTP 客户端** | 不是网络授权或 IP 防护已实现的证据。 |
| 快照/事件 | `lilt-protocol` 的 `Snapshot` 是一张包含 UI、队列、歌词、`plugins: Vec<PluginRow>` 等的大快照（`lilt-protocol/src/lib.rs` 199–331 行）；事件只有 `SnapshotPublished { revision }` | Lazer 的 `call` 回调与数据边界规则是后续 Snapshot/事件分离的约束来源（见 §6.3）。 |
| 方言 | `mlua = { version = "0.11", features = ["luau", "serialize"] }`，运行时是 Luau | Lazer 的 `pubspec.yaml` 是 `lua_dardo_plus`（Lua 5.3 VM）。**不是同一个语言实现**；只能谈 API 级子集，不能谈 Lua 语义级完全兼容（`goto`、整数/浮点、标准库、错误消息可能不同）。 |

### 6.2 建议的本轮边界：**Lazer API v1 兼容子集（离线核心）**

> 建议本轮只把可离线验证的契约做扎实，**不开放网络**。如果要做网络，宁可另起一轮并补授权/白名单/IP 防护，也不要“先开 host.http 再说不安全”。

#### A. 本轮“应做到”（建议）

1. **manifest schema 1 字段级解析与校验**
   - 补齐 `type`、`provider`、`description`、`author`、`capabilities`、`auth` 的解析与规则；按文档校验 `id` regex、`name ≤100`、SemVer、`apiVersion === 1`、gateway 的 `provider` 必填且不为 `local`、`entry` 安全相对路径且 `.lua`。
   - 校验 `permissions` 的已知键/类型/上限；**不要把未实现的权限当已授权**。`permissions.media` 不应再当作 Lazer manifest 字段（或至少明确标为 Sulafat 私有扩展，不能用于宣称 v1 兼容）。
   - 失败信息可定位字段（比 Lazer 原文更友好是可以的），但拒绝语义要一致：不合法整包不受理。
2. **入口与数据边界**
   - 入口只执行一次；必须返回带 `call` 的 table；所有调用走 `call(operation,args)`；支持 `args.platform`。
   - 实现 `nil` / bool / number / string / 数组 / 字符串键表的边界校验：深度 48、键数 100000、整数或字符串键、数组 `1..n` 语义、拒绝 NaN/Inf、拒绝函数/协程/userdata；错误路径清楚。
   - `nil` 语义按操作区分：`session` 允许；`stream` 等对象返回不允许。返回 Lua `error` 与 `{error={...}}` 两层区分。
3. **只读 provider 操作子集**（全部按文档入参/返回）
   - `describe`（`providers[]`、能力名规范化、`args.platform` 路由）；`session`。
   - `search`、`song`、`album`、`albums`、`albumSongs`、`artist`、`artistSongs`、`artistAlbums`。
   - `playlists`、`playlist`、`playlistSongs`、`favorites`。
   - `lyrics`、`stream`。
   - `describe` 里声明的 `capabilities` 必须只含真正实现了的操作；不得返回未实现的能力。
   - 返回形状按 §4.8；分页按 `limit/offset`；空表→空 map 规则；错误码按 §4.9。
   - 本轮不做写操作和登录流程（见 B）；`session` 只返回只读会话（若还没有任何登录入口，允许恒 `nil`）。
4. **错误码映射（最少这组）**
   - `40/41/44/401` → 登录失效；`70` → 不可用；`429` → 限流；`403` 不当登录失效；`408` → 超时/预算；`httpStatus` 优先于 `code`；400–599 作 HTTP 状态解释。
   - 不把 `{error={...}}` 当 Lua 异常吞掉；不把 Lua 错误文本直接给用户（日志记录）。返回 `nil` 不冒充 code 70。
5. **隔离、预算与沙箱（不能省，否则不要叫兼容子集）**
   - 每插件独立 VM；同插件调用串行；每个调用的 250000 指令 / 40 秒预算（至少墙钟强制执行；指令计数若用 Luau 实现不了，**必须明确写“仅实现墙钟，未达到 250000 指令契约”**）。
   - 启动握手 40 秒；`lyrics`、`song` 各 10 秒（如实现）；`stream` 默认预算且 408 后最多重试一次（若实现）。
   - 超限 → code 408、该次调用失败、VM 重建；模块级状态按重建丢弃（持久 storage 仍保留）；会话在宿主侧保留。
   - 实现文档的库移除与 `require` 重写：移除 `io` / `os` / `package` / `debug` / `dofile` / `loadfile` / `load` / `loadstring`，`print` 不再作为输出（用 `host.log`）；`require` 只解析包内 `.lua`，`/`→`.`，缓存，一次执行，入口不可被 require，缺模块报 `unknown module: <name>`。
6. **离线 host 子集（P0）**
   - 优先：`json_encode` / `json_decode`、`url_encode` / `url_decode`、`log`、`info` / `plugin_info`、`now`、`random_hex`、`cookie_*`。
   - 其次：`storage_*`（声明 `storage:true`；未声明读 nil/空表、写抛错；1 MiB 总量与 `Storage full`）、`crypto`（先 md5/sha1/sha256/hmac/base64/base64_decode/zlib 等，能实现多少就诚实列多少）、`resource*`（必须真的来自受校验的包内资源；否则不暴露）。
   - `host.info().features` 必须如实列出本端实现；不要列没做的。
7. **测试证据（建议至少覆盖）**
   - manifest 反例：缺 `apiVersion`、错 id、gateway 缺 provider、entry 越界、`*.co.uk`。
   - `describe` 多平台 + `args.platform`；未知 operation 报错；`session` 返回 nil / 对象。
   - 数据边界：函数返回、循环表、NaN、深度 >48、非字符串/整数键。
   - 分页：满 limit 的末页语义；空数组跨边界为 map 的接受。
   - 错误：40/41/44/401、403、429、70、408、错误对象里带响应正文（不应显示）。
   - 预算：死循环 408、VM 重建后模块状态丢失、storage 保留；`require` 缓存与入口不可 require；`io`/`os` 为 nil。
   - 快照中不出现 `stream.url` 或 `headers`（若开始接队列快照）。

#### B. 本轮“暂不做”（必须明说未实现）

- **网络与连接**：`host.http` / `http_json`、`socket`、`socket_server`、`websocket`、`websocket_server`；网络/连接授权弹窗；listener/连接关闭回收；`timeoutMs`。
- **文件沙箱**（`filesystem` and `host.file`）、`appearance`（`host.colors` / `set_colors`）、`host.drm`、`host.sleep`。
- **timer**、**player_***、**data / library / user**、**native**、**UI**（settings/menu/pages/layout/theme/navigation/events）；`player_event` 的 1500 ms 预算属于以后做 UI/事件时一并实现。
- **写入类 provider 操作**：`loginCookie`、`loginPassword`、`sendCaptcha`、`loginCaptcha`、`qrKey`、`qrUrl`、`qrCheck`、`logout`、`exportCookie`、`scrobble`、`playStats`、`setFavorite`、`createPlaylist`、`addToPlaylist`、`removeFromPlaylist`，以及所有扩展能力（`homeFeed`、`recommendations`、`savedAlbums`、`charts`、`radio`、`comments`、`setCommentLiked`、`listenTogether`）。
- **ZIP 安装器**：如果本轮仍从目录加载，就把“ZIP 布局/限额/路径/类型校验/目录提升”列为 TODO，不要对外说支持“安装 Lazer ZIP 插件”。目录加载不满足 ZIP 限制语义。
- **市场/发布流程**（`plugins.json`、`schemaVersion`、`sha256`、SemVer 匹配）与多平台 UI。
- **`roles` / `resolveSource` / `resolveLyrics`**：当前 D 和 R 都没有；不要按旧 R0 快照实现（见 §7）。

#### C. “不能谎称完成”的话术红线

- ❌ “已兼容 Lazer API v1” / “可以运行 Lazer 插件”——除非 §6.2A 全部完成且只列真正实现的操作。即使完成，也只能说 **“Lazer API v1 兼容子集（离线核心：…operation 列表…）”**。
- ❌ “可以运行插件市场里的 Lazer 插件”——市场插件普遍依赖 `host.http`、`crypto`、`storage`；没有网络 host 就不能。
- ❌ “支持 ZIP 插件安装”——目录扫描 `plugins/` 没有 ZIP 大小/类型/路径/顶层目录规则。
- ❌ “Lua 沙箱已实现”——没有真正移除库、替换 `require`、限制运行时，就不能说。
- ❌ “250000 指令 / 40 秒预算 / VM 重建已做”——没有强制执行与测试就不算；只能做墙钟时不要宣称指令预算。
- ❌ “与 Lazer 的 Lua 5.3 兼容”——Sulafat 是 Luau（`mlua` feature `luau`）；只能按 API 契约对齐，语言语义要单独验证。
- ❌ “网络白名单 / IP 防护已实现”——`allows_host` / `is_public_ip` 存在但没接到 HTTP 客户端；更不要拿它当 SSRF 防护验收。
- ❌ “权限模型已实现”——没有 grant 流程时，清单里的 `permissions` 只是文字；`host.info().features` 也不是授权。
- ❌ “后端快照/事件已分离”——见 §6.3，当前事件只有 `SnapshotPublished`，分离需要之后的设计与测试。
- ❌ “所有 provider 操作/所有 host API 都支持”——必须按已实现子集逐个列；未实现的返回值/能力不得虚构。

### 6.3 为“后端快照/事件分离”留下的接口约束（建议，未验证）

Lazer 没有规定 Sulafat 的内部快照结构；但它的以下事实应作为后续分离的约束：

1. **所有回调都走 `call(op,args)`，与普通请求共享串行队列**：`setting_changed` / `page_event` / `player_menu` / `player_event` / `timer`。`player_event` 一次 1500 ms；`timer` tick 在已有回调时被丢弃。因此后续“事件”应是**投递给插件执行队列的 call**，而不是与快照刷新并行的另一套可重入调用；同一个插件的调用绝不能并发（包括异步 host 调用等待期间）。
2. **事件不带 `args.platform`**：事件结构应保留 `plugin_id`，但不能再依赖 `args.platform` 路由；快照里的平台/账号身份要由插件自己按会话前缀维护。
3. **快照不存取流 URL/头**：D 明确规定队列快照只存曲目标识与元数据，不保存 `stream` 的 URL 或请求头。所以后续快照应只有持久/可公开的曲目元数据；取流结果应作为“当次调用的临时结果”保留，而不是进入 `Snapshot` 或被广播给无关订阅者。
4. **数据权限与凭据不过模拟快照**：`host.library` / `user` / `player_recent` 返回的数据受权限保护；Cookie、令牌、本地路径、音源 URL 不应出现在任何快照或普通事件文本里。撤销权限要能立即阻止下一次读取。
5. **建议的分层（草案）**：`PluginHost` 只产出带修订的不可变领域状态快照（插件注册/授权/已提交的目录与队列元数据）；`PluginEventQueue` 产出有序 `PluginEvent { pluginId, seq, kind, payload }`，事件与快照用不同的 revision/序号，且事件消费有背压、合并、丢弃策略；插件 VM 的队列只接受 `call` 请求，由调度器按插件串行执行。**这些名字和形状只是建议，未进入本仓库协议。**
6. **验收**：若做分离，至少要有“快照发布不会携带 stream URL/headers”“事件不穿越正在执行的 call”“timer 在途时 tick 被丢弃”“插件更新后 grant 重置”“撤销权限后事件/数据读取失败”的测试证据，才能声称完成。未做之前，按 §6.1 的现状如实写。

### 6.4 实现结果（2026-12-24 晚）

> 本节是实施后的核对，不是上游文档。只列实际写入代码并验证的能力；未列出的仍视为未实现。

#### A. 已实现并验证

- **共享后端**：新增 `lilt-backend` 库持有曲库、队列、播放、歌单、持久化与 Lua 运行时；`lilt-core` 只做 Bern 协议适配。
- **Snapshot / Event**：协议状态为 `#[state] Snapshot`，含 `backend_revision`；适配层在命令与 `wake` 后拉取完整快照，发出并缓存 `BackendEvent::SnapshotPublished { revision }`。GUI/CLI 都走同一套协议命令；CLI 外层 `revision` 是 Bern 计数，`values.backend_revision` 是共享后端修订号。
- **清单**：`Manifest` 支持 `id,name,version,apiVersion,entry,description,author,type,provider,capabilities,auth,permissions{network,storage,filesystem,data}`（另有兼容旧数据的 `media` 字段）；校验 id/name/SemVer/apiVersion/provider/entry/auth/network 白名单规则。为兼容历史，`type` 缺省按 gateway；**未知 type 会拒绝**（与站点“未知按 gateway”的宽松规则不同）。
- **目录包**：`PluginSource::load_dir` 检查允许类型、路径安全、大小写冲突、软链接、entry 是否存在，以及 256 文件 / 8 MiB 总量 / 2 MiB 单文件 / 200 字符路径上限；忽略打包杂物。全部 Lua 模块与文本资源在加载时进内存。
- **入口与数据边界**：入口执行一次且必须返回带 `call` 函数的 table；`call(operation,args)` 能用 `args.platform`；提供 `describe/search(provider,query,limit,offset)/lyrics(provider,id)/stream(provider,id,quality)` helper。JSON/Lua 边界拒绝函数、userdata、非法键、NaN/Inf、循环、超深度(48)/超表(100000)；空表可转对象 `{}`，不强行伪造空数组。
- **沙箱**：Luau 仅加载安全基础库；`io/os/package/debug/dofile/loadfile/load/loadstring/print/getfenv/setfenv` 置 nil；`require` 只从包内加载、缓存且入口不可 require；host 表冻结。
- **预算**：默认 250,000 指令（Luau interrupt 每回调按 1000 近似扣费，**不是精确退役指令计数**）+ 40s 墙钟；启动也用预算；内存限制 64 MiB 已实测生效；超时返回 `Timeout`，下次调用前惰性重建 VM，持久 storage/log 保留。`host.sleep` 被墙钟截止限制。
- **离线 host**：`json_encode/json_decode`、`url_encode/url_decode`、`log`（环形缓冲 256 条）、`info/plugin_info`、`resource/read_resource/resource_keys`、`storage_get/set/keys/clear`（声明 storage，未声明时读静默空/写报错，1 MiB 上限，`data_dir/storage.json` 持久化）、`crypto` 的 md5/sha1/sha256/hmac(md5/sha1/sha256)/base64/base64_decode/xor/zlib_deflate/zlib_inflate、`cookie_compact/field/merge`、`now`、`random_hex`、`sleep`、`permissions`（只声明、granted 空）。
- **不联网**：`host.http` 存在但立即报 `host.http is unavailable: network transport is not enabled in this build`，不发起任何请求；`allows_host/is_public_ip/CROSS_ORIGIN_STRIP_HEADERS` 保留为未来网络传输的纯策略函数。
- **接入**：设置→插件开关/重载扫描目录，校验并用每插件独立运行时调用 `describe` 列表；运行时存入 `lilt-backend`，关闭时清空；storage 目录是 `<data>/plugin_data/<id>/storage.json`。示例已更新为 Lazer 风格 gateway 清单与 `call` 入口。

#### B. 仍明确未实现

- **ZIP 安装器 / 自动提升顶层目录 / 原子更新旧版本**未做；当前仍是把已解压目录放进 `plugins/`。
- 真实 `host.http`、socket、WebSocket、所有运行时网络授权与限制、文件沙箱、timer、player、data/library/user、native、UI/settings/pages/theme，及数据权限 grant 流程。
- 写入类 provider 操作（登录/二维码/收藏写入/歌单增删/上报）与扩展平台能力；只提供通用 `call` 与 describe/search/lyrics/stream helper，**没有** 对每个操作返回值做 Lazer 模型强校验。
- `host.crypto` 未做 AES/RSA/KRC；`host.drm` 未做。
- 未知 `type` 回退 gateway 的宽松行为未采用；`permissions.media` 是兼容旧清单的私有字段，不是 Lazer v1 键。
- **GUI/队列尚未消费 provider 的 search/lyrics/stream 结果**；当前可见效果仍只是加载/describe 清单，在线音源与搜索 UI 是后续工作。
- **不是完整兼容、不是同一语言实现**：运行在 Luau；Lazer 仓库当前用 Lua 5.3 VM。不能说“可运行市场上所有 Lazer 插件”或“Lazer API v1 完全兼容”。

#### C. 验证证据

- `cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol`：**53 通过**（lilt-lua 41，后端 4，适配层 2，audio 3，domain 3；protocol 0）。
- `cargo fmt --all`；`bern check --target windows`（18 components / 1 window）；`bern build --target windows --release` 通过。
- 原生 app + 生成 CLI：启动原生窗口；`lilt set-lua --enabled true` 后示例与临时 storage 测试插件均加载，storage.json 写入 `{"loaded":{"count":1}}`；关闭 Lua 后运行时与插件清单清空；`backend_revision` 随命令递增。
- 初稿时尚未重新打发行 ZIP；随后已由 `scripts/build-windows-beta.ps1` 产出 `0.3.0-beta.1`
  并继续产出 `0.3.0-beta.2` / 当前 `0.3.0-beta.3` ZIP 与隔离冒烟截图（记录见 [`BETA-RELEASE.md`](BETA-RELEASE.md)）。
  全量真实曲库、长期内存曲线、第二台机器/Windows 10 验证仍未重跑。

### 6.5 后续 beta.3 更新：网易云插件接入后的实际边界

> 本节更新 §6.4 中已经过时的“仍明确未实现”部分。背景、安装与验证见
> [`PLUGINS-NETEASE.md`](PLUGINS-NETEASE.md)；原始 API 参考（§1–5）保持不变。

- **`host.http` 已实现（Windows）**：WinHTTP HTTPS，仅允许 manifest `permissions.network` 内的 host+port；DNS 预检拒绝非公网 IP；自动重定向关闭；请求 2 MiB / 响应 8 MiB 限制；请求头过滤与 CRLF 校验。其它平台返回不可用；socket/WebSocket/timer/player/UI/data 权限、文件沙箱仍未实现。
- **`host.crypto` 补上 AES-128/192/256 CBC+ECB（PKCS7）与 `rsa_modpow`**；可用于网易云 WEAPI/EAPI。KRC/AES/RSA 之外未实现，`host.add_setting` 仍缺。
- **预算单位校准**：Luau interrupt 每回调计 1（原每回调 1000 过严，真实插件请求会误超时）；250,000 单位 / 40s / 64 MiB 的默认约束保留，无限循环/墙钟超时并重建 VM 的测试仍通过。
- **第一个真实插件**：本机 Lazer 已安装的 `lazer.netease 1.3.8`（closed-source / Private，**不属于本项目、不随 Sulafat 包分发**，仓库不提供其导入/安装脚本）。实际运行时测试通过：`describe`、公开搜索“周杰伦”（6 首）、歌词候选、`stream(low)`（`audio/mpeg`, `m801.music.126.net` 在 `*.music.126.net` 白名单内）。
- **GUI/后端入口**：新增“网易云搜索”与“网易云”tab；结果元数据入 Snapshot，点击后缓存 128 kbps 流到 `<data>/streams/netease` 并交既有音频引擎；插件歌词/封面走同一运行时；设置→账户有 Cookie 登录/检查/退出（安全输入、Cookie 不进入快照/事件/日志）。
- **仍不能称完整 Lazer 兼容**：语言仍是 Luau（Lazer 用 Lua 5.3），无 ZIP 安装/自动提升、无账号扫码/密码 UI、无写歌单/收藏/评论/排行榜/首页/一起听/播放上报 UI；仅实现了 `call`/describe/search/lyrics/stream helper 与网易云的公开搜索、缓存播放、歌词、Cookie 登录路径。
- **验证限制**：真实网络测试是在插件运行时层面完成；当前测试会话对短路径副本窗口的 CLI 控制通道发现不稳定，完整 GUI→联网搜索→缓存→播放链路仍需在最终 beta.3 包由用户实际复核。**不要把运行时 live 测试通过等同于 GUI 端到端已验收。**

---

## 7. 版本差异、未明确点与易错点

### 7.1 D（站点）与 R（当前仓库）的差异

| 项目 | D 站点 | 当前 R（Sunrise-codes/Lazer nextgen） | 本轮建议 |
| --- | --- | --- | --- |
| `roles`、`resolveSource`、`resolveLyrics`（songs/source/lyrics 三职责） | 没有 | 当前 R 也没有；只有旧 R0（echodevlab，2026-12-05）在“插件职责：歌曲/音源/歌词”一节出现过 | **不实现、不宣称**；若要支持，先确认目标 Lazer 版本代码里实际有没有；不能拿旧 R0 当当前 v1。 |
| `host.http` `timeoutMs`（500–20000） | HTTP 节未列（站点只在 TCP/WS 的 timeoutMs 处提到超时） | 有（8 处） | R-only 扩展；Sulafat 可作为可选兼容接受，但不列为本轮必须；若实现须按 R 的 500–20000 与中止语义。 |
| 页面导航 `permissions.navigation` / `host.pages.page_push` | 未列（D `#compat` 表只列基础特性） | 有 | R-only；不列本轮。 |
| 调试/模块热重载（`host.dev.*`、`lua_dev_modules_v1`、`/debug`） | 没有（`#compat` 未列） | 有（`docs/lua-plugins.md` 前半） | 不列 v1 契约；只作参考。 |
| 一起听 `commands` 可选操作、服务端 `close_client`/`close` 等 | D 的 extras/connections 更简略 | R 更全 | R-only 补充；要支持时单独列。 |
| 超时后 Web 是否重建 VM | `#sandbox` 说 VM 重建；`#compat` 说 Web 不重建 | 同页面 | 文档自相矛盾；Sulafat 原生，按原生“重建 isolate/VM”理解并在实现里测试。 |
| 页面/描述定位 | v1 页面为唯一官方入口 | R 是仓库说明，可能更新更快 | 冲突时以 D 的 v1 契约为底线，R 只作“实现细节/候选新特性”，并把新增列为 R-only。 |

### 7.2 文档没有明说、不要过度推断的点

- **Lua 方言/版本**：D 通篇只说 Lua，没有写 Lua 5.3 / 5.4 / Luau。仓库 `pubspec.yaml` 的 `lua_dardo_plus`（Lua 5.3 VM）是**依赖事实**，不是 D 规定。Sulafat 当前 Luau 的语义差异要另测。
- manifest 未知字段、重复键、ZIP 加密/压缩方式、注释 JSON 等未规定。
- 没有写统一的内存上限（除 HTTP 响应体、存储 1 MiB、文件 4/16 MB、单表 100000 键、深度 48 等分散限制）。
- 没有写 `host.log` 的保留策略、日志文件位置；只说脱敏与截断。
- 没有写插件签名/证书/代码签名机制；不要宣称“官方签名验证”。
- 错误码除表中列出的以外，文档没有定义完整业务码集合；不要自造“全部支持”。
- 事件、timer 的精确投递顺序/背压/持久化文档没有展开；不要从“串行队列”推断出未写的保证。

### 7.3 容易误读的清单（复核用）

- `apiVersion` 缺失 = 0 → 拒绝；`schemaVersion` 不是 manifest 字段。
- `*.example.com` 包含 apex `example.com`，但不包含 `notexample.com`；`*.co.uk` 无效。
- 空数组/空表跨边界是 map；`{}` 不会清空清单的 `capabilities`；要缩小能力集返回非空数组。
- `describe.providers[].id` 是 `args.platform`；manifest `provider` 只是单平台回退。
- `player_events` 只认 manifest `capabilities`，不认 `describe.capabilities`。
- `70` 才触发降档；`429` 会停止其他远端音质尝试；`408` 是宿主调用超时；`403` 不是登录失效。
- `session` 的 `nil` 合法；`stream` 的 `nil` 无效负载，不等于 70。
- 未声明 `storage`：读静默 nil/空表、写抛错。
- `timer` tick 在同 id 回调在途时被丢弃，不排队；`player_event` 与播放请求共享串行队列。
- 队列快照不保存流 URL / headers；`host.http` 不自动跟随重定向。
- `permissions.media` 不在 Lazer manifest 权限表中；`describe.media` 的 `host` 还必须在 `permissions.network` 内。

---

## 8. 参考链接

- 官方文档（入口）：<https://lazer.naominet.dev/docs>
  - 包与清单：`#package`、`#manifest`
  - 运行时：`#entry`、`#lifecycle`、`#sandbox`、`#errors`、`#error-codes`
  - 平台：`#describe`、`#auth`、`#catalog`、`#playlists`、`#playback`、`#lyrics`、`#extras`、`#models`
  - host：`#http`、`#crypto`、`#utils`、`#storage`、`#files`、`#resources`、`#timer`、`#player`、`#data-access`、`#connections`
  - 界面：`#settings`、`#menu`、`#pages`、`#layout`、`#theme`、`#events`
  - 权限/发布/兼容：`#permissions`、`#grants`、`#market`、`#release`、`#examples`、`#compat`、`#faq`
- 文档站源文件：<https://github.com/chuxuehaocai/lazer-web/blob/main/docs/index.html>
- 文档站 README（说明 /docs 由本仓库构建）：<https://github.com/chuxuehaocai/lazer-web/blob/main/README.md>
- 当前 Lazer 运行时文档：<https://github.com/Sunrise-codes/Lazer/blob/nextgen/docs/lua-plugins.md>
- 旧仓库运行时文档（含已移除差异）：<https://github.com/echodevlab/Lazer/blob/nextgen/docs/lua-plugins.md>
- 当前 Lazer `pubspec.yaml`：<https://github.com/Sunrise-codes/Lazer/blob/nextgen/pubspec.yaml>
- `lua_dardo_plus` 包说明：<https://pub.dev/packages/lua_dardo_plus>
- Sulafat 现状（本地）：`lilt/crates/lilt-lua/src/lib.rs`、`lilt/crates/lilt-lua/Cargo.toml`、`lilt/lilt-protocol/src/lib.rs`、`lilt/lilt-backend/src/lib.rs`、`TODO.md`

---

*本文件只做参考核对；其中所有“Sulafat 应做/本轮边界”均为建议，未经验证，不构成实现完成声明。*
