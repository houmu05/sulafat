# Lua 插件示例（测试版）

`lilt/crates/lilt-lua` 提供一个本地、无副作用的 Luau 运行时：校验 `manifest.json`，
加载 `entry` 指定的 Lua 文件，并调用 `call(operation, args)`。
本测试版的原生应用**只**把插件用于「设置 → Lua 插件」中的启用开关、清单展示与
`describe` 调用；插件不会提供搜索、歌词、流媒体或任何音源（`search`/`resolve` 的结果
尚未接入引擎）。

## 安装示例插件

1. 启动一次 Sulafat，生成 `%LOCALAPPDATA%\Lilt\plugins`（或你通过 `LILT_DATA_DIR`
   指定的数据目录下的 `plugins`）。
2. 把本目录的 `sulafat-example` 文件夹复制进去。
3. 在「设置 → Lua 插件」打开开关，或点击「重新加载插件」。

应看到：
- 名称：Sulafat 示例插件 · v0.1.0
- 状态：已加载 · API v1
- id：`example.sulafat.listing`
- 权限：未声明额外权限
- 描述：Sulafat 示例插件：验证 Luau 运行时与插件列表（不提供音源） · 提供方 1 个

## manifest.json 字段

| 字段 | 说明 |
| --- | --- |
| `id` | 点分隔的 ASCII 段；用于清单与错误标识 |
| `name` / `version` | 非空显示名与版本 |
| `apiVersion` | 必须为 `1` |
| `entry` | 相对插件目录的 `.lua` 文件，不能含 `..` 或反斜杠 |
| `permissions` | `network` / `media` 为主机白名单，`storage` 为布尔；仅展示，测试版不发放这些能力 |

插件运行时只会得到 `host.log`、`host.json_decode`、`host.json_encode`；不会暴露
文件系统或网络 API。权限规则（主机白名单、SSRF 防护、跨域剥离头）保留在
[`lilt-lua`](../../lilt/crates/lilt-lua/src/lib.rs) 中，供后续接入在线能力时使用。
