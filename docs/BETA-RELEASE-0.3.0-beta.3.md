# Sulafat / 天琴 0.3.0-beta.3 — Windows x64 原生测试版验证记录

> **2026-12-25 工作树状态**：本文件仍是 `0.3.0-beta.3` 的已发行验收记录，未改写为 beta.4，也没有重建发行包。之后的工作树新增浅色/深色主题、Lazer 风格设置页与圆角修复，并按用户接受的 ADR-001 完成 Phase 1 Backend 所有权核对（当前无 SQLite，该项移除）。见 [`ADR-001-DAEMON.md`](ADR-001-DAEMON.md)、[`TODO.md`](../TODO.md) 顶部；主题原生截图在 `artifacts/native-ui-theme-20261225/`。工作树还完成了正在播放页重构与底栏封面入口（模糊封面整页氛围、无卡片歌词、亮/暗与空状态、点击底栏封面进入），设计和验收见 [`UI-UX-PLAN.md`](UI-UX-PLAN.md) §8 与 `artifacts/native-now-playing-20261225/`，未重建发行包。工作树现已将项目原创代码与文档的许可证明确为 **GPL-3.0-or-later**（同日先定为 GPL-3.0-only，后经用户决定允许后续版本；根 `LICENSE`、Cargo workspace 的 7 个自有包及 README 已同步；第三方许可不变）；本次没有重建 ZIP，因此以下 beta.3 记录和既有发行包仍是许可声明更新前的产物。以下 beta.3 的“无浅色主题 / 固定深色”、旧正在播放页截图等表述仅属于该版本历史。

- 发行标签：`0.3.0-beta.3`
- 应用版本：`0.3.0`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64（开发机 Windows 11 x64）；原生 Bern/WinUI 3（XAML Islands）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 测试/打包日期：2026-12-24（Asia/Shanghai）
- 历史记录：[`0.3.0-beta.2`](BETA-RELEASE-0.3.0-beta.2.md)、[`0.3.0-beta.1`](BETA-RELEASE-0.3.0-beta.1.md)、[`0.2.0-beta.1`](BETA-RELEASE-0.2.0-beta.1.md)

> 本版在 beta.2（圆角按钮、播放模式图标）基础上，完成 Lazer 风格离线核心的**受限网络子集**与
> 第一个真实插件**网易云音乐（本机已安装的 Lazer 1.3.8 闭源插件）**的搜索、缓存播放、歌词与
> Cookie 登录入口；并追加 Lazer 参考的极简侧栏、分组设置行与竖向音量弹出条。
> 插件不在包内分发（授权为 Private）；需用 `tools/install-lazer-netease.ps1` 从本机 Lazer 导入。

## 1. 本版新增

