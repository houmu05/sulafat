# ADR-001：Daemon-backed Architecture

- 状态：**Accepted**（用户，2026-12-25）
- 范围：Sulafat / 天琴的 Backend、Audio Engine、IPC、平台生命周期与发行
- 当前落地：**Phase 1 已核对**（SQLite 项按用户决定移除）；Phase 2–5 未开始

## 决策

1. Lilt 使用单实例 Backend Daemon。
2. Backend 是唯一业务状态所有者。
3. Audio Engine 由 Backend 独占。
4. SQLite 由 Backend 统一管理。
5. IPC Protocol 与具体 Transport 解耦。
6. Android 使用 Service 宿主适配，不强制桌面 Daemon 进程模型。

### 明确禁止

- GUI 和 CLI 各自创建 Audio Engine。
- GUI 和 CLI 各自维护权威播放队列。
- 客户端直接修改 SQLite。
- Backend 依赖 Bern UI。
- 将 IPC Transport 与业务逻辑混合。

## 2026-12-25 用户澄清：当前没有 SQLite

仓库当前没有 SQLite 依赖或数据库文件，持久化仍为 Backend 写出的 `state.json`。
用户指示：**如果没有 SQLite，就移除“确认 SQLite 单写者”这一项**。
因此本轮没有引入 SQLite；该检查项从 Phase 1 移除。第 4 条作为将来采用 SQLite 时的约束保留在上文原决策中，不代表现状。

## Phase 1 核对结果（2026-12-25）

实跑源码与测试环境：Windows 11 x64，rustc/cargo 1.100.1，Bern 0.7.1；短 ASCII `%TEMP%` 下的隔离数据目录与 16 首演示 FLAC 曲库。

| 项目 | 结果与证据 |
| --- | --- |
| Backend 是唯一可变业务状态所有者 | `lilt-backend::Backend` 持有曲库、队列、播放进度、歌单、Lua 运行时、`AudioHandle` 等；`lilt-core::LiltEngine` 只缓存不可变 `Snapshot` 并转发命令，不另存业务状态。 |
| Audio Engine 生命周期归 Backend | 唯一的 `AudioHandle::start` 调用在 `lilt-backend::ensure_initialized`；`Backend` 私有持有 `audio: Option<AudioHandle>`、`audio_events: Receiver<AudioEvent>`，由 `wake` 消费音频事件。停止/丢弃 `Backend` 时句柄随之释放。 |
| UI 不直接访问 Audio Engine | `cargo tree --locked --offline -p lilt-ui --depth 1` 只有 `bern` 与 `lilt-protocol`；`lilt-ui/Cargo.toml` 无 `lilt-audio`；UI 源码无 `AudioHandle`/`AudioEvent`，只调用协议命令。`lilt-core` 也不直接依赖 `lilt-audio`。 |
| Command / Event / Snapshot 统一 | `lilt-protocol` 定义 `Snapshot` 与 `Commands`；`LiltEngine` 在命令或 `wake` 后发布最新完整快照并记录 `BackendEvent::SnapshotPublished { revision }`；GUI 与生成的 CLI 使用同一份协议与同一运行实例。 |
| SQLite 单写者 | **不在当前范围**：当前无 SQLite；用户决定移除该检查项。持久化由 Backend 独占写 `state.json`；客户端不直接写文件。 |
| Rust 测试 | `cargo test --locked --offline -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol`：**61 passed，2 ignored live**（lua 48、backend 5、core 2、audio 3、domain 3）；退出码 0。 |
| 原生构建 | `bern check --target windows`：19 components / 1 window；`bern build --target windows --release` 通过（2026-12-25 工作树，含同期 UI 改动）。 |
| 原生播放实测 | 隔离 `LILT_DATA_DIR` 启动后经生成 CLI 扫描 16 首、`lilt play-first` 启动播放：`孤勇者` `playing=true`，`progress=4→14`（千分比）；通过真实原生控件 `player_bar.bar_pause` 暂停后 `playing=false`，再用 `player_bar.bar_play` 恢复后 `playing=true` 且进度继续前进（`11→21` 千分比）。`backend_revision` 随每次快照前进。 |

**未做/未声称**：本轮没有独立 daemon 进程、单实例 Daemon、IPC Server、IPC 客户端或断线重连；这些属于 Phase 2–3。当前仍是 **单个 GUI 进程内的 Backend**，Bern 自带的控制通道让生成 CLI 连接到同一进程。`lilt-backend` 仍依赖 Bern 的协议宏/类型（`bern` 依赖），**尚未实现「Backend 不依赖 Bern UI」的最终形态**；当前依赖的是 `bern` 公共协议/错误/媒体类型，不是 `lilt-ui` 页面代码。Phase 2 起需要把 daemon 的协议适配与 UI 依赖继续拆开。

## 后续阶段（未开始）

- **Phase 2**：单实例锁；Backend Daemon 启动、Ready、Shutdown；IPC Server；状态查询与健康检查。
- **Phase 3**：GUI 改为 IPC 客户端；Snapshot 同步；Event 订阅与断线重连；验收 GUI 与 CLI 同时控制同一播放实例。
- **Phase 4**：Windows Named Pipes、Linux Unix Domain Socket、Android Service Adapter；系统媒体控制；崩溃恢复与数据库恢复（如未来采用数据库）。
- **Phase 5**：更新 Windows 构建脚本；三平台可执行文件；安装/升级/卸载；SHA-256；架构文档与测试记录；全新安装、升级、卸载、异常退出验收。

## 设计约束（供后续阶段遵循）

- 领域命令、快照和事件不能依赖具体 Pipe/Socket/Service 类型。
- Audio Engine 只可由 Daemon/Backend 创建，GUI/CLI 只能控制它。
- 权威队列、播放位置、持久化只存在于 Backend；客户端缓存仅是可以丢弃/重连的投影。
- 当前环境仅能构建与实测 Windows x64；Linux/Android/其它平台在完成真实构建验证前不得标为 `[x]`。
