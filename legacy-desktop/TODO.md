# Sulafat / 天琴 v0.2 进度 / TODO

> **归档说明（2026-12-24）**：这是冻结的 Node.js + Edge/Chrome 预览的历史 TODO，
> 已随代码一起移入 `legacy-desktop/`。原生主线的当前进度见仓库根目录 `TODO.md`。

> **2026-12-24 复盘：`desktop/` Node + Edge/Chrome 壳被判定为偏离初心的旁路试验，已冻结，仅作 UX/功能参照。**
> 不要再往它上面加功能，也不要把下面的 `[x]` 当作正式 Rust+Bern 实现的完成度。正式主线回到 `lilt/`：原生、单二进制、不引入 Node/Chromium/WebView，并以实测包体与内存为验收门禁。详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。以下 JS 预览条目保留为历史记录。
>
> 产品名 **Sulafat / 天琴**（soo-lah-FAHT，7 个字母）；内部 id / 环境变量 / Rust
> crate / `lilt/` 目录为兼容保留。2026-12-24 阶段 2 预览与当日续作已完成，后续重启上下文时
> 先读 `README.md` 顶部、本文件、`docs/API.md` 与 `desktop/skills/sulafat/SKILL.md`。
> 图例：`[x]` 本轮已实测；`[~]` 部分完成或实现但缺验证；`[ ]` 未做。

## 0. 本轮预览的完成状态（Windows，阶段 2）

- [x] 新桌面壳：`desktop/` Node 本地服务（HTTP + SSE，仅 `127.0.0.1`）+ 原生
  HTML/CSS/JS；Edge / Chrome `--app` 窗口显示并播放真实 `<audio>`。旧 Bern
  原型保留在 `lilt/`，未删除。
- [x] 本地扫描：FLAC / MP3 / M4A / AAC / OGG / Opus / WAV；标签、内嵌封面、
  同名图片、内嵌歌词、同名 `.lrc`；增量扫描与缓存。
- [x] 音源补全：NetEase 匹配 + LRCLIB 回退 + iTunes 封面回退；15/16 首策展本地
  FLAC 得到逐行同步歌词（1 首保守未匹配）；剥离封面/歌词的真实 FLAC《孤勇者》
  实测重新得到匹配封面（6,822,036 bytes）与 67 行同步歌词（NetEase）。
- [x] Lua 开关：关闭后中止在途请求、清空在线结果与播放、隐藏匹配媒体、只留本地
  来源；真实数据验证 `cover:null / lyrics.available:false / enrichment.off /
  onlineCount:0`；单测断言关闭后 provider 请求数不增。
- [x] 统一搜索：歌曲（本地 + 在线试听）、专辑、艺术家、来源四类；来源可筛选
  歌曲结果；统一搜索结果进入同一个播放队列。
- [x] 曲库页面模型：本地音乐 / 在线试听（Lua 开）/ 我喜欢 / 专辑 / 艺术家；
  排序（歌曲名 / 歌手名 / 专辑名 / 加入时间 / 收藏时间）。专辑详情（按曲序、
  发行年份 / 曲目 / 总时长 / 格式 / 加入日期）；艺术家详情（专辑 + 热门曲目）。
- [x] 首页：精选专辑横幅、推荐歌单（每日推荐 / 私人漫游 / 心动模式 / 反复聆听 /
  深夜电台）、Lua 在线歌单、最近播放、本地专辑。推荐文案和动态歌单来自本地曲库。
- [x] 正在播放：大封面、歌曲 / 专辑信息、同步歌词 + 翻译、按时间高亮和居中滚动、
  点击歌词跳转、播放 / 暂停 / 上下首 / 模式 / 进度 / 喜欢。实测真实本地 FLAC
  《LOSER》位置 19.245→21.263 s；在线试听《屋頂》界面点击播放成功（19.55 s）。
- [x] 播放队列：右侧抽屉，当前项、排序（歌曲名 / 歌手名 / 专辑名 / 时长）、
  上移 / 下移 / 移除；后端操作不打断当前播放；真实 UI 控件与 CLI `queue-sort`
  都验证过。
- [x] 歌单：新建、添加 / 移除、改名、说明、曲序上移 / 下移、两段确认删除、
  播放 / 随机播放。真实 UI 流程验证过创建《夜色收藏 · Night》并调整曲序。
