# 网易云音乐 Lua 网关（`sulafat.netease`）

日期：2026-12-27 · 插件版本：`0.2.1`

## 1. 仓库与授权边界

- Sulafat 的 Lua 插件**不随应用本体分发**。网易云网关位于独立的 Lua 插件仓库 [houmu05/sulafat-plugins](https://github.com/houmu05/sulafat-plugins)（本机工作区路径 `../sulafat-plugins`，结构 `plugins/sulafat.netease/`），Sulafat 仓库只保留加载器、插件设置页与示例插件。
- `sulafat.netease` 是 clean-room 实现：按公开参考（[SPlayer-Dev/ncm-api-rs](https://github.com/SPlayer-Dev/ncm-api-rs) 等）实现网易云公开 `eapi` / `weapi` / `web` 加密封装与端点（AES-CBC/ECB、textbook RSA、md5 digest、设备 Cookie 仅注入 eapi 请求）。**不包含 `lazer.netease` 闭源代码**，也未读取、复制或迁移 Lazer 的 `lua_plugin_data`（Cookie/账号/设置）。
- 闭源插件 `lazer.netease`（Lazer 插件市场标注 `closed-source` / `license: Private`，本机版本 `1.3.8`）**不属于本项目，不得复制进本仓库、插件仓库或发行 ZIP**。Sulafat 不提供该插件的导入脚本、安装入口或回退选择，只使用用户自行安装的 clean-room `sulafat.netease`。

## 2. 安装

Sulafat 不再内嵌或自动安装任何网易云插件。安装步骤：

1. 把插件仓库中的 `plugins/sulafat.netease` 整个文件夹复制到 `<data>/plugins/sulafat.netease`（Windows 默认 `%LOCALAPPDATA%\Lilt\plugins`，或 `LILT_DATA_DIR` 指定目录）。
2. 启动 Sulafat →「设置 → Lua 插件」打开 **Lua 总开关**，点「重新加载插件」。
3. 在「插件管理」列表中打开 `sulafat.netease` 的单独启用开关。

插件仓库结构：

```text
sulafat-plugins/
├─ README.md / AGENTS.md / LICENSE
└─ plugins/sulafat.netease/
   ├─ manifest.json        v0.2.1；4 个网络白名单主机；capabilities/auth/qualities
   ├─ entry.lua            Lazer Lua API v1 操作表 + 错误映射 + describe
   └─ ncm/
      ├─ config.lua        主机、加密常量、UA、客户端档案、音质阶梯与 caps
      ├─ store.lua         隔离 storage：Cookie（迁移旧键 cookie）、device_id、reset 监听
      ├─ model.lua         NetEase JSON → 播放器模型映射、membership 判定、URL 规范化
      ├─ wire.lua          web/weapi/eapi 构建、加密、Set-Cookie 合并与错误抛出
      ├─ account.lua       session/loginCookie/loginPassword/loginCaptcha/qr*/logout/exportCookie
      ├─ catalog.lua       搜索/歌曲/专辑/艺术家/歌单读写/收藏/歌词/音质取流/上报
      ├─ discover.lua      首页聚合、排行榜、电台
      └─ social.lua        评论、点赞、一起听、播放活动
```

`manifest.json` 的 `permissions.network`：`music.163.com`、`interface.music.163.com`、`clientlog.music.163.com`、`*.music.126.net`；`storage: true`；无 media/filesystem/data 权限。

## 3. 操作与协议要点

- `describe()` 返回 media 规则、provider `{id:"netease", name:"网易云音乐", auth:[qr,sms,password,cookie], capabilities, loginHint, cookieHint, forgotPasswordUrl, qualities}`。capabilities 共 15 项：`search,browseAlbums,playlists,editPlaylists,favorites,favoriteState,lyrics,scrobble,recommendations,savedAlbums,comments,listenTogether,radio,charts,homeFeed`。
- 操作表同时接受 camelCase 与 snake_case 别名（账户、目录、歌单读写、收藏、歌词、推荐、首页、排行、电台、评论、一起听、上报等）。`favoriteState(id)`（Sulafat 扩展）返回该曲当前是否已喜欢；`setFavorite` 先校验服务端喜欢状态，状态一致时不发 `/api/song/like`，避免重复 `like=true` 刷新“最近喜欢”排序。
- 传输：
  - `web`：表单 POST（QR 登录使用）。
  - `weapi`：JSON + `csrf_token` + `e_r=false` → AES-128-CBC(base64) 双层 → RSA 模幂 `encSecKey`（256 hex）→ 表单 `params`/`encSecKey`；`Cookie` 只发送用户存储的 Cookie。
  - `eapi`：带 `header`、`e_r=false`，md5 digest 封套 → AES-128-ECB 大写 hex；Cookie 在存储 Cookie 基础上补齐设备 Cookie（登录路径不注入 `NMTID`）；响应支持明文 JSON 或 AES-ECB hex 解密回退。
- 每个响应合并 `Set-Cookie`；网关错误抛出 `Gateway code N [HTTP S]`，`entry.lua` 映射为 `{ error = { code?, httpStatus?, reason } }`：鉴权类 `40/41/44/301/302/401/403` 或 HTTP 401 → `code=40, httpStatus=401`；`-460/406/429` 或 HTTP 429 → `httpStatus=429`；非网关 Lua 错误继续抛出，未知操作抛 `unsupported operation: ...`。
- 账户：`session` 无 Cookie 返回 `null`；`loginCookie` 校验失败恢复上一 Cookie 并返回 40/401；`loginPassword` 手机号走 `/api/w/login/cellphone`、邮箱走 `/api/w/login`（密码 md5）；`qrKey/qrUrl/qrCheck` 走 web 登录码接口（允许 800/801/802/803/8821，803 重置 store）；`logout` 无 Cookie 不发网络请求并清空本地 Cookie。

## 4. 音质选择与会员封顶

`describe().providers[0].qualities`：

```json
{
  "levels": ["standard", "higher", "exhigh", "lossless", "hires"],
  "labels": { "standard": "...", "higher": "...", "exhigh": "...", "lossless": "...", "hires": "..." },
  "default": "exhigh",
  "caps": { "free": "higher", "vip": "lossless", "svip": "hires" }
}
```

- 别名归一化：`low/128` → `standard`；`medium/192` → `higher`；`high/320` → `exhigh`；`flac/lossless/999` → `lossless`；`hires/hi-res/sky` → `hires`；缺省用 `exhigh`。
- 会员判定（`model.membership(profile)` + `model.membership_info(vip.data)`）：`/api/w/nuser/account/get` 的 `profile` 不带 `vipRights`，先按 `vipType == 11/110`（黑胶 VIP）→ `vip`、或 `vipRights.redplus(vipCode=300)` → `svip` 兜底；随后 `account.fetch_user` 调用参考 `ncm-api-rs` 的 `vip_info_v2`（`/api/music-vip-membership/client/vip/info`），按 `expireTime > now` 的有效权益判定：`redplus`（`vipCode=300`）有效 → `svip`，`associator`/`musicPackage` 有效 → `vip`，全部过期 → `free`；请求失败时回退 `vipType` 判定。结果缓存 5 分钟，失败时可回退旧缓存。
- `stream(id, quality)`：把请求音质封顶到 `caps[membership]`，然后在阶梯上从目标向下逐级调用 `/api/song/enhance/player/url/v1`（`{ids:"[id]", level, encodeType:"flac"}`）；跳过无播放地址的结果；`freeTrialInfo` 试用片段直接按不可用处理（错误码 70）；HTTP 链接升级为 HTTPS；成功返回 `url/suffix/transcoded/headers({Referer})/contentType/bitRate/size/quality/membership`。
- 应用侧：`Snapshot.online_quality` / `set_online_quality` / `Persist.online_quality` 默认 `Exhigh`；设置→音频 `online_quality_picker` 可选五档；`play_online_track` 传入所选音质，缓存音频到 `<data>/streams/netease/<id>.<suffix>`（上限 48 MiB），并用实际返回的 `quality` 显示“标准 128 kbps / 较高 192 kbps / 极高 320 kbps / 无损 FLAC / Hi-Res”文案。

## 5. 界面/播放接入（backend）

- 搜索 → 网易云搜索：`lilt search_online --query ...`，只把规范化歌曲元数据写入 `Snapshot.online_tracks`；失败显示安全摘要（需要登录、限流、不可用、上游失败）。
- 点在线结果：`play_online_track` → 插件 `stream(id, quality)` → 受限下载缓存 → Rust 音频引擎；队列仅保存本地缓存路径，签名 URL/请求头/Cookie 不进入 Snapshot/事件/队列。
- 在线封面：`coverUrl` → `<data>/covers/online_<id>.jpg` → 既有色板提取；在线歌词：候选 `lrc` → `parse_lrc`，来源“网易云音乐 · Lua 插件”。
- 设置→账户：Cookie 登录（`TextInput(kind: secure)`，提交后清空）、检查会话、退出登录；`online_login` 只把 Cookie 转发给插件 `loginCookie` / 隔离 storage。插件内的扫码、短信、密码登录与导出 Cookie **已实现但未接界面**。
- 设置→Lua 插件：总开关、每插件单独启用开关（`Persist.disabled_plugins`，禁用不加载 VM）、插件目录/重载与 Lua 控制台。关闭 Lua、重新加载插件或切回本地搜索会清空在线结果；关闭 Lua 卸载运行时（含 Cookie 内存态）并清空在线结果，磁盘 storage 保留。
- 首次网络访问授权：`Persist.plugin_network_grants` 按插件保存选择；首次扫描到声明网络且无记录的插件时，运行时先以空白名单加载并弹出 `plugin_consent_modal`（插件名/meta、白名单域名列表、允许网络访问开关、本地存储说明、关闭按钮）。允许后重扫恢复 manifest 白名单（仍按精确 host+port 强制）；拒绝则插件持续离线，任何 `host.http`/`download_media` 请求被拒绝。
- 重新授权入口：插件卡片在声明网络时显示网络权限按钮——已允许显示“网络权限”（`plugin_network_btn_manage`），未授权/被拒绝显示“未授权 + 重新授权”（`plugin_network_btn_regrant`），调用 `open_plugin_consent(id)` 重新弹出授权框并以已保存选择初始化开关。

## 6. 实测与未验证边界（2026-12-25）

已验证：

- Sulafat 离线：`cargo fmt --all`；`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` → **70 passed / 2 ignored**（lua 50、backend 12、core 2、audio 3、domain 3；1 个离线 ignored + 1 个 live ignored）；`bern check --target windows` 与 `--target android` 均 **24 components / 1 window**；`cargo check --locked --offline -p lilt-ui` 通过。
- 插件已移出 Sulafat 仓库，应用不再内嵌或自动安装；`lilt-lua` 中依赖仓库内插件路径的测试已移除，保留 `LILT_NETEASE_PLUGIN` 指向外部插件目录的 live smoke。
- Live（`LILT_NETEASE_PLUGIN=<插件目录> cargo test --locked --offline -p lilt-lua --test live_netease -- --ignored --nocapture`，本次指向 `sulafat-plugins/plugins/sulafat.netease`）→ 1 passed：公开搜索“周杰伦”5 首（首条《屋顶》id `5257138`）、歌词 1 候选、`stream` 返回 HTTPS `m701.music.126.net`、`audio/mpeg`/`mp3`。
- 同一份插件文件在移出前的 smoke 中还验证过：无效 Cookie `loginCookie` 经 weapi 返回错误 40；匿名 `session` 为 null；web `qrKey/qrUrl/qrCheck` 返回 key、URL 与状态 800/801/802；匿名账号音质封顶 `low→standard`、`high/lossless/hires→higher`（`mp3`、`membership=free`）；以及描述中的模型/membership/caps 离线单测。本次移除插件后这些专用测试不留在 Sulafat 仓库。
- 测试输出未打印 Cookie、完整签名 URL 或请求头。

未验证 / 未接入：

- **VIP/SVIP 界面内真实音质提升未完整复测**：2026-12-27 已用本机真实 VIP 账号（`vipType=110`）修正判定并联网探针验证 `stream(lossless)` 返回 FLAC（`bitRate=1774392`），但未在应用播放页/下载按钮上重新点击并复查文件属性。
- 专辑、艺术家、歌单读写、收藏同步、推荐/首页、排行榜、电台、评论/点赞、一起听、播放上报等操作**未做真实联网联调**；`loginPassword`/`loginCaptcha`/`sendCaptcha` 未实测。
- 音质 Picker 只通过编译校验（`bern check` 两目标、`cargo check -p lilt-ui`），未做 Windows 原生点击/截图验收；默认 `exhigh` 在未登录时会被网关降到 `higher`。
- 未重建发行包；插件仓库已推送至 <https://github.com/houmu05/sulafat-plugins>。

## 7. 安全边界

- 仅清单声明的 `permissions.network` 主机可用且必须 HTTPS；DNS 预检拒绝非公网 IP；禁用自动重定向；请求体 2 MiB / 响应体 8 MiB 上限；过滤危险头并拒绝 CRLF 注入（实现见 AGENTS.md §3.3）。
- 流 URL 仅存在于单次后端调用栈；下载由后端 `download_media` 完成（同一 HTTPS 白名单策略，音频上限 48 MiB）；队列/Snapshot 不保存签名 URL、请求头或 Cookie。
- Cookie 仅保存在插件隔离 storage（`plugin_data/sulafat.netease/storage.json`），不进入 Snapshot、事件、日志或测试输出。
- 本仓库与插件仓库不包含 `lazer.netease` 源码，也不提供其导入/安装脚本。

## 8. 使用声明

本插件仓库是非官方第三方项目，与网易云音乐（NetEase Cloud Music）及其他在线音乐平台无隶属、合作、授权或官方支持关系。

本项目涉及的 Web 接口并非官方公开稳定 API，可能随时变更、失效或受到访问限制。本项目仅用于个人学习、研究与技术交流。使用者应自行遵守适用法律法规、平台服务条款与账号权限要求，并对自己的使用行为负责。

本插件仅用于扩展本地音乐播放器的本地功能，不提供、不托管、不分发任何音乐内容，不内置任何在线音乐平台账号、私有接口或音源。插件由作者独立开发，非播放器项目官方背书；插件行为及使用后果由插件作者与使用者自行承担。

请勿将本项目用于绕过访问控制、未经授权获取数据、侵犯隐私或其他合法权益、绕过会员/DRM/付费墙、登录或同步在线平台账号、大规模高频请求、干扰平台正常服务或实质替代官方音乐客户端等用途。请尊重版权，仅用于管理您合法持有的本地音乐文件。
