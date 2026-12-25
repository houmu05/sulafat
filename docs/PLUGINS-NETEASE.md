# 第一个真实插件：网易云音乐（Lazer Lua Gateway）

日期：2026-12-24 · 目标版本：`0.3.0-beta.3`

## 1. 来源与授权边界

本轮按用户提示，检查了本机 Lazer 已安装的插件缓存：

- 插件源码目录：`%APPDATA%\dev.naominet\lazer_nextgen\lua_plugins\lazer.netease\`
- 插件版本：`1.3.8`（manifest id `lazer.netease`，author `Lazer`，应用名 `网易云音乐`）
- 结构：`manifest.json`、`main.lua`、`ncm/{config,store,transport,models,account,catalog,discover,social}.lua`、`README.md`
- 本机另有 `%APPDATA%\dev.naominet\lazer_nextgen\lua_plugin_data\lazer.netease\`（Lazer 自己的 storage / UI settings）。**没有读取、复制或迁移其中的 Cookie、账号数据或设置**。

授权事实（[Lazer 插件市场清单](https://lazer.naominet.dev/plugin/plugins.json)，2026-12-24 查询）：
`lazer.netease` 的类型是 **closed-source**，`license: "Private"`。因此：

- **不把它的源码、ZIP 或克隆副本打进 Sulafat 仓库或测试版 ZIP**；
- 只提供本地安装脚本 [`scripts/install-lazer-netease.ps1`](../scripts/install-lazer-netease.ps1)，把你的 Lazer 已安装副本复制到 Sulafat 自己的插件目录；
- 脚本只复制允许的 Lua/JSON/Markdown/文本文件，跳过 `.network-enabled` 标记和所有 `lua_plugin_data` 凭据；
- 如后续要随包分发网易云插件，需要插件作者授权或另行实现合法的开源网关。

## 2. 本机安装

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-lazer-netease.ps1
```

脚本默认从 `%APPDATA%\dev.naominet\lazer_nextgen\lua_plugins\lazer.netease` 读取，默认写入
`%LOCALAPPDATA%\Lilt\plugins\lazer.netease`（或 `LILT_DATA_DIR` 指定的数据目录）。可用
`-Source` / `-DataDir` 覆盖。已有同名插件目录时会先保留备份，替换成功后清理备份。

随后启动 Sulafat →「设置 → 插件」打开 Lua 开关，插件列表应出现 **网易云音乐 v1.3.8**。
首次打开时插件 storage 为空，不会沿用 Lazer 的登录 Cookie。

## 3. 依赖的 host 能力与本轮补齐

阅读 `lazer.netease 1.3.8` 的 Lua 源码后，确认公开检索/歌词/取流最少需要：

| 能力 | 插件用法 | Sulafat 本轮实现 |
| --- | --- | --- |
| `host.http` | `ncm/transport.lua` 通过 POST 发 EAPI/WEAPI 请求，读取 `{status, headers, body}` 与 `set-cookie` | Windows WinHTTP HTTPS 传输；仅 `https://`；按 manifest `permissions.network` 匹配 host+port；DNS 预检拒绝非公网 IP；关闭自动重定向；响应体 8 MiB 上限；移除 Hop-by-hop/Host/Content-Length 等头；请求体 2 MiB 上限；单次 30s 接收超时 |
| `host.crypto("md5")` | EAPI 摘要、WEAPI 签名 | 已有 MD5 |
| `host.crypto("aes")` | WEAPI 双层 AES-CBC + base64；EAPI AES-ECB + 大写 hex | 新增 AES-128/192/256 CBC/ECB + PKCS7；加解密与 hex/base64 编码 |
| `host.crypto("rsa_modpow")` | WEAPI 的 `encSecKey`：输入反转、RSA 模幂、定宽 256 hex | 新增 `num-bigint` 模幂；支持 `input/text`、`inputEncoding`、`reverse`、`modulus`、`exponent`、`width` |
| `host.storage_get/set` | 持久化会话 Cookie | 已有每插件隔离 storage（本机数据目录 `plugin_data/lazer.netease/storage.json`，1 MiB） |
| `host.cookie_compact/field/merge` | 粘贴/轮换 Cookie | 已有；接收多行 `Set-Cookie` 并按名称合并 |
| `host.url_encode/json_encode/json_decode` | 表单编码、EAPI 载荷 | 已有 |
| `host.now/random_hex` | 请求 ID、WEAPI 随机密钥 | 已有（随机数来自系统 CSPRNG） |
| `host.add_setting` | 可选：注册“同步播放活动”开关 | **未实现**；插件用 `pcall` 处理，因此默认关闭且不上报活动 |

配套改动：

- `host.info().features` 在 Windows 上新增 `http`；
- `PluginRuntime::download_media` 是仅后端可用的受限下载入口（同一 HTTPS 策略，但允许更大的响应上限，供音频缓存用）；Lua 插件本身只能通过 `host.http` 发请求；
- 为适配该插件（其 README 写明宿主按 100k 指令预算运行），把 Luau 指令预算的单位从“每 interrupt 计 1000”改为“每 interrupt 计 1”：Luau 的 interrupt 在 CALL/RETURN/循环回边触发，一次覆盖多条真实 VM 指令，这是有意宽松的近似；总预算仍为 250,000 单位、墙钟 40 秒、内存 64 MiB，死循环仍会超时重建 VM。