- [x] 设置页：按用户提供的 Lazer 设置截图做成两列分类卡片（圆角图标块 + 标题 +
  说明 + 右箭头）+ 返回；六个子页：外观与布局、音频与播放、插件与音源、
  存储与曲库、AI 控制台、关于 Sulafat / 天琴。真实歌词字号设置落盘为 `large`，
  音量 / 播放模式可改；缓存与曲库有真实计数。
- [x] 专辑强调色跟随封面：canvas 取主色 + 对比度校准实色 + 无封面稳定派生；
  已实测多张专辑切换色板（BOOTLEG 暖红 / 1989(Deluxe) 琥珀 / 曹操 暗红）。
- [x] 内置 AI CLI：`sulafat.cmd`（`lilt.cmd` 兼容别名），参照 Enji 0.7.4 的
  引擎命令 + UI 会话层；当前 30+ 条引擎/查询 + 7 条 UI 命令，JSON 输出与退出码
  0/1/2/3；`ui inspect` 读取真实挂载的语义控件（角色、名称、状态、值），
  `ui activate/edit/submit/set-bool/set-number/focus` 操作真实控件；`page` 用
  导航 / 返回 target 切页。真实窗口 `ui inspect` 返回 81 个控件，走通切换分类、
  打开专辑、艺术家、搜索、队列、设置、编辑歌单；CLI `ui edit/submit` 改关键词、
  `ui set-number` 改音量 / 进度都走过。
- [x] 后端对象与稳定接口：Track / Album / Artist / Playlist / Collection / Queue /
  Source / Settings / Playback / Control；新增 `/api/albums`、`/api/artists`、
  `/api/queue`、`/api/settings`、`/api/playlists/:id/reorder` 等；旧字段保持；
  详见 `docs/API.md`。
- [x] 自动化测试：`desktop` 下 `npm test` 结果 **20 / 20 通过**（LRC 4 +
  providers 7 + server/objects/CLI 4 + launcher 5）。项目说明：测试 runner 在受限 Windows
  sandbox 里要避免 `node --test` 的 child spawn EPERM，所以 `npm test` 用
  `test/run.js` 在进程内导入各测试文件跑 `node:test`。
- [x] 文档：`README.md` 重写；`docs/API.md`、`desktop/skills/sulafat/SKILL.md`；
  本 TODO 更新。产品命名改为 **Sulafat / 天琴**；`sulafat.cmd` /
  `start-sulafat.cmd` 为主入口，旧 `lilt.cmd` / `start-lilt.cmd` 保留兼容。
- [x] 最终 UI 收口：顶栏不再放搜索框 / AI CLI 按钮 / Lua 开关；只在搜索页保留
  一个搜索框（Ctrl+K 直达），AI 控制台与 Lua 在线音源均在设置页分类中进入。
  四张最终截图见 `artifacts/desktop/`。当时最后改动后 `npm test` 为 15/15；2026-12-24
  续作加入 5 个 launcher 用例后为 20/20。

### 2026-12-24 续作完成（启动链路与品牌入口）

- [x] 找到并修复 launcher 真缺陷：`LILT_BROWSER` 显式覆盖返回裸路径，导致 Chrome
  分支 734 ms 报 `internal_error`；现统一为 `{key,exe}`，普通桌面实测 1.342 s 上线。
- [x] 全新 Edge profile 的阻塞性“同步用户配置”提示：启动参数加入 `--disable-sync`
  和首次运行 / 同步推荐禁用特性；隔离新配置冷启动 1.778 s，直接可见且 71 控件。
- [x] 窗口未连回不再假成功：记录浏览器启动 / 退出（含十六进制大退出码）；全失败抛
  `ui_not_connected`、CLI exit 1；已在线 210 ms 复用不新开窗。
- [x] 普通桌面（非 DSH 受限沙箱）实测：Edge、显式 Chrome、CLI 无手势播放、进度推进；
  受限沙箱仍失败但错误可诊断。完整耗时、位置与边界见 README §3，
  原始数据汇总在 [`artifacts/desktop/launcher-brand-2026-12-24.md`](artifacts/desktop/launcher-brand-2026-12-24.md)。
- [x] 品牌资产：SVG 原稿、16–512 PNG、`favicon.ico` 全部入仓，HTML 已引用；
  开始菜单快捷方式已安装，创建 / 卸载脚本在暂存目录验证，保存的命令行端到端启动成功。