| 区域 | 实现 | 边界/验证 |
| --- | --- | --- |
| `host.http` | Windows WinHTTP HTTPS 传输；仅 `https://`；按 manifest `network` 匹配 host+port；DNS 预检拒绝非公网 IP；关闭自动重定向；请求体 2 MiB / 响应体 8 MiB；头过滤与 CRLF 检查；单次 40s 预算 + 30s 接收超时 | WinHTTP 在受限 DSH 沙箱中可能因 Schannel 无凭证失败，正常桌面/网络权限下通过；跨主机多方案 DNS 缓存/固定解析器未做 |
| `host.crypto` | 新增 AES-128/192/256 CBC/ECB（PKCS7、hex/base64 密文编码）与 `rsa_modpow`（输入反转、定宽十六进制）；保留 MD5/SHA1/SHA256/HMAC/base64/xor/zlib | AES-CBC 的 RustCrypto 向量、NIST AES-ECB 向量、RSA 小向量测试通过 |
| 预算校准 | Luau interrupt 改为每回调计 1 单位（此前每回调 1000 过于严格，误伤真实插件）；仍为 250,000 单位 / 40s / 64 MiB，超时重建 VM | 真实网易云插件 `search` 不再误报 408；无限循环/墙钟/内存测试仍通过 |
| 网易云搜索 | 搜索页新增“网易云搜索”按钮和“网易云”结果 tab；后端经 `lazer.netease` 插件调用 `search`，只把歌曲标题/歌手/专辑/时长/来源写入 Snapshot | 实测插件返回 6 首《周杰伦》相关歌曲（首条《屋顶》）；快照不包含流 URL/请求头/Cookie |
| 网易云播放 | 点击在线结果 → `stream(low)` → 后端用同一 HTTPS 策略下载并缓存到 `<data>/streams/netease/` → 既有 Rust 音频引擎播放；封面缓存到 `<data>/covers/online_*.jpg` 并生成调色板 | 插件运行时真实取流 `audio/mpeg`/`mp3`（`m801.music.126.net`，白名单内）通过；完整界面点击链路见 §5 的待复核说明 |
| 网易云歌词 | 调用 `lyrics` 取候选 `lrc`，交给既有 `parse_lrc` 进入 9 行歌词窗口，来源标为“网易云音乐 · Lua 插件” | 真实歌词返回 1 个候选；通过 |
| 账户入口 | 设置新增“账户”页：显示登录状态；`TextInput(kind: secure)` 粘贴 Cookie；Cookie 登录、刷新状态、退出登录；`online_login` 只把 Cookie 传给插件自己的 storage，不进入快照/事件/日志 | 编译与 `bern check` 通过；没有输入真实账号 Cookie 实测（避免碰用户凭据）。QR/短信/密码/导出 Cookie 未接入 |
| 搜索状态与安全 | 关闭 Lua / 本地搜索 / 重新加载插件会清空在线结果；失败只显示“需要登录 / 限流 / 不可用 / 上游失败”摘要 | 在线曲目元数据进入 Snapshot；流 URL 不进入 Snapshot/事件/队列 |
| UI 参考落地 | 侧栏品牌只剩 `Sulafat` 字标（移除顶部图标与“天琴 · 本地音乐”副标题）；设置→音频改为分组设置行；底栏音量改为默认关闭的 `PopoverButton`：在页面同色的 240 DIP flyout 中只显示 64×144 的圆角音量卡（竖向滑条 + 百分比），点一下不再出现大灰色方块 | 原生截图 `artifacts/native-beta-icon-20261224/bar-volume-open.png`、`bar-volume-closed.png`；`bern check` 通过 |

