# Sulafat / 天琴 0.3.0-beta.1 — Windows x64 原生测试版验证记录

- 发行标签：`0.3.0-beta.1`
- 应用版本：`0.3.0`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows 11 x64；原生 Bern/WinUI 3（XAML Islands）界面
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 测试/打包日期：2026-12-24（Asia/Shanghai）
- 上一份 `0.2.0-beta.1` 的验证记录归档在 [BETA-RELEASE-0.2.0-beta.1.md](BETA-RELEASE-0.2.0-beta.1.md)

> 本轮是原生测试版更新，不是正式稳定版。它新增共享 Rust 后端、Snapshot / Event
> 边界和 Lazer 风格离线 Lua 运行时子集。在线音源、ZIP 安装和 provider 结果接入仍明确
> 未做；详情见下文与 [LAZER-LUA-REFERENCE.md](LAZER-LUA-REFERENCE.md) §6.4。

## 1. 本轮变更

| 区域 | 已实现 | 关键边界 |
| --- | --- | --- |
| 共享后端 | 新增 `lilt-backend` 纯 Rust 库，持有扫描/标签/封面/歌词、队列、播放、收藏、歌单、持久化与 Lua 运行时；`lilt-core` 只做 Bern 协议适配 | GUI 与生成的 CLI 仍通过同一套 Bern 协议命令调用；没有新 HTTP 服务 |
| Snapshot / Event | 协议状态改名为 `#[state] Snapshot` 并带 `backend_revision`；适配层在命令和 `wake` 后拉取新快照并产生 `BackendEvent::SnapshotPublished { revision }` | 事件日志目前为进程内有界队列；GUI 刷新仍由 Bern waker 触发，不是独立网络事件流 |
| 原生 GUI | 保留旧版全部本地页面/播放/队列/歌单/动态专辑色；设置→Lua 插件更新说明与状态 | 未重做整体视觉；本轮截图见下 |
| Lua 清单/目录包 | 支持 Lazer v1 风格 manifest 字段：id/name/version/apiVersion/type/provider/entry/description/author/capabilities/auth/permissions；校验目录包路径、文件类型、限额、软链接与 entry | **只支持已解压目录**，没有 ZIP 安装器/自动提升顶层目录/原子升级 |
| Lua 运行时 | `return { call = function(operation,args) ... end }`；每插件独立 Luau VM；`require` 只读包内并缓存；移除 io/os/package/debug/load*/print/getfenv/setfenv；host 表冻结 | Luau ≠ Lazer 当前用的 Lua 5.3；只按 API 契约对齐，不能声称完整方言兼容 |
| Lua 预算/隔离 | 默认 250,000 指令（Luau interrupt 每回调按 1000 近似计费）+ 40 秒墙钟 + 64 MiB 内存限制；超时后惰性重建 VM，保留 storage/log；数据边界限制深度 48、单表 100000、拒绝函数/userdata/NaN/循环等 | 指令数是近似计费而非精确退役指令计数；`scan_plugins` 仍在命令线程同步加载，最坏受启动预算约束 |
| Lua host（离线） | json、url、log、info、resource*、storage*（按插件隔离，`<data>/plugin_data/<id>/storage.json`，1 MiB）、md5/sha1/sha256/hmac/base64/xor/zlib、cookie 工具、now/random_hex/sleep | `host.http` 调用即明确报不可用，**不发任何网络请求**；无 socket/WebSocket/timer/player/UI/文件沙箱/数据授权；crypto 无 AES/RSA/KRC |
| Provider helper | `describe`，及带 `platform` 参数的 `search/lyrics/stream` helper；真实 `call` 契约已有单测 | **GUI/队列尚未调用或展示**这些结果；当前界面只展示加载与 describe |
| 示例 | `examples/plugins/sulafat-example` 更新为 gateway 清单与 `call` 入口，只返回本地空结果 | 不联网、不存盘 |

架构说明见 [ARCHITECTURE.md](ARCHITECTURE.md) §6，Lazer 取证/边界见 [LAZER-LUA-REFERENCE.md](LAZER-LUA-REFERENCE.md)。

## 2. 自动化与构建结果

| 检查 | 结果 |
| --- | --- |
| `cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol` | **53 通过**：lilt-lua 41、lilt-backend 4、lilt-core 2、lilt-audio 3、lilt-domain 3；protocol 0 |
| `bern check --target windows` | 通过：`Checked lilt for winui3-windows (18 components, 1 windows)` |
| `bern build --target windows --release` | 通过：生成原生 `lilt.exe`、CLI `bin/lilt.exe`、`skills/lilt/SKILL.md` |
| `cargo fmt --all` | 通过（本轮运行并保持 fmt 干净） |
| `cargo clippy --locked --offline -p lilt-lua -p lilt-backend -p lilt-core --all-targets` | 编译通过；lilt-lua 0 警告；lilt-backend 仍带由原引擎搬移的既有风格警告，lilt-audio 既有 3 个 dead_code 警告与 2 个 clippy 提示，本轮未清理 |

