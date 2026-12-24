# Sulafat / 天琴 — Windows 桌面启动与品牌入口实测

日期：2026-12-24（Asia/Shanghai）。范围：README/TODO §1.A，不涉及真实 Luau 插件。

## 环境与口径

- 本机桌面：Windows，Node.js v26.15.0；系统 Edge 与 Chrome。
- “普通桌面”数据来自不经过 DSH PowerShell 文件沙箱的 Windows 进程（工具审批），
  仍是同一台机器的真实桌面，不是 mock 浏览器。
- 每次冷启动用 \`LILT_DATA_DIR\` 指向 \`.tools/tmp/\` 下的演示数据副本（无浏览器 profile），
  或用端口隔离，避免旧页面心跳影响结果。
- 自动播放核验只读引擎状态（\`playing\`、\`desired_playing\`、\`waiting_for_ui\`、
  \`playback_error\`、\`position_ms\`），未做人工听感确认。

## 修复前可复现问题

1. DSH 受限 PowerShell 工具冷启动：18.758 s，退出码 0、\`ok:true\`，但
   \`uiConnected:false\`；服务在跑、浏览器进程已退出。是假成功。
2. 全新 Edge profile 首次启动（后来在普通桌面复现）：出现阻塞的“同步用户配置”
   窗口，页面变暗；经 CUA 关闭后界面可用。
3. \`LILT_BROWSER=<chrome.exe>\`：734 ms 报
   \`error[internal_error]: The "file" argument must be of type string. Received undefined\`；
   服务已启动但浏览器没有起来。原因：显式覆盖分支返回字符串而内置分支返回
   \`{key,exe}\`，launch loop 读 \`browserInfo.exe\` 得 undefined。
4. 已在线窗口在后台被遮挡时，Edge CLI \`play\` 曾停在 \`waitingForUi\`；将刚启动的
   窗口切到前台后 850 ms 内开始播放并连续回报位置。

## 修复后真实桌面数据

| 项目 | 实测结果 |
| --- | --- |
| Edge 全新配置冷启动 | 1.778 s，exit 0，\`browserKey:edge\`，\`uiConnected:true\`；1658×934 窗口，71 控件 |
| Edge 全新配置的首次运行 | 无同步提示窗口，CUA 截图页面可直接查看；HTML 已引用新 favicon |
| Edge CLI \`play --source Local --index 2\` | 1.118 s，playing=true，waitingForUi=false，error 空；位置 0.543 → 2.152 → 4.278 s |
| Chrome 显式覆盖（修复后） | 1.342 s，exit 0，\`browserKey:chrome\`；1658×934，71 控件 |
| Chrome CLI \`play --source Local --index 1\` | 1.147 s，playing=true，waitingForUi=false；位置 0.485 → 2.076 → 3.678 s |
| 再次 \`open --demo\` | 210 ms，exit 0，alreadyRunning=true，browserLaunched=false，无新窗口 |
| 受限沙箱（修复后） | 1.038 s，exit 1，\`error[ui_not_connected]\`；日志有浏览器退出码 |
| 受限沙箱浏览器退出码 | Edge \`2147483651 (0x80000003)\`；Chrome \`4294930433 (0xFFFF7001)\` |

## 启动器修复

- \`findBrowsers\` 的显式覆盖与内置候选都返回 \`{key,exe}\`。
- 全新 Edge profile 参数加 \`--disable-sync\`，并禁用首次运行 / 同步推荐相关特性。
- 监听并记录浏览器 \`error\` / \`exit\`（含十六进制大退出码），进程退出即停止无谓等待；
  最后一次尝试仍无心跳则抛 \`ui_not_connected\`，附 \`browserAttempts\` 与日志路径，
  CLI exit 1，不再返回假成功。\`AppError\` 由 CLI 按具体错误码输出。
- \`--demo\` 也尊重 \`LILT_DATA_DIR\`，便于隔离验证且不污染现有演示数据。
- 新增 5 个启动器单测，\`npm test\` 20/20（共四组：lyrics4、providers7、server4、launcher5）。

## 品牌与快捷方式

- 品牌图标：深墨圆角底 + 玫红左琴翼 + 暖金右琴翼 + 浅金四芒星（Sulafat / 天琴座）。
  原稿 \`desktop/public/assets/sulafat.svg\`；PNG 16/24/32/48/256/512 与
  \`desktop/public/favicon.ico\`（包含 16/24/32/48/64/128/256 七档）。
- 页面 HTML 改用 \`/assets/sulafat.svg\` 与 \`/favicon.ico\`；运行实例返回 HTTP 200，
  Content-Type 分别 image/svg+xml / image/x-icon。
- \`scripts/install-shortcuts.ps1\` 默认只装开始菜单；\`-Desktop\` 加桌面，\`-Demo\` 给
  快捷方式传演示参数，\`-Uninstall\` 移除。无计划任务、无注册表、无需管理员。
- 暂存目录已成功创建并回读 .lnk 的 Target/Arguments/WorkingDirectory/IconLocation/
  Description；与保存值完全相同的 cmd 参数经普通桌面执行后 1.684 s 上线、71 控件、
  exit 0。当前用户开始菜单已安装 \`Sulafat 天琴.lnk\`（普通模式），未安装桌面快捷方式。

## 未作为通过项

- 自动化会话直接 ShellExecute 暂存 .lnk 会挂起，故普通资源管理器双击快捷方式没有
  作为自动化通过项；只声明属性、脚本、保存命令的端到端验证。
- 受限 DSH 工具内 \`open\` 仍不能启动子进程浏览器（沙箱限制）；需要在普通 Windows
  终端 / 开始菜单中使用。
- 后台完全遮挡时的立即自动播放未通过：等窗口回到前台才播放，前台冷启动已通过。