## 4. 接入 Sulafat 的界面/播放路径

本轮新增（不改变“GUI 只读 Snapshot”的分层）：

- **搜索 → 网易云搜索** 按钮：`lilt search_online --query ...`；后端只把规范化后的歌曲元数据写入 `Snapshot.online_tracks`（标题、歌手、专辑、时长、来源）；不把流 URL、请求头或 Cookie 放进快照。
- 搜索分类新增 **网易云** tab；调用 `lilt search_online` 后自动切过去。无结果/失败时显示安全摘要（需要登录、限流、不可用、上游失败），不回显上游正文/凭据。
- 点击在线结果：`lilt play_online_track --id <id>` → 插件 `stream`（`low`，128 kbps 起步）→ 后端通过受限下载把音频缓存到 `<data>/streams/netease/` → 交给既有 Rust 音频引擎播放。队列只保存本地缓存文件路径，不保存签名 URL。
- 在线封面通过插件权限内的 `*.music.126.net` 缓存到 `<data>/covers/online_<id>.jpg`，再走既有专辑色板提取。
- 在线歌词：调用插件 `lyrics`，取候选数组中的 `lrc`，交给既有 `parse_lrc` 进入 9 行歌词窗口；文字来源标为“网易云音乐 · Lua 插件”。
- **设置 → 账户**：显示“已登录：<账号>”或“未登录/会话失效”；未登录时提供 `TextInput(kind: secure)` 输入 Cookie（提交后清空）、Cookie 登录、检查登录状态；已登录时提供退出登录。`online_login` 只把 Cookie 转发给插件自己的 `loginCookie` / 隔离 storage，后端不把它写入 Snapshot、Event 或日志。
- 关闭 Lua（`set_lua(false)`）或重新搜索本地词时清空 `online_tracks`，不会继续解析在线结果。

仍未接入：

- 仅接了 `loginCookie`、`session`、`logout` 的界面入口；`loginPassword/sendCaptcha/qr*`、账号详情、`exportCookie` 等登录流程与 UI 未接；没有用真实账号 Cookie 验证登录成功/失效流程；
- 歌单写入、收藏写入、评论、排行榜、首页推荐、播放上报/统计、一起听、电台等插件操作未接 UI；
- 没有自动播放鉴权/风控提示弹窗；失败只显示摘要；
- 封面为 jpg 缓存，未做 LRU/压缩；
- 远程歌曲不进入本地曲库索引，不参与本地搜索/持久歌单。

## 5. 实际验证（2026-12-24）

使用**本机已安装的 Lazer 1.3.8 插件副本**（只读源文件，不读 `lua_plugin_data`），在独立临时插件目录/临时数据目录中验证：

- 插件运行时 `describe`：返回 provider `netease` 与 14 项 capabilities，Lua 侧加载成功；
- 真实公开搜索 `周杰伦`（limit 5）：返回 6 首 song（首条《屋顶》/ 周杰伦 / 128 kbps 可用）、专辑 5、艺术家 6、歌单 5；
- 真实歌词：返回 1 个候选（LRC）；
- 真实取流：`stream(..., "low")` 返回 `audio/mpeg`、`suffix=mp3`，音频主机 `m801.music.126.net`（在清单 `*.music.126.net` 白名单内）；
- 测试入口：`lilt-lua/tests/live_netease.rs`（`#[ignore]`，需设 `LILT_NETEASE_PLUGIN` 指向本地副本）；未设置时普通测试不触网。

> 真实网络步骤在普通 DSH 沙箱中会因 Windows Schannel 无凭证而失败；把测试放在拥有正常网络权限的进程中并关闭沙箱限制后通过。发布成品在正常用户桌面运行时使用系统 WinHTTP/Schannel。
> 所有测试没有打印 Cookie、完整签名 URL 或请求头。

## 6. 安全边界

- 仅插件清单中声明的 `permissions.network` 主机可用，且必须是 HTTPS；
- URL 不允许用户名/密码，不允许反斜杠/控制字符，不接受 IPv6 字面量；
- 连接前解析全部 A/AAAA 记录并拒绝非公网 IP（防 SSRF/本机服务访问）；WinHTTP 仍按其正常 DNS 解析连接，评测环境未做自定义解析器固定的绕过测试；
- 禁止自动跟随重定向（3xx 原样返回），减小凭据转发面；
- 请求头过滤并拒绝 CRLF 注入；不转发代理授权头；响应头去重合并；响应大小限制；
- 插件端口/host 缺省规则遵循 manifest 验证器；
- 流 URL 只在单次后端调用栈内存在，不进入 Snapshot/事件/队列；缓存文件位于应用数据目录；
- 关闭 Lua 会卸载运行时（含插件 Cookie 内存态）、清空在线结果；磁盘上的插件 storage 仍保留，供下次启用。
