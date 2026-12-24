# 架构纠正：回到 Rust + Bern 原生主线

日期：2026-12-24 · 状态：**已接受（用户明确纠正）**

> 当日续作：旧 Node + Edge/Chrome 预览已整体移入 `legacy-desktop/`；正式主线
> `lilt/` 已交付 Windows x64 原生测试版 0.2.0-beta.1（Sulafat 深色界面、本地曲库/
> 封面/歌词/播放、Lua 插件加载与清单展示）。实测记录见 `docs/BETA-RELEASE.md`。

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
| `legacy-desktop/`（原 `desktop/`：Node 服务 + 静态 HTML/CSS/JS + Edge/Chrome 壳及其脚本、许可、演示数据） | **冻结的旁路试验**，已整体隔离到独立目录；只作 UX、文案、对象模型与匹配算法的参考，不再加功能、不再作为交付 |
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