- [x] 测试：新增 `desktop/test/launcher.test.js` 5 个用例，`npm test` 20/20。

## 1. 预览结束后的待办（建议按此顺序续做）

### A. 先确认桌面启动与打包
- [x] 在正常 Windows 桌面会话（不经过 DSH 的 PowerShell sandbox）运行
  `.\sulafat.cmd open --demo`：Edge 全新配置 **1.778 s** 到 UI 心跳，显式 Chrome
  分支 **1.342 s**，真实窗口 1658×934、71 控件；CLI 无手势播放均成功（见 README §3）。
  自动回退 Edge→Chrome 由新增单测覆盖；受限沙箱内失败已定因，现返回 `ui_not_connected`。
- [x] 验证 `open` 首次启动与复用耗时：再次 `open --demo` **210 ms**、`alreadyRunning:true`、
  不新开窗；新旧命名、品牌 SVG/PNG/ICO、HTML favicon 与开始菜单快捷方式已补齐。
  `scripts/install-shortcuts.ps1` 可 `-Desktop` / `-Uninstall`，当前用户开始菜单已安装。
- [~] 快捷方式本体：暂存 `.lnk` 属性回读与保存的命令行端到端启动已通过；自动化会话里
  直接 ShellExecute 暂存 `.lnk` 挂起，普通资源管理器双击未作为自动化通过项。
  （已安装的开始菜单快捷方式为普通模式，不传 `--demo`。）
- [ ] 选一个交付形式（便携包 / 安装器 / 快捷方式）并做一次干净机器测试；当前
  依赖 Node + 系统 Edge/Chrome；发布前确认 `desktop/node_modules`、字体 OFL
  许可证、`package-lock.json` 一同交付。

### B. 真实音源插件的下一步（参考 Lazer Lua 文档）
- [ ] 已读参考：<https://lazer.naominet.dev/docs>（API v1、manifest schema 1、ZIP
  结构、独立 Lua 沙箱与指令 / 墙钟预算、`describe/search/lyrics/stream` 契约、LRC /
  YRC / TTML 歌词、host.http / crypto / storage 权限）。**当前桌面预览的 Lua
  开关仍是内置适配器，不是真实 Luau 运行时。**
- [ ] 若要接入真实 Lua 插件：先固定清单与 `call` 契约 / 运行时（Luau 或兼容
  沙箱）、ZIP 路径与大小校验、单次调用限额、网络出口白名单、storage 命名空间、
  登录凭据隔离；再以 `describe / search / playlists / playlistSongs / stream /
  lyrics` 接进现有 Track / Collection / Lyrics / Queue 对象与 `lua.enabled` 开关。
- [ ] 插件源进入统一搜索 / 曲库 / 队列；关闭 Lua 时同样要中止请求并隐藏结果。
  不要移除内置 NetEase/LRCLIB/iTunes 适配器；它们可作为 `other` 或独立 provider
  适配层。
- [ ] 旧的 Rust `lilt-lua` crate 已有策略纯函数（5 个单测）；实现真实主机时复用
  其 `Permissions::allows_host`、`is_public_ip`、跨域剥离头清单或把规则移植到
  新运行时，不要绕过。

### C. 曲库规模、缓存与匹配质量
- [ ] 全量扫描用户约 1584 首个人曲库并实测首扫 / 二次扫描耗时、内存、本地匹配
  队列；当前只验证 16 首策展 FLAC + 1 首剥离媒体证明。观察 `enrichment` 是否
  需要限速 / 重试 / 按已扫描分页，避免一次触发过多 NetEase/LRCLIB 请求。
- [ ] 封面缓存目前保存源图（剥离证明的 NetEase 封面约 6.8 MB），全库会占用较多
  磁盘；增加压缩 / 缩略图与 LRU 清理策略，确认不丢失原始许可信息。
- [ ] 匹配兜底：提供手动重新匹配 / 修正（参考 Enji `begin-matching / search-matching /
  choose-match / unmatch`），并把用户修正持久化；目前只有自动保守评分。
- [ ] 在线搜索网络失败、限流（429）、超时的退避与可重试 UI 状态；目前有错误
  提示和本地结果兜底，但没有自动退避队列。

