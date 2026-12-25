# Lua 插件示例（Lazer v1 本地安全子集）

`lilt/crates/lilt-lua` 实现了 Lazer Lua API v1 的**本地核心 + 受限网络子集**：校验 `manifest.json`，
在受控 Luau 沙箱中加载 `entry` 指定的 Lua 文件，并通过 `call(operation, args)` 调用插件。
这不是完整 Lazer：当前没有 socket、WebSocket、定时器、播放器控制、界面或宿主文件系统能力。
Windows 上的 `host.http`（仅 HTTPS、manifest 白名单、公网 DNS 预检、禁重定向）与 AES/RSA 签名原语已实现，
真实网易云插件的接入与授权边界见 [`docs/PLUGINS-NETEASE.md`](../../docs/PLUGINS-NETEASE.md)。

示例 `sulafat-example` 是一个**不联网、不存盘**的 gateway：

- id：`example.sulafat.listing`
- 名称：Sulafat 示例插件 · v0.1.0
- provider：`sulafat_example`
- capabilities：`search`、`lyrics`
- permissions：`network: []`、`media: []`、`storage: false`
- `describe` 返回 `sulafat_example` 提供方；`search` 返回空的
  `songs/albums/artists/playlists`；`lyrics` 返回空表；其余操作抛出
  `unsupported operation: ...`。

## 安装示例插件

1. 启动一次 Sulafat，生成 `%LOCALAPPDATA%\Lilt\plugins`（或你通过 `LILT_DATA_DIR`
   指定的数据目录下的 `plugins`）。
2. 把本目录的 `sulafat-example` 文件夹复制进去。
3. 在「设置 → Lua 插件」打开开关，或点击「重新加载插件」。

插件目录必须包含根目录的 `manifest.json`。允许 `manifest.json`、根 `LICENSE`、`*.lua`
和 `.json/.md/.txt/.html/.css/.js/.svg` 文本资源；`__MACOSX/`、`.DS_Store`、`Thumbs.db`
会被忽略。限制为 256 个文件、单文件 2 MiB、总计 8 MiB、路径 200 字符，不允许符号链接。

## manifest.json（schema 1）

| 字段 | 说明 |
| --- | --- |
| `id` | `^[a-z][a-z0-9_.-]{2,79}$` |
| `name` / `version` | 非空显示名（≤100 字符）与基本语义化版本 |
| `apiVersion` | 必须显式写 `1` |
| `type` | `gateway`（默认）/ `theme` / `other`；本实现拒绝未知取值 |
| `provider` | gateway 必填，`^[a-z][a-z0-9_-]{1,39}$`，不能是 `local` |
| `entry` | 默认 `main.lua`；安全相对路径、以 `.lua` 结尾、不能上跳 |
| `description` / `author` | 可选文本，默认空 |
| `capabilities` | 能力名；比较时忽略大小写及 `-` / `_` |
| `auth` | 仅 `qr`、`sms`、`password`、`cookie`，可另有 `exportCookie` 标记 |
| `permissions` | `network`（≤32 条主机白名单）、`media`、`storage`、`filesystem`、`data`；默认全空/false |

`permissions.network` 每项是 `host[:port]` 或 `*.host[:port]`。`*.example.com` 同时允许
`example.com` 及其子域（标签边界），省略端口按 443 匹配；通配符必须落在可注册域名上
（`*.com`、`*.co.uk` 等会被拒绝）。旧版示例的 `network/media/storage` 字段仍然兼容。

## Lua 入口与可用 host

入口执行一次并 `return { call = function(operation, args) ... end }`；其它 `.lua` 文件
可通过 `require("模块名")` 加载（如 `lib/util.lua` → `require("lib.util")`），模块会缓存，
无返回值按 `true` 处理，缺失模块报 `unknown module: ...`。入口自身不能被 require。

已移除：`io`、`os`、`package`、`debug`、`dofile`、`loadfile`、`load`、`loadstring`、
`print`、`getfenv`、`setfenv`。宿主每次调用默认预算为 250000 指令（近似）与 40 秒墙钟，
超时会重建 VM（存储和日志保留）。

`host` 只提供本实现真实具备的本地能力：

| 能力 | 函数 |
| --- | --- |
| JSON / URL | `host.json_encode/decode`、`host.url_encode/decode` |
| 时间与随机 | `host.now`、`host.random_hex`、`host.sleep`（0–60000 ms） |
| 日志 | `host.log(level, message, data)`，内存 ring 最多 256 条 |
| 信息 | `host.info` / `host.plugin_info`、`host.permissions`（无数据授权实现） |
| 包内资源 | `host.resource` / `host.read_resource`、`host.resource_keys`（只读文本） |
| 存储 | `host.storage_get/set/keys/clear`，需 `permissions.storage: true`，总量 1 MiB |
| 加密 | `host.crypto`：md5、sha1、sha256、hmac、AES-128/192/256 CBC+ECB（PKCS7，hex/base64 密文）、rsa_modpow、base64、base64_decode、xor、zlib_deflate、zlib_inflate |
| Cookie 字符串 | `host.cookie_compact`、`host.cookie_field`、`host.cookie_merge` |
| 网络（仅 Windows） | `host.http({url,method,headers,body})`：WinHTTP HTTPS；仅 `permissions.network` 声明的 host[:port]；拒绝非公网 DNS 目标；关闭自动重定向；请求体 2 MiB / 响应体 8 MiB；过滤 Host/Content-Length/Transfer-Encoding/代理头等并拒绝 CRLF |

`host.crypto` 的 KRC 未实现，会抛出明确的 unsupported-operation 错误；
`host.add_setting`、socket、WebSocket、timer、player、UI、文件沙箱与 data-native 接口没有暴露。
插件通过 Lua 只能传 `nil`、布尔、数字、字符串、数组和字符串键表；函数、userdata、
NaN/Inf、循环表、超过 48 层或单表 100000 项的值会被拒绝。

`host.info().features` 是宿主真实实现的能力列表
（`crypto`、`resources`、`sleep`、`json`、`url`、`cookie`、`storage`，Windows 上另有 `http`），不是授权清单；
例如未声明 `permissions.storage` 的插件仍会看到 `storage` feature，但调用
`host.storage_set` / `storage_clear` 会抛 `Storage permission required`。

更完整的字段与签名见 [`lilt-lua`](../../lilt/crates/lilt-lua/src/lib.rs) 的公开文档。

补充：`host.url_encode` 保留非保留字符并输出大写 `%XX`（空格为 `%20`）；
`host.url_decode` 把 `+` 视作空格，非法百分号转义会抛出 Lua error。
