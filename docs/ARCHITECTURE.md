# 架构纠正：回到 Rust + Bern 原生主线

日期：2026-12-24 · 状态：**已接受（用户明确纠正）**

> 当日续作：旧 Node + Edge/Chrome 预览曾整体移入 `legacy-desktop/`（该目录已于 2026-12-27 移除）；正式主线 `lilt/`
> 交付 Windows x64 原生测试版 0.3.0-beta.3（Sulafat 深色界面、本地曲库/封面/歌词/播放、
> 共享 Rust 后端、Lazer 风格 Lua 核心 + 受限 HTTPS、网易云网关的搜索/缓存播放/歌词/Cookie 登录入口、
> 圆角按钮与真实状态播放图标）。当前版本与实测记录以 `AGENTS.md` 与 `docs/BETA-RELEASE.md` 为准，界面规划见
> `docs/UI-UX-PLAN.md`，插件边界见 `docs/PLUGINS-NETEASE.md`；历史记录归档在 `docs/BETA-RELEASE-0.3.0-beta.1.md` 等。

## 1. 原始约束与这次偏离

Sulafat / 天琴 选择 **Rust + Bern** 的初心是：

- Rust 在编译期消除裸内存错误，无 GC 停顿，资源开销可预测，保护并发数据竞争；
- Bern 把一套 Rust `ui!` / protocol 写成各平台原生控件（WinUI 3 / SwiftUI / Compose / GTK 4），
  应用是原生单二进制，不携带浏览器、JS 运行时或 Node；
- 界面、引擎、自动生成的命令行共享同一份协议定义，AI 操作的是真实原生控件，
  而不是另一套自定义的 DOM 控件表；
- 足够轻：小包体、低空闲内存、跨平台共享引擎。

阶段 2 的实现把“快速做出接近参考图的界面”放在了这些约束之上，未经用户批准切换到
**Node.js 服务 + Edge/Chrome 应用窗口 + HTML/CSS/JS**。这不是合理的架构演进：
它增加两套运行时（Node + Chromium）、大量进程与 GC 内存开销、启动和分发依赖，
也丢掉了单一协议和 Bern 原生控件桥。即使页面原型看起来更完整，它也不满足产品初心。
一次看起来好看的预览不能抵消架构偏离。

## 2. 实测与不夸大的部分

已有、可核对的数据：

- 旧 Rust / Bern 原型单可执行文件 `lilt/target/bern/windows/Lilt/lilt.exe` 为 **约 7.2 MiB**；
- 此前 README 记录的空 Bern XAML Islands 应用空闲内存约 **77.3 MiB Working Set**，
  该数字是旧的原生空壳测量，不是当前功能完整 UI 的数字；
- 被冻结的预览源码 + `node_modules` + 字体约 **2.3 MiB**，但这不包含
  Node.js 与 Edge/Chromium 的安装和进程内存，因此不能代表实际“包体”；
- 本轮最后尝试读取 Node 服务内存时端口已不可达，**没有测到** Node+Chromium
  组合的完整 RSS / 包体。恢复工作时必须先测基线，不能引用印象数字。

## 3. 主线和旁路

| 部分 | 地位 |
| --- | --- |
| `lilt/`（Rust workspace、Bern 0.7.1、lilt-protocol / core / ui / domain / audio / lua） | **唯一正式主线**，后续功能在这里实现 |
| `legacy-desktop/`（原 `desktop/`：Node 服务 + 静态 HTML/CSS/JS + Edge/Chrome 壳及其脚本、许可、演示数据） | **冻结的旁路试验**，曾整体隔离到独立目录；已于 2026-12-27 移除出工作区（需要时从 git 历史查阅），不再加功能、不再作为交付 |
| 浏览器截图与 JS 原型 | 设计/交互参考，不是原生实现的验收证据 |
| `docs/API.md` 和 JS 里的对象/CLI 形状 | 可参考其对象字段与“引擎命令 + 控件命令”思路；正式接口以 Bern protocol 生成的为准 |

禁止的替代方案：Electron、Tauri/WebView2、PWA、Node 本地服务、HTML 前端壳；
也不以“只是预览”为理由继续维护它们。

## 4. 回迁 Rust + Bern 的顺序

