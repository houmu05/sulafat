# Sulafat / 天琴 0.3.1 — 多平台原生测试版验证记录

- 发行标签：`v0.3.1`（指向提交 `7c0e037`）
- 应用版本：`0.3.1`（[`lilt/Bern.toml`](../lilt/Bern.toml)）
- 平台：Windows x64、Linux x86_64/arm64、Android arm64（GitHub Actions 三平台 CI 构建）
- 工具链：rustc 1.100.1、cargo 1.100.1、Bern 0.7.1
- 发布：2026-12-25（Asia/Shanghai），GitHub Release “Sulafat 0.3.1 (multi-platform beta)”（prerelease）
- 上一份 `0.3.0-beta.3` 记录：[BETA-RELEASE-0.3.0-beta.3.md](BETA-RELEASE-0.3.0-beta.3.md)；更早归档见 [beta.2](BETA-RELEASE-0.3.0-beta.2.md)、[beta.1](BETA-RELEASE-0.3.0-beta.1.md)、[0.2.0-beta.1](BETA-RELEASE-0.2.0-beta.1.md)

## 1. 相对 0.3.0-beta.3 的新增

- **浅色/深色外观**：默认跟随系统，可在设置手动切换并持久化（`appearance`）；暖白与深墨两套样式；专辑强调色用于侧栏选中与设置图标块；Lazer 风格两列设置总览。搜索框仍为 Bern 原生小圆角（Bern 0.7.1 无该属性，用户决定不引入仅 WinUI 的原生视图）。
- **正在播放页重构与底栏封面入口**：封面模糊铺底双栏舞台、无卡片九行歌词、空态与底栏贴底修复；底栏当前曲目封面可进入正在播放页。设计与验收见 [`UI-UX-PLAN.md`](UI-UX-PLAN.md) §8。
- **Android 竖屏（compact）UI**：`[layouts] compact_below = 900`；手机走 `mobile_shell`（五 tab 底栏、迷你播放条、`BottomSheet` 队列），各页均有 compact 变体；桌面路径的控件 id 与动作不变。设计与验证边界见 [`UI-UX-PLAN.md`](UI-UX-PLAN.md) §9。
- **Android 共享存储去硬编码**：数据目录改用 `external_files_dir()/lilt`；默认音乐文件夹 `/storage/emulated/0/Music`；上次扫描文件夹持久化；新增 `grant_storage` 命令与设置→存储“前往授权”入口（`all_files_access = true`）；设置文案改用 `platform_label` 与运行时 `data_dir`。
- **Android 启动崩溃修复链**（beta.5→beta.6 已发布，随本版本延续）：`cxx_runtime = true` 使 APK 携带 `libc++_shared.so`，CI 增加 DT_NEEDED 闭包检查。
- **许可证**：tag 时点项目原创代码与文档为 GPL-3.0-only（根 `LICENSE`、Cargo 元数据、发行脚本同步）；同日工作树已改为 **GPL-3.0-or-later**，已发布资产未回写。
- **UI 文案**：移除首页底部面板的产品描述段（`7c0e037`）。设置→关于页的精简与**检查更新**按钮在 `678ea61` 实现，**不在本版本**，随 v0.3.2 发布。

## 2. 自动化与构建（tag 时点）

- `cargo fmt --all --check` 通过；`cargo test --locked` **64 passed / 2 ignored live**（lua 49+1、backend 7、core 2、audio 3、domain 3；`678ea61` 起为 66 passed）。
- `bern check`：windows 与 android 均 **23 components / 1 window**。
- CI「Multi-platform beta packages」：首次 run `51766582416` success（tag 误指 `fab7c3e`）；tag 重指后 run `51768771281` success，release 资产以 `--clobber` 覆盖。CI 含 Rust 单元测试、`bern check`、三平台 release 打包、随包 CLI `--help` 二进制冒烟与 APK 原生库 DT_NEEDED 回归守卫。

## 3. 发行产物（19 个资产 + SHA256SUMS.txt 汇总）

| 文件 | 大小（字节） |
| --- | --- |
| Sulafat-0.3.1-windows-x64.zip | 6,149,705 |
| Sulafat-0.3.1-windows-x64-setup.exe | 4,716,544 |
| Sulafat-0.3.1-android-arm64.apk | 10,408,621 |
| Sulafat-0.3.1-linux-x86_64.tar.gz / .deb / .flatpak | 5,888,014 / 4,783,688 / 4,243,464 |
| Sulafat-0.3.1-linux-arm64.tar.gz / .deb / .flatpak | 5,524,823 / 4,507,628 / 3,768,496 |

每个文件另附 `.sha256`。

## 4. 已知限制 / 未验证

- **Android APK 为 debug 签名**：与后续 release 签名不互通，升级到 v0.3.2（首个 release 签名版）时需**最后一次**卸载重装；此后同密钥版本可直接覆盖安装。发布密钥（PKCS12，证书 SHA-256 指纹 `7abfdce0…9d6ae1a4`）存于 GitHub Secrets 与本机 `sulafat-keystore/` 目录，**丢失即无法再发布可覆盖升级的更新，务必备份**。
- **竖屏 UI 无真机实拍**：compact 分支仅通过 `bern check` 编译校验；BottomSheet 手感、系统返回、授权跳转回流待真机确认。
- 本轮发布为 CI 构建，未附新的原生 GUI 截图；Windows 桌面路径的实拍证据沿用 2026-12-25 工作树各目录（`artifacts/native-ui-theme-20261225/`、`artifacts/native-now-playing-20261225/`）。
- 在线能力边界与 beta.3 相同：网易云 Cookie 登录未用真实账号回归；无 ZIP 插件安装器；无自动更新安装（检查更新按钮 v0.3.2 起才有，且只提示不安装）。
- Windows 未做代码签名/SmartScreen 处理；MSI/setup.exe 未签名。