### D. 在线音源与页面细化
- [ ] 当前在线是 iTunes Preview 约 30 秒试听，不是完整曲库；如要完整歌曲播放，
  接入真实插件源与 `stream` 契约，处理直链过期只重解析一次、版权 / 登录边界。
  没有实现登录、Cookie / QR、下载、云同步。
- [ ] 在线专辑 / 艺术家目前只作为搜索分组可整组试听；如需独立在线详情页，
  将 group 对象接入统一 Album / Artist 接口（保持已有字段不变）。
- [ ] 播放队列可加拖拽排序（当前用上移 / 下移与排序下拉）；歌单拖拽排序同理。
- [ ] UI 截图矩阵：1600×1000 / 1920×1080 / 125% 缩放、浅色主题（当前只深色）、
  屏幕阅读器与键盘全流程审计；截图与可复现脚本存 `artifacts/desktop/`。
- [ ] 多窗口 / 多标签同时打开时的 UI 会话仲裁：当前共享一个控件注册表，最后上报
  的界面生效；若用户开两个 Sulafat 标签，需要明确单一主会话或带 session id 的
  路由（CLI 已有 `--session` 占位但未实现多会话）。

### E. 既有 Rust / Bern / Luau 路线（不因桌面预览而宣称完成）
- [ ] 旧原型仍然只有 Windows 初始原生排布（`artifacts/lilt/windows-0.1.png`）；
  Android / Linux、Opus、Luau 限额、真实 HTTP 客户端、SQLite 持久化等旧缺口
  原样保留。继续旧路线时以 `lilt/` 和旧日志为准，不要混用本预览的验证结论。
- [ ] 旧原型可继续运行历史命令：`cargo test -p lilt-domain -p lilt-audio -p lilt-lua`
  与 `cargo check -p lilt-core`（环境设置见 README §7）。

## 2. 本轮验证命令（可复现）

```powershell
$root = "C:\Users\houmu\Documents\deepseek-harness\播放器"
Set-Location "$root\desktop"
$env:PATH = $env:PATH.Replace('"','')
$env:npm_config_cache = "$root\.tools\npm-cache"
npm test

# 服务（手工 / 无自动浏览器）
Set-Location $root
node -e "import('./desktop/src/launcher.js').then(m=>m.openApp({demo:true,noBrowser:true})).then(r=>console.log(r.apiUrl))"
# 然后在 Edge / Chrome 打开 http://127.0.0.1:43110/

.\sulafat.cmd sessions
.\sulafat.cmd ui inspect
.\sulafat.cmd state lilt.current lilt.playing lilt.queue_at
.\sulafat.cmd search search --text "周杰伦"
.\sulafat.cmd page --name library
.\sulafat.cmd set-lua --on false
.\sulafat.cmd set-lua --on true

# 启动器测试已包含在 npm test 中；桌面冷启动需在普通 Windows 终端运行，不要用 DSH 受限工具
# 品牌资产重建（需在带 Pillow + NumPy 的开发 Python 环境运行）
python scripts\build-brand-assets.py
# 快捷方式：默认仅开始菜单；可选 -Desktop / -Demo / -Uninstall
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1
```

演示数据在 `.lilt-demo/`；剥离媒体真实补全证明在 `.tools/enrich-proof/`；Enji 0.7.4
参考材料在 `.tools/enji-ref/`。`.tools/` 与 `.lilt-demo/` 不是发布内容。

## 3. 上下文重启后的第一件事

1. 读 `README.md` 顶部「已验证 / 未验证」与 `docs/API.md`；产品名是 Sulafat / 天琴。
2. 若要继续演示：`.lilt-demo/data` 已保存 16 首本地曲库、1 张用户歌单
   《夜色收藏 · Night》和匹配缓存；本地服务可能已随会话停止，按上面命令重启。
3. 若要继续开发：launcher 实测与品牌入口已完成；下一步优先做 §1.A 最后一个打包 /
   干净机器交付验证，再做 §1.B（真实 Lua 插件契约）或 §1.C（全量曲库）；不要重新
   引入截屏 / 坐标式自动化，也不要把内置适配器 Lua 开关说成真实 Luau 插件已接入。
4. 2026-12-24 续作留下的边界：ShellExecute 直接点暂存 `.lnk` 在自动化会话里挂起，
   快捷方式只验证了属性与同一命令行；受限 DSH 工具内 `open` 仍不能起浏览器，
   这是沙箱限制，普通桌面已通过。
