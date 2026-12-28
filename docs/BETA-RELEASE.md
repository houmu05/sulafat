# Sulafat / 天琴 0.4.1-alpha.6 — 多平台原生测试版验证记录

- 发行标签：`v0.4.1-alpha.6`
- 应用版本：`0.4.1-alpha.6`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-28（Asia/Shanghai），GitHub Release “Sulafat 0.4.1-alpha.6 (multi-platform beta)”（prerelease，CI 完成后更新状态）
- 发布地址：<https://github.com/houmu05/sulafat/releases/tag/v0.4.1-alpha.6>
- 历史验收记录与逐轮记录归档：[HISTORY.md](HISTORY.md)（旧版逐版 BETA-RELEASE 归档已清理）

## 1. 本轮变更（自 v0.4.1-alpha.5 起，更改 ID）

### 新增功能

- `[FEAT-033]` 设置→存储新增在线缓存上限（256 MB–4 GB，运行时生效并按 LRU 驱逐未租用条目）、占用/上限文案与「清理在线缓存」；Android 新增 SAF「下载与缓存导出文件夹」，下载与诊断日志导出优先写入该目录（回退媒体库 SAF 文件夹）；存储页新增 Fake-IP 开关入口。
- `[FEAT-034]` 本地曲目缺失封面或歌词时，播放时通过已启用插件严格匹配后下载封面（≤4 MiB）与抓取歌词并缓存到 `covers/online_local_*` 与 `lyrics/online_local_*.json`；扫描/启用 Lua 时恢复，关闭 Lua 时隐藏匹配媒体。

### 修复问题

- `[FIX-034]` 在线「我喜欢」同步只取网关第一页（最多 100 首）→ 按 100 首/页翻页拉取全部结果并去重。
- `[FIX-035]` 每日推荐冷启动/候选不足时只出现 1–2 个板块 → 冷启动轮流分配四类、缺失分类从未选加权池补齐，缓存校验四类齐全。
- `[FIX-036]` 在线歌词/封面匹配到翻唱或版本不符 → 精确标题优先、歌手冲突与时长差 >10 秒拒绝，封面与歌词复用同一匹配条目。
- `[FIX-037]` 本地歌曲正在播放页仍显示下载按钮 → 仅在线曲目显示下载按钮。
- `[FIX-038]` Android「我喜欢」列表行内红心/更多按钮被长标题挤小或挤没、当前行高亮错位 → 尾部操作列固定宽度。
- `[FIX-039]` Android 导出错误日志写到普通文件管理器不可见的应用目录 → 改为导出到已选 SAF 下载/导出文件夹（回退媒体库 SAF 文件夹）并显示可见路径。
- `[FIX-040]` 安全审计 H-1/L-1：DNS 预检与实际连接地址不一致、应用自身 HTTPS 跳过预检 → 直连统一为一次解析校验后固定 IP + rustls（Windows ROOT 证书库 / Android `cacerts` / Linux CA bundle，原始域名 SNI/证书校验）；Windows/Android 静态系统代理/PAC 保留平台代理传输；`app_https_get` 恢复 DNS 预检。
- `[FIX-041]` 安全审计 M-1：`Cookie`/`Authorization`/`X-Api-Key` 等敏感头仅发往插件首个显式网络主机所属 registrable domain，跨域按 `CROSS_ORIGIN_STRIP_HEADERS` 剥离。
- `[FIX-042]` 安全审计 M-2：Fake-IP `198.18.0.0/15` 默认拒绝；设置→存储开关显式放行，或 `LILT_FAKE_IP_POLICY=deny|configured|allow_all` + `LILT_FAKE_IP_RANGES` 配置 CIDR；回环/私网/链路本地/CGNAT 始终硬拦截；移除环境代理/网卡自动授权。
- `[FIX-043]` 安全审计 M-3：公共后缀表扩充常见 gTLD、两级 ccTLD 与 `workers.dev`、`pages.dev`、`github.io` 等免费托管域，拒绝通配符绕过。
- `[FIX-044]` 安全审计 L-1：插件商店解析 git tree blob SHA-1，校验 manifest 与每个下载文件后才安装；仍属 GitHub/TLS 信任模型，无签名/tag pinning。
- `[FIX-045]` 安全审计 L-2：Lua 控制台输入限制 64 KiB；核对 Android 清单仅 `MainActivity`（LAUNCHER）导出，FileProvider/服务不导出，无控制台 Intent 入口。
- `[FIX-046]` 安全审计 L-3：在线下载改为流式写临时文件 + 同步 + 原子替换；`state.json`/推荐/插件存储原子替换失败不再删除旧目标；`stream_cache` 移除删旧文件回退；新增运行时配额/清理单测。
- `[FIX-047]` GitHub Release 发布正文改为「功能更新」「Bug 修复」两个板块，更新过时的 Linux HTTPS / Android SAF 边界说明。

## 2. 自动化与本地验证

- `cargo fmt --all --check` 通过。
- `cargo clippy --locked --offline --workspace -- -D warnings` 通过。
- `cargo test --locked --offline --workspace` → **156 passed / 4 ignored**（audio 5、backend 86、core 4、domain 5、lua 56 + 2 ignored + 2 live ignored）。
- `cargo deny check` → `advisories ok, bans ok, licenses ok, sources ok`。
- `cargo check --locked --offline --target aarch64-linux-android -p lilt-backend -p lilt-core -p lilt-lua` 通过（需 NDK clang 在 PATH / `CC_aarch64_linux_android`）。
- `bern check --target windows` 与 `--target android` 均 **49 components / 3 windows**。
- Windows 本机 `cargo test -p lilt-lua --lib live_https_permission_smoke -- --ignored --nocapture`（music.163.com，固定 IP 直连 rustls）`status=200` 通过。

## 3. CI 与发行产物

- 推送 tag `v0.4.1-alpha.6` 触发「Multi-platform beta packages」工作流；CI run 号与结果待 CI 完成后补充。
- 预期资产：Windows x64 `setup.exe` / `zip`、Linux x86_64/arm64 `deb` / `flatpak` / `tar.gz`、Android arm64 `apk`，以及每个文件的 `.sha256` 与 `SHA256SUMS.txt`。

## 4. 已知限制 / 未验证

- 本版发布前未重新执行 Windows 本地打包与隔离冒烟；产物由 GitHub Actions 构建。
- UI 新增控件（存储页缓存上限/清理/SAF 文件夹/Fake-IP 开关）、本地曲目隐藏下载按钮与 Android「我喜欢」行布局修复仅通过 `bern check` 与代码审阅，**未做原生窗口实拍/点击验收与 Android 真机复测**。
- 本地缺失封面/歌词在线补全、真实账号 >100 首在线喜欢翻页、真实扫码登录/插件商店安装/检查更新未做完整真实联网回归；匹配仍为启发式，未做全库批量预取。
- 插件商店仅做 GitHub tree git blob SHA-1 校验，无 tag 签名或已知-good hash 列表；Windows 静态系统代理/PAC 路径由平台代理解析域名（proxy bypass 仍可能平台直连）；Android 直连 rustls 与 JNI `ProxySelector` 检测未真机实测；Linux 不支持 `HTTPS_PROXY`。
- 在线下载流式落盘与状态文件替换未做崩溃注入或真实在线下载实测；在线曲目不跨重启续播、无 Range 续传、`session`/`no_store` 策略仍写临时 Spool。
- Windows `setup.exe` 未代码签名，SmartScreen 可能提示；本版为预发布 alpha 测试版。