Lua 自动化覆盖（41 项）：清单字段/网络白名单/公共后缀、包路径/类型/大小/软链接、require 缓存与缺失、
沙箱危险全局、JSON/URL/base64/cookie/crypto 向量、storage 权限与跨实例持久化、数据边界、
近似指令/墙钟超时与重建、超时后 storage/log 保留、示例插件加载、`PluginRuntime: Send` 等。

## 3. 打包脚本与隔离冒烟

- 打包入口：[`scripts/build-windows-beta.ps1`](../scripts/build-windows-beta.ps1)，默认标签已改为 `0.3.0-beta.1`。
- 脚本实跑：Rust 测试 → `bern check` → `bern build --release` → 组装便携目录 → 在隔离数据目录/夹具曲库上启动暂存包冒烟 → 压缩 ZIP 并写 SHA-256。
- 隔离冒烟环境：复制 3 首 WAV 夹具，短 ASCII 系统 TEMP 作为 IPC 目录，独立 `LILT_DATA_DIR`；使用 `UseShellExecute=false` 直接启动暂存 exe。
- 实跑结果（2026-12-24）：
  `scanned=3 首歌曲 · 1 张专辑; playing=0:01->0:01; paused=True; resumed=True; lua=已加载 · API v1; screenshot=132621 bytes`，脚本退出码 0。
- 脚本断言：3 首夹具扫描完成、`backend_revision > 0`、播放进度推进、原生控件暂停/继续、启用 Lua 后示例插件加载为 `ok=true` 且名称匹配、关闭 Lua 后清单清空、生成窗口截图并校验文件大小。
- 冒烟截图：[`artifacts/release/smoke-0.3.0-beta.1.png`](../artifacts/release/smoke-0.3.0-beta.1.png)。

## 4. 发行产物

- 便携目录：`artifacts/release/Sulafat-0.3.0-beta.1-windows-x64/`
- 便携 ZIP：`artifacts/release/Sulafat-0.3.0-beta.1-windows-x64.zip`
- 校验文件：`artifacts/release/Sulafat-0.3.0-beta.1-windows-x64.zip.sha256`（实际 SHA-256 与 ZIP 字节数以校验文件和文件本身为准）
- 包内主程序 `lilt.exe`：**12,186,112 字节**；`BUILD-INFO.json` 记录的应用版本为 `0.3.0`。
- 包内文档：`README.md`、`使用说明.txt`、`docs/BETA-RELEASE.md`、`docs/ARCHITECTURE.md`、`docs/LAZER-LUA-REFERENCE.md`、历史 `docs/BETA-RELEASE-0.2.0-beta.1.md`、`examples/plugins/`、`skills/lilt/SKILL.md`、`licenses/`、`THIRD-PARTY-NOTICES.md`。
- `BUILD-INFO.sourceCommit` 仅记录打包时的 HEAD `a60a906`；本次功能改动尚在工作区未提交，判断构建内容以 `version`/`builtAt`/`executableSha256` 与本文记录为准。

## 5. 原生窗口实测（新构建，除脚本冒烟之外的补充）

- 在短 ASCII `TEMP` 下启动 `lilt/target/bern/windows/Lilt/lilt.exe` 并由生成 CLI 驱动。
- 初始快照：Bern 外层 `revision=1`、`values.backend_revision=2`、`page=Home`。
- 启用 Lua 后加载示例和临时 storage-smoke 插件（后者声明 `permissions.storage=true`）：均为 `已加载 · API v1`；`<data>/plugin_data/example.storage.smoke/storage.json` 实际写成 `{"loaded":{"count":1}}`。
- 关闭 Lua 后 `has_plugins=false`，运行时清空，`values.backend_revision=4`。
- 设置→插件原生截图：[`artifacts/native-beta-lua-20261224/settings-plugins.png`](../artifacts/native-beta-lua-20261224/settings-plugins.png)（仅示例插件，已加载 1 个）。

## 6. 已知限制 / 未验证

- **在线能力全部未接入**：在线歌词/封面补全、在线歌单、在线搜索与在线播放仍属后续工作；本轮没有网络传输实现。
- **Lua 只是 Lazer 风格离线核心子集**：无 ZIP 安装、无真实 HTTP/WebSocket/socket、无文件沙箱、无 timer/player/UI/data grant、无 AES/RSA/KRC、无写入类平台操作；`search/lyrics/stream` 未接入 GUI/队列/播放。
- **不是完整 Lazer 兼容**：运行时为 `mlua` 的 Luau，不是 Lazer 当前仓库使用的 Lua 5.3 VM；不能运行依赖完整 host 能力的市场插件。
- 未重跑全量个人曲库扫描、长期内存曲线或第二台干净 Windows 机器验证；本轮包级别验证使用 3 首 WAV 夹具 + 独立数据目录。
- 没有 Windows 10 单独实测；最低系统仍沿用 Bern 目标 Windows 10 2004+（x64）。
- 未做 MSI 安装器、代码签名或自动更新；仍为免安装便携 ZIP。
- 当前界面仍只展示 Lua 插件加载/describe 结果；没有可视化 provider 列表管理、授权弹窗或 ZIP 导入。
- `backend_revision` 与 CLI 外层 Bern `revision` 是两个计数，不能拿外层 `revision` 当后端状态版本。