1. **冻结与声明**：停止旧桌面壳新功能并迁入 `legacy-desktop/`；README/TODO 已加纠正说明；工作区规则写入
   长期记忆：Sulafat 坚持 Rust+Bern 原生单二进制，禁用 Node/Chromium/WebView 壳。
2. **先立预算再写代码**：记录 Windows 原生构建的 exe/发布包体、冷启动、空闲 10 分钟、
   扫描 16 首及全库、连续播放/切页后的 Working Set 与 Private Bytes；设明确上限，
   超预算先复盘，不静默放宽（沿用 README 旧约定，旧空壳 90 MiB 只是参照基线）。
3. **把功能落回 Rust 引擎**：在 `lilt-core` / `lilt-domain` / `lilt-audio` 中实现
   本地扫描（lofty 已在旧 core 使用）、LRC 解析与同步、保守音源匹配、封面/歌词缓存、
   统一搜索、队列/歌单/设置持久化。可复用 JS 原型已经验证的评分规则、LRC 解析与
   对象字段，但代码必须是 Rust。
4. **原生界面**：用 Bern `ui!` 重建页面（首页、搜索、曲库、专辑、艺术家、歌单、
   正在播放、队列、设置分类与子页）。先用小探针确认 Bern 0.7.1 对图片/封面、
   色彩样式、列表窗口等能力的实际限制；缺的能力在 Bern 原生控件内解决或给 Bern
   上游补，不换 WebView/自绘引擎。视觉目标服从“原生 + 轻量”。
5. **AI 命令行**：以 Bern protocol 的 command catalog 为准，参考 Enji 的
   engine + UI 会话命令形状；检查固定 Bern 0.7.1 是否生成所需命令/控件清单，
   必要时仅在 Rust + Bern 体系内评估升级版本，不另建 DOM 控件注册表。
6. **验证与文档**：没有原生构建、UIA/真实控件操作、包体/RSS 实测，不写完成。
   JS 原型的旧验证只归入“旁路参考”，不混入原生完成度。

## 5. 可以带入 Rust 主线的参考资产

- 搜索音源匹配的保守评分与拒绝翻唱/钢琴版的规则；
- LRC 多时间戳、翻译合并、逐字标签清理与二分定位的测试用例；
- 封面/歌词缓存目录与 Track / Album / Artist / Playlist / Queue / Settings 对象字段；
- 页面信息架构、字体与交互参考、四张最终截图（`artifacts/desktop/`）；
- 对 Enji 0.7.4 CLI 与 Lazer Lua 文档的核对结果。

这些只作参考；最终以 Rust + Bern 原生实现的数据与实测结果为准。

## 6. 2026-12-24 续作：共享 Backend 与 Snapshot / Event

本节记录本轮实际改动；`lilt/` 仍是唯一主线，没有重新引入 Node、Chromium 或 WebView。
Lazer 的取证与支持边界见 [`LAZER-LUA-REFERENCE.md`](LAZER-LUA-REFERENCE.md)。

### 6.1 分层与调用方向

```text
原生 GUI (lilt-ui / Bern XAML Islands)       生成的 CLI (bin/lilt.exe + IPC)
                    \                                   /
                     Bern protocol commands / snapshots
                                  |
                        lilt-core::LiltEngine
                  （薄适配层：缓存 Snapshot、记录事件）
                                  |
                         lilt-backend::Backend
                  （唯一权威状态：曲库、队列、播放、歌单、Lua）
```

- **共享库**：`lilt-backend` 是普通 Rust library，持有扫描索引、队列、播放进度、收藏/歌单持久化、插件运行时等全部可变状态；前端不直接改这些字段。
- **命令入口**：GUI 控件和 CLI 都发 Bern protocol 命令。`lilt-core` 不再实现业务逻辑，只把命令转发给 `lilt_backend::Backend`，它自己只持有一份只读视图缓存。
- **GUI 看到的是快照**：协议的状态类型改名为 `Snapshot`（`#[state]`），包含 `backend_revision: i64`。`lilt::Engine::state()` 返回适配层缓存的不可变快照；原生视图只渲染它，不接触 backend 内部可变引用。
- **变化通知**：后端每次发布新快照会自增修订号；适配层在每条命令后以及 `wake` 排空后台扫描/音频结果后拉取新快照，并发出 `BackendEvent::SnapshotPublished { revision }`。进程内调用方可以 `drain_events()`；原生 GUI 仍由 Bern 的 waker → 最新快照发布链路刷新。事件只带修订号，不携带可变状态或凭据。
- **两个 revision 不要混淆**：CLI `state` 外层 `revision` 是 Bern 自身的快照发布计数；`values.backend_revision` 是 `lilt-backend` 的权威修订号。事件里的 `revision` 与后者同源。首次 `wake` 会初始化持久化、音频 worker 与扫描计划，因此初始 `backend_revision` 可比 Bern 外层高一位。