## 2. 自动化与构建

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` | **60 通过**：lilt-lua 48（含新增 AES/RSA、HTTP 策略/运行时加密测试）、lilt-backend 4、lilt-core 2、lilt-audio 3、lilt-domain 3；另有 2 个需显式开启的 live 测试被忽略（HTTPS 权限 smoke 与网易云插件 test） |
| `lilt-lua` live 测试（`--ignored`，`LILT_NETEASE_PLUGIN` 指向本机插件副本） | 通过：`describe`、公开搜索“周杰伦”6 首（首条《屋顶》）、歌词 1 候选、`stream(low)` 返回 `audio/mpeg` / `mp3`，音频主机 `m801.music.126.net` 在白名单内；未打印 Cookie/完整 URL/请求头 |
| `bern check --target windows` | 通过：`Checked lilt for winui3-windows (19 components, 1 windows)` |
| `cargo fmt --all` | 通过 |
| 打包脚本 | 见 §4；Release 构建由脚本执行（`bern build --target windows --release`） |

## 3. 界面参考与截图

- Lazer 风格分组设置行与竖向音量 Popover 的改动见 [`UI-UX-PLAN.md`](UI-UX-PLAN.md) §7；插件安装与登录说明见 [`PLUGINS-NETEASE.md`](PLUGINS-NETEASE.md)。
- 本版真实原生截图（1850×1150，短 ASCII 路径实例，经生成 CLI 操作，随后杀掉了测试实例）：
  - `artifacts/native-beta-netease-20261224/search-netease.png`：网易云结果列表（q=周杰伦，21 行，含来源与时长）
  - `artifacts/native-beta-netease-20261224/now-playing-netease.png`：《屋顶》在线播放中、动态封面与插件歌词已显示
  - `artifacts/native-beta-netease-20261224/account-netease.png`：设置→账户（未登录时的遮罩 Cookie 输入框 + 登录/检查状态）
  - `artifacts/native-beta-netease-20261224/settings-audio-beta3.png`：分组设置行（音量 80%、播放模式、音频输出）
  - `artifacts/native-beta-icon-20261224/bar-volume-closed.png` / `bar-volume-open.png`：底栏音量默认关闭 / 点开后的 64×144 小卡
- 账号页不记录 Cookie 输入；不要用截图或日志检查剪贴板/输入框的凭据内容。

## 4. 打包与隔离冒烟

- 入口：`scripts/build-windows-beta.ps1`，默认版本 `0.3.0-beta.3`；包内含 `tools/install-lazer-netease.ps1` 与 [`docs/PLUGINS-NETEASE.md`](PLUGINS-NETEASE.md)，**不含闭源插件源码**。
- 实跑结果：**通过**。`cargo test`、`bern check`、`bern build --release`、打包组装、隔离冒烟、ZIP 与 `.sha256` 均成功。输出为 `artifacts/release/Sulafat-0.3.0-beta.3-windows-x64.zip`（解压目录 `Sulafat-0.3.0-beta.3-windows-x64/`）及同名 `.sha256`；最终 ZIP 的哈希以该 `.sha256` 文件与交付说明为准（文档在 ZIP 内，无法自包含最终 ZIP 哈希）。
- 隔离冒烟：`scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:02; paused=True; resumed=True; lua=已加载 · API v1; screenshot=129492 bytes`；覆盖 3 首 WAV 夹具扫描、`backend_revision>0`、播放进度、通过原生控件暂停/继续、切到随机模式（`Shuffle`/随机播放）再继续、Lua 启停与示例插件、截图。**不触网，不需要网易云账号**。
- 冒烟脚本从 stage 复制到短 ASCII 临时目录（如 `%TEMP%\Sulafat-smoke-…`）再启动，并用该副本的 `bin\lilt.exe`；这是对长路径 10013/CLI 找不到实例的修复，不改最终 ZIP 内容。
- 当前 `lilt.exe`：**12,635,136 字节**；SHA-256 `43bc6da3c51fd0b2724a25a270606bd507682589df1fe058c2cedcc8c269a9d1`（同 `BUILD-INFO.json`）。`builtAt` 为 2026-12-24T16:01:33Z；生成 CLI 未改动（1,235,968 字节）。
- 最终包冒烟截图：`artifacts/release/smoke-0.3.0-beta.3.png`（非网络夹具状态）。

## 5. 已知限制 / 未验证

- **没有把闭源插件打进包**：`lazer.netease` 在 Lazer 市场标记为 `closed-source` / `license: Private`。用户需运行安装脚本从本机 Lazer 副本导入；插件登录 Cookie 不会从 Lazer 迁移，需在 Sulafat 的“设置→账户”重新输入 Cookie。未登录仍可尝试公开搜索/播放，受版权/风控影响的歌曲会失败。
- **登录只接了 Cookie**：扫码、短信、密码登录、退出登录后的远端注销细节、导出 Cookie、账号头像/详情没有 UI。`host.add_setting` 未实现，所以插件的“同步播放活动”设置保持默认关闭，不会上报活动。
- **其它插件能力未接**：歌单增删/收藏写入/评论/排行榜/首页推荐/一起听/电台/播放统计仍未接界面；仅公开搜索、128 kbps 流缓存播放、歌词、Cookie 会话。
- **完整 GUI 联网链路已验证（短路径条件）**：把应用和生成 CLI 都复制到短 ASCII 临时路径后，实际完成 启用 Lua→加载 `lazer.netease 1.3.8`→`search-online 周杰伦`（21 首）→点第一首《屋顶》→下载 `5257138.mp3`（5,105,833 字节）→播放进度前进（1→6）、歌词与封面均为 true→截图。关键前提是**应用和 CLI 的路径都短**：工作区中文长路径下 CLI 会找不到控制 socket（10013/无实例）；只在用户机器桌面短路径运行时正常。打包脚本的 smoke 现在会先把 stage 复制到短路径再运行，规避此测试环境问题。
- 在线播放从头开始、只缓存 128 kbps 到数据目录、不校验缓存大小上限/LRU、不跨重启续播在线曲目；队列中在线曲目为本地缓存文件副本，不持久化。
- 真实网络测试只执行了公开搜索/歌词/取流；未做登录态真实账号回归、未覆盖所有网络失败/429/风控分支。
- 竖向音量 Popover 的首版实测确实被 Bern 0.7.1 WinUI flyout 的 240 DIP 最小宽度撑成大灰方块；已改为页面同色 presenter + 64×144 圆角小卡并实测。后续若升级 Bern 或改页面背景色，需要重新验证该适配。
- 10013/控制通道问题与路径长度有关：长中文路径/过长 TEMP 下 Bern UDS 可能创建失败或 CLI 无法发现。建议将便携包放在短 ASCII 路径（如 `C:\Users\<you>\Downloads\Sulafat-...`），并保持 `TEMP` 短。