### 6.2 为什么没有直接共享 `&mut State`

把 UI 结构直接塞给渲染层会让 GUI 与业务字段双向耦合；把所有状态塞进协议消息也不等于后端权威。
当前取舍是让 backend 拥有数据、协议快照只负责显示；CLI 与 GUI 复用同一后端实现，同时保留
Bern 的原生控件与现有 IPC 能力。没有为了“分离”另起 HTTP 服务或浏览器壳。

### 6.3 已做 / 未做（避免过度表述）

| 项 | 状态 |
| --- | --- |
| `lilt-backend` 持有权威状态，`lilt-core` 只适配 | **已做**：`cargo test` 中 adapter 的初始快照/`BackendEvent` 修订测试 + backend 快照修订测试通过；原生 app 经 CLI 实测 revision 递增 |
| GUI 仅读 `Snapshot` | **已做**：协议状态为 `#[state] Snapshot`；XAML 原生界面绑定该快照并通过 `bern check/build` 实测启动 |
| Event 接收变化 | **已做（进程内）**：适配层维护有界事件日志并暴露 `events/drain_events`；原生 GUI 的刷新由 Bern waker 触发，尚未把 `BackendEvent` 单独做成可订阅的网络事件流 |
| 前后端物理分离 | **未做**：GUI/后端仍是同一原生进程；CLI 通过 Bern IPC 驱动同一后端。不是独立 HTTP/WebSocket 服务 |
| 所有派生视图从 backend 拉取 | **部分**：权威状态已迁入 `lilt-backend`，但 Bern 的 `state()` 需要稳定引用，所以适配层缓存最近一次完整 `Snapshot`，不是在每次字段读取时临时拼装 |
| Lua 运行时在 backend | **已做**：`lilt-backend` 持有 `PluginRuntime` 列表，开关/重载/关闭清空；项目目录校验、预算、VM 重建、storage 已接入 |
| Lua 搜索/歌词/流接入 UI 与队列 | **未做**：`lilt-lua` 的 provider call 契约和 helper 已实现并单测，但 GUI 当前只显示加载与 `describe`；在线源与队列接入仍是后续任务 |

### 6.4 Lua 边界

参考实现是 **Lazer Lua API v1 的本地离线核心子集**，不是完整兼容实现：

- 运行时是 `mlua` 的 Luau，而 Lazer 当前用 `lua_dardo_plus`（Lua 5.3）；语言语义可能不同，不能宣称可直接运行市场的完整 Lazer 插件。
- 已做：清单 schema 1 风格校验、目录包校验/限额、`call` 契约、沙箱移除危险全局、包内 `require`、默认 250,000 指令（按 1,000/中断近似计费）与 40s 墙钟、超时后重建 VM、JSON/Lua 数据边界、离线 host 与 per-plugin storage。
- 未做：ZIP 安装器、真实 HTTP/socket/WebSocket、文件沙箱、timer/player/UI/data 授权、AES/RSA/KRC、写入类 provider 操作、GUI/CLI 的 provider 调用入口。
- `host.http` 是明确报错的占位，运行时任何路径都不会发起网络请求；`permissions.network`、`allows_host` 与 `is_public_ip` 暂只是为未来网络传输准备并测试过的策略函数。

验证证据：`cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` 共 **53 通过**；`bern check --target windows` 与 `bern build --target windows --release` 通过；短 ASCII `TEMP` 下原生 app + CLI 实测插件开关、示例网关加载、临时 storage 插件写入 `plugin_data/<id>/storage.json` 与关闭清空。
