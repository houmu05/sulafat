#Requires -Version 5.1
<#
.SYNOPSIS
Build, smoke-test and package the native Sulafat Windows x64 beta.

.DESCRIPTION
Builds the Rust + Bern mainline (lilt/), stages the native executable, the
companion CLI, bundled resources and documentation, runs an isolated smoke
test against that staged copy, then writes a portable ZIP and SHA-256 file.

The frozen Node/Edge preview is not involved.

.PARAMETER Version
Label of the release folder and archive. The application's own version comes
from lilt/Bern.toml.

.PARAMETER OutputDirectory
Where the package folder, ZIP and checksum are written (default artifacts/release).

.PARAMETER SkipTests
Skip the Rust library test suite. The Bern check and the staged smoke test
still run.
#>
[CmdletBinding()]
param(
  [string]$Version = '0.4.2-beta3',
  [string]$OutputDirectory,
  [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
# CLI state is UTF-8 JSON; decode native output as UTF-8 so ConvertFrom-Json works on non-UTF-8 consoles.
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$OutputEncoding = [Console]::OutputEncoding
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root 'artifacts\release' }
$lilt = Join-Path $root 'lilt'
$tools = Join-Path $root '.tools'
$buildDir = Join-Path $lilt 'target\bern\windows'
$packageName = "Sulafat-$Version-windows-x64"
$stage = Join-Path $OutputDirectory $packageName
$zip = Join-Path $OutputDirectory "$packageName.zip"
$checksum = "$zip.sha256"
$bernToml = Get-Content -LiteralPath (Join-Path $lilt 'Bern.toml') -Raw
$appVersion = [regex]::Match($bernToml, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $appVersion) { throw 'Could not read the application version from lilt/Bern.toml' }

foreach ($target in @($stage, $zip, $checksum)) {
  if (Test-Path -LiteralPath $target) { throw "Refusing to overwrite existing release: $target" }
}
foreach ($required in @(
  (Join-Path $root 'README.md'),
  (Join-Path $root 'docs\BETA-RELEASE.md'),
  (Join-Path $root 'licenses\Bern-LICENSE.txt'),
  (Join-Path $root 'LICENSE'),
  (Join-Path $lilt 'Bern.toml')
)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw "Missing build input: $required" }
}

function Write-Utf8([string]$Path, [string]$Text) {
  [IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding($false)))
}

function Read-State([string]$Cli) {
  $old = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try {
    $raw = (& $Cli state 2>$null | Out-String)
    if (-not $raw.Trim()) { return $null }
    return ($raw | ConvertFrom-Json).values
  } catch {
    return $null
  } finally {
    $ErrorActionPreference = $old
  }
}

function Invoke-Native([string]$Label, [scriptblock]$Block) {
  $old = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try { & $Block } finally { $ErrorActionPreference = $old }
  if ($LASTEXITCODE -ne 0) { throw "$Label failed with exit code $LASTEXITCODE" }
}

# Use the workspace-local toolchain when present; otherwise rely on PATH.
$env:PATH = $env:PATH.Replace('"', '')
$originalTemp = $env:TEMP
$originalTmp = $env:TMP
$localCargo = Join-Path $tools 'cargo\bin\cargo.exe'
if (Test-Path -LiteralPath $localCargo -PathType Leaf) {
  $env:RUSTUP_HOME = Join-Path $tools 'rustup'
  $env:CARGO_HOME = Join-Path $tools 'cargo'
  $env:TEMP = Join-Path $tools 'tmp'
  $env:TMP = Join-Path $tools 'tmp'
  # The workspace-local registry cache is complete for a locked build; staying
  # offline also avoids schannel credential failures inside restricted shells.
  if (-not $env:CARGO_NET_OFFLINE) { $env:CARGO_NET_OFFLINE = 'true' }
  New-Item -ItemType Directory -Path $env:TEMP -Force | Out-Null
  $env:PATH = $env:PATH + ';' + (Join-Path $tools 'cargo\bin') + ';' + (Join-Path $tools 'bern-cli')
}
$cargo = (Get-Command cargo -ErrorAction Stop).Source
$localBern = Join-Path $tools 'bern-cli\bern.exe'
if (Test-Path -LiteralPath $localBern -PathType Leaf) { $bern = $localBern }
else { $bern = (Get-Command bern -ErrorAction Stop).Source }

# Bern's Windows build regenerates its C++ runtime and then calls cargo for the
# glue before MSBuild. A thin cargo shim first on PATH applies the rounded
# flyout-presenter patch after generation and before compilation; the tests
# and metadata calls below keep using the real $cargo directly.
$shimDir = Join-Path $lilt 'target\bern\win-shim'
New-Item -ItemType Directory -Path $shimDir -Force | Out-Null
& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --edition 2021 -O (Join-Path $root 'scripts\windows-cargo-shim.rs') -o (Join-Path $shimDir 'cargo.exe')
if ($LASTEXITCODE -ne 0) { throw 'Could not build the Windows cargo shim' }
$env:LILT_REAL_CARGO = $cargo
$env:PATH = $shimDir + ';' + $env:PATH

New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$work = Join-Path $OutputDirectory ('.build-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null

Write-Host '==> Native toolchain'
& $cargo --version
& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --version
& $bern --version

Push-Location $lilt
try {
  if (-not $SkipTests) {
    Write-Host '==> Rust tests (domain, audio, lua, backend, core, protocol)'
    Invoke-Native 'Rust tests' { & $cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-backend -p lilt-core -p lilt-protocol 2>&1 | Out-Host }
  }
  Write-Host '==> Bern check (windows)'
  Invoke-Native 'bern check' { & $bern check --target windows 2>&1 | Out-Host }
  Write-Host '==> Bern build --target windows --release'
  Invoke-Native 'bern build' { & $bern build --target windows --release 2>&1 | Out-Host }
} finally {
  Pop-Location
}

try {
  Write-Host '==> Staging portable package'
  New-Item -ItemType Directory -Path $stage -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $stage 'bin') -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $stage 'skills\lilt') -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $stage 'docs') -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $stage 'licenses') -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $stage 'tools') -Force | Out-Null

  $appExe = Join-Path $buildDir 'Lilt\lilt.exe'
  if (-not (Test-Path -LiteralPath $appExe -PathType Leaf)) { throw "Native app was not built: $appExe" }
  Copy-Item -LiteralPath $appExe -Destination $stage
  foreach ($name in @('msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll')) {
    $dll = Join-Path $buildDir "Lilt\$name"
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) { throw "Missing runtime DLL: $dll" }
    Copy-Item -LiteralPath $dll -Destination $stage
  }
  Copy-Item -LiteralPath (Join-Path $buildDir 'Lilt\resources') -Destination (Join-Path $stage 'resources') -Recurse

  Copy-Item -LiteralPath (Join-Path $buildDir 'bin\lilt.exe') -Destination (Join-Path $stage 'bin\lilt.exe')
  foreach ($name in @('vcruntime140.dll', 'vcruntime140_1.dll')) {
    Copy-Item -LiteralPath (Join-Path $buildDir "bin\$name") -Destination (Join-Path $stage "bin\$name")
  }
  Copy-Item -LiteralPath (Join-Path $buildDir 'skills\lilt\SKILL.md') -Destination (Join-Path $stage 'skills\lilt\SKILL.md')

  Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination (Join-Path $stage 'README.md')
  Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $stage 'LICENSE')
  Copy-Item -LiteralPath (Join-Path $root 'docs\BETA-RELEASE.md') -Destination (Join-Path $stage 'docs\BETA-RELEASE.md')
  Copy-Item -LiteralPath (Join-Path $root 'docs\ARCHITECTURE.md') -Destination (Join-Path $stage 'docs\ARCHITECTURE.md')
  Copy-Item -LiteralPath (Join-Path $root 'docs\LAZER-LUA-REFERENCE.md') -Destination (Join-Path $stage 'docs\LAZER-LUA-REFERENCE.md')
  Copy-Item -LiteralPath (Join-Path $root 'docs\HISTORY.md') -Destination (Join-Path $stage 'docs\HISTORY.md')
  Copy-Item -LiteralPath (Join-Path $root 'docs\UI-UX-PLAN.md') -Destination (Join-Path $stage 'docs\UI-UX-PLAN.md')
  Copy-Item -LiteralPath (Join-Path $root 'docs\PLUGINS-NETEASE.md') -Destination (Join-Path $stage 'docs\PLUGINS-NETEASE.md')
  Copy-Item -LiteralPath (Join-Path $root 'scripts\install-lazer-netease.ps1') -Destination (Join-Path $stage 'tools\install-lazer-netease.ps1')
  Copy-Item -LiteralPath (Join-Path $root 'examples') -Destination (Join-Path $stage 'examples') -Recurse
  foreach ($license in Get-ChildItem -LiteralPath (Join-Path $root 'licenses') -File) {
    Copy-Item -LiteralPath $license.FullName -Destination (Join-Path $stage 'licenses')
  }

  Write-Host '==> Third-party notices'
  $oldErrorAction = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try {
    $metadataRaw = (& $cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc --manifest-path (Join-Path $lilt 'Cargo.toml') 2>$null | Out-String)
  } finally {
    $ErrorActionPreference = $oldErrorAction
  }
  if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed with exit code $LASTEXITCODE" }
  $metadata = $metadataRaw | ConvertFrom-Json
  $notice = New-Object System.Text.StringBuilder
  [void]$notice.AppendLine('# Third-party notices — Sulafat / 天琴')
  [void]$notice.AppendLine('')
  [void]$notice.AppendLine('Sulafat statically links the packages below (resolved from `Cargo.lock`).')
  [void]$notice.AppendLine('Sulafat''s own workspace packages are licensed under GPL-3.0-or-later (either version 3 of the License, or, at your option, any later version); see `LICENSE`.')
  [void]$notice.AppendLine('Third-party packages retain the licenses reported by Cargo; their full license')
  [void]$notice.AppendLine('texts are published with each crate. `licenses/` holds the Bern runtime license')
  [void]$notice.AppendLine('and the Fluent icon font license.')
  [void]$notice.AppendLine('The bundled `msvcp140.dll`, `vcruntime140.dll` and `vcruntime140_1.dll`')
  [void]$notice.AppendLine('come from the Microsoft Visual C++ Redistributable and remain under Microsoft''s terms.')
  [void]$notice.AppendLine('')
  [void]$notice.AppendLine('| Crate | Version | License | Repository |')
  [void]$notice.AppendLine('| --- | --- | --- | --- |')
  foreach ($pkg in ($metadata.packages | Sort-Object name, version)) {
    $license = if ($pkg.license) { $pkg.license } else { 'see package metadata' }
    $repository = if ($pkg.repository) { $pkg.repository } else { '' }
    [void]$notice.AppendLine("| $($pkg.name) | $($pkg.version) | $license | $repository |")
  }
  Write-Utf8 (Join-Path $stage 'THIRD-PARTY-NOTICES.md') $notice.ToString()

  $usage = @'
Sulafat / 天琴 — Windows x64 免安装测试版（原生）

启动
1. 先完整解压 ZIP，不要在压缩包里直接运行。
2. 双击 lilt.exe。首次启动会扫描当前用户的 Music 文件夹；
   也可以在「设置 → 存储」里指定其他文件夹。
3. 需要 Windows 10 2004 或更新版本（x64）。运行库已随包附带，无需另装 Node.js、浏览器或 WebView。

能做什么
- 本地曲库：扫描 FLAC / MP3 / M4A / AAC / OGG / Opus / WAV，按拼音首字母与全拼搜索，分页浏览。
- 首页：推荐主推专辑、每日推荐（按日期从本地曲库挑选 8 首）、最近播放、本地专辑卡片。
- 搜索：一个搜索入口同时查本地曲库与所有声明 search 能力的在线 Lua 网关（不联网时只显示本地结果）；歌曲 / 专辑 / 艺术家 / 来源 / 在线 分类；本地支持拼音首字母与全拼。音乐库：本地音乐 / 我喜欢 / 专辑 / 艺术家，可排序。
- 专辑详情与艺术家详情：封面、曲目排序、格式/时长等信息、该艺术家的专辑与歌曲。
- 专辑与封面：从音频标签读取内嵌封面并缓存；封面原图存在数据目录 covers。
- 正在播放：大封面、歌曲/专辑信息、逐行同步歌词（内嵌歌词或同名 .lrc）、进度与音量；**强调色跟随当前专辑封面动态变化**。
- 歌单：新建、重命名、删除、播放、添加当前播放、移除、上移/下移曲序。
- 播放队列：底部栏右侧按钮展开/收起；排序、上移/下移、移除、点击播放。
- 播放：列表循环 / 单曲循环 / 随机播放 / 顺序播放；自动接续下一首。
- 界面：Sulafat 深墨与暖白浅色双外观（默认跟随系统，可在设置中手动选择并记住）；左侧导航、内容区、底部常驻播放栏与右侧队列抽屉；侧栏只保留 Sulafat 字标，主界面不再有本地优先徽标；按钮、分类、排序、外观 Picker 均为圆角胶囊；底栏音量是填满 Bern flyout 可用宽度的横向弹出卡。设置总览采用两列图标卡片与当前专辑色区。
- Lua 插件：设置页有 Lua 总开关、每个插件的单独启停开关、插件目录与重新加载，以及 Lua 控制台；启用后校验 Lazer 风格清单并在独立 Luau 沙箱中调用 describe，列出本地插件（名称、版本、权限、describe 结果）。插件不随应用分发，需自行复制到插件目录。
  运行时实现了 Lazer 风格核心（call 契约、包内 require、只读资源、隔离存储、执行预算与 VM 重建、离线 host 与受限 HTTPS，以及 AES/RSA 签名子集）；不实现 ZIP 安装。示例插件在 examples\plugins。
  共享 Rust 后端由 GUI 与生成的 CLI 共同调用；Snapshot 带 backend_revision，后端每次变更发布会发送修订号事件。
- 网易云音乐：网关插件（sulafat.netease）位于独立的 Sulafat Lua 插件仓库，不随本包分发；安装并启用 Lua 插件后，单一搜索会自动查询声明 search 能力的 Lua 网关。Lua 关闭时不会联网。设置→账户提供 Cookie 登录（输入遮罩、提交清空；本轮未用真实账号回归）。Windows 上 host.http 可用；Android/Linux 的 HTTP 传输尚未实现，在线搜索会报不可用。

常用命令行（在包根目录）
  bin\lilt.exe state                         查看引擎状态（JSON）
  bin\lilt.exe lilt play-first               从第一首开始播放
  bin\lilt.exe lilt play-track --id <曲目id>
  bin\lilt.exe lilt play-album --album <专辑名>
  bin\lilt.exe lilt go --page Library        切换到音乐库页
  bin\lilt.exe lilt create-playlist --name "夜色收藏"
  bin\lilt.exe lilt open-album --album "BOOTLEG"
  bin\lilt.exe lilt toggle-favorite --id <曲目id>
  bin\lilt.exe ui inspect                    列出已挂载的原生控件
  bin\lilt.exe ui activate --target <控件>   触发原生控件
  完整命令与 AI 用法见 skills\lilt\SKILL.md。

数据与隐私
设置、收藏、歌单、最近播放与音量（state.json）、Lua 开关、封面缓存与插件保存在 %LOCALAPPDATA%\Lilt（可用 LILT_DATA_DIR 重定向）。
应用不启动本地网络服务、不上传曲库、没有遥测。启用 Lua 并使用网易云插件时会按插件清单的白名单 HTTPS 主机联网；账号 Cookie 只交给插件自己的隔离 storage，不写入快照/日志，也不会从 Lazer 自动迁移。

测试版边界
- 本地曲库/封面/歌词 + 用户自行安装的网易云 Lua 网关提供的搜索、按会员等级封顶的音质缓存播放（默认最高按账号等级：普通→较高、VIP→无损、SVIP→Hi-Res）、歌词与 Cookie 登录入口；真实 VIP/SVIP 提升与扫码/密码登录、歌单写入、在线补全尚未接入或未实测。
- Lua 是 Lazer 风格核心子集（使用 Luau，非 Lazer 的 Lua 5.3 实现），不支持 ZIP 安装、文件沙箱、socket/WebSocket/timer/player/UI；不能称为完整 Lazer 兼容。
- 网易云 Lua 插件不随包分发，需从独立的 Sulafat Lua 插件仓库获取并复制到插件目录；包内仅带 examples\plugins 示例插件与说明。
- 浅色/深色 + 跟随系统（默认），动态专辑强调色对两种外观分别校正对比度；系统字体；未提供手动封面/歌词匹配。
- 搜索框仍是 Bern 0.7.4 TextInput 的原生默认小圆角（该版本没有圆角属性），其它 Picker/按钮圆角已补齐。
- 本 ZIP 为免安装便携版，不使用安装器；安装版请使用发行页的 setup.exe。删除整个文件夹即可卸载便携版，用户数据需要时手动删除 %LOCALAPPDATA%\Lilt。
- 这是测试版，不是正式稳定版。

许可证
Sulafat / 天琴原创代码与文档采用 GPL-3.0-or-later（GNU 通用公共许可证第 3 版，或按你的选择任何后续版本）发布；完整条款见包根目录 LICENSE。
Bern 运行时、Fluent 图标字体、字体、Windows 运行库及其它第三方组件保持各自许可，详见 THIRD-PARTY-NOTICES.md 与 licenses/。
'@
  Write-Utf8 (Join-Path $stage '使用说明.txt') ($usage -replace "`r?`n", "`r`n")

  $exeHash = (Get-FileHash -LiteralPath (Join-Path $stage 'lilt.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
  $gitCommit = ''
  try { $gitCommit = (& git -C $root rev-parse --short HEAD 2>$null | Out-String).Trim() } catch { }
  $info = [ordered]@{
    product = 'Sulafat / 天琴'
    version = $Version
    appVersion = $appVersion
    platform = 'windows'
    architecture = 'x64'
    kind = 'portable-beta'
    license = 'GPL-3.0-or-later'
    ui = 'Rust + Bern 0.7.4 (WinUI 3 / XAML Islands)'
    builtAt = [DateTime]::UtcNow.ToString('o')
    rustc = ((& (Join-Path (Split-Path -Parent $cargo) 'rustc.exe') --version) | Out-String).Trim()
    bern = ((& $bern --version) | Out-String).Trim()
    sourceCommit = $gitCommit
    executable = 'lilt.exe'
    executableSha256 = $exeHash
    minimumWindows = '10.0.19041.0'
  }
  Write-Utf8 (Join-Path $stage 'BUILD-INFO.json') (($info | ConvertTo-Json) + "`n")

  Write-Host '==> Isolated smoke test of the staged package'
  $saved = @{}
  foreach ($name in @('LILT_DATA_DIR', 'LILT_LIBRARY_DIR', 'LILT_NO_AUTOSCAN', 'BERN_APPEARANCE', 'TEMP', 'TMP', 'BERN_IPC_DIR')) {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
  }
  $proc = $null
  $smokeRun = $null
  try {
    $env:BERN_APPEARANCE = 'dark'
    # The build uses a long workspace-local TEMP for Cargo; the app's IPC
    # socket is derived from TEMP on Windows and must stay under 100 bytes.
    $env:TEMP = $originalTemp
    $env:TMP = $originalTmp
    Remove-Item -LiteralPath 'Env:BERN_IPC_DIR' -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath 'Env:LILT_NO_AUTOSCAN' -ErrorAction SilentlyContinue

    # WinUI / Bern 100-byte path limit: the app exe, CLI, data dir, fixture
    # library and TEMP must all live under a short ASCII path. Keep the smoke
    # copy and its data/library under the short temp directory, never under
    # the workspace artifacts directory.
    $smokeRun = Join-Path $env:TEMP ('Sulafat-smoke-' + [Guid]::NewGuid().ToString('N').Substring(0, 10))
    Copy-Item -LiteralPath $stage -Destination $smokeRun -Recurse
    $smokeLibrary = Join-Path $smokeRun 'library'
    $smokeData = Join-Path $smokeRun 'data'
    New-Item -ItemType Directory -Path $smokeLibrary -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $smokeData 'plugins\sulafat-example') -Force | Out-Null
    Get-ChildItem -LiteralPath (Join-Path $lilt 'fixtures\music') -Filter '*.wav' |
      ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $smokeLibrary }
    Copy-Item -Path (Join-Path $root 'examples\plugins\sulafat-example\*') -Destination (Join-Path $smokeData 'plugins\sulafat-example') -Force
    $env:LILT_DATA_DIR = $smokeData
    $env:LILT_LIBRARY_DIR = $smokeLibrary
    $smokeExe = Join-Path $smokeRun 'lilt.exe'
    $cli = Join-Path $smokeRun 'bin\lilt.exe'
    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $smokeExe
    $startInfo.WorkingDirectory = $smokeRun
    # UseShellExecute=false starts the freshly built executable directly and
    # avoids an "Open File - Security Warning" prompt blocking automation.
    $startInfo.UseShellExecute = $false
    $proc = [System.Diagnostics.Process]::Start($startInfo)
    $state = $null
    for ($i = 0; $i -lt 80; $i++) {
      Start-Sleep -Milliseconds 400
      $state = Read-State $cli
      if ($state -and ($state.library_count -like '3 *') -and (-not $state.scanning)) { break }
    }
    if (-not $state -or ($state.library_count -notlike '3 *')) { throw "Packaged app did not scan its isolated fixture library (last state: $state)" }
    if ([int]$state.backend_revision -le 0) { throw 'Packaged app did not publish a backend snapshot revision' }

    Invoke-Native 'packaged play-first' { & $cli lilt play-first 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 1200
    $first = Read-State $cli
    if (-not $first.playing) { throw 'Packaged app did not start playback' }
    if ([int]$first.progress -le 0) { throw 'Packaged app playback position did not advance' }
    Start-Sleep -Milliseconds 800
    $second = Read-State $cli
    if ([int]$second.progress -le [int]$first.progress) { throw 'Packaged app playback position stalled' }

    Invoke-Native 'packaged ui activate bar_pause' { & $cli ui activate --target player_bar.bar_pause 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 500
    $paused = Read-State $cli
    if ($paused.playing) { throw 'Packaged app did not pause through the native control' }
    Invoke-Native 'packaged ui activate bar_play' { & $cli ui activate --target player_bar.bar_play 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 800
    $resumed = Read-State $cli
    if (-not $resumed.playing) { throw 'Packaged app did not resume through the native control' }

    Invoke-Native 'packaged mode cycle to shuffle' { & $cli lilt cycle-mode 2>&1 | Out-Null; & $cli lilt cycle-mode 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 300
    $shuffle = Read-State $cli
    if ($shuffle.play_mode -ne 'Shuffle' -or $shuffle.mode_label -ne '随机播放') {
      throw "Packaged app did not expose shuffle mode after two cycles: mode=$($shuffle.play_mode) label=$($shuffle.mode_label)"
    }

    Invoke-Native 'packaged lua enable' { & $cli lilt set-lua --enabled true 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 500
    $lua = Read-State $cli
    if (-not $lua.lua_enabled) { throw 'Packaged app did not enable the Lua plugin switch' }
    if (-not $lua.has_plugins -or $lua.plugins.Count -lt 1) { throw 'Packaged app did not list the example Lua plugin' }
    if (-not $lua.plugins[0].ok -or $lua.plugins[0].name -ne 'Sulafat 示例插件') { throw "Packaged Lua plugin describe failed: $($lua.plugins[0] | ConvertTo-Json -Compress)" }
    Invoke-Native 'packaged lua disable' { & $cli lilt set-lua --enabled false 2>&1 | Out-Null }
    Start-Sleep -Milliseconds 300
    $luaOff = Read-State $cli
    if ($luaOff.lua_enabled -or $luaOff.has_plugins) { throw 'Packaged app did not clear the Lua plugin list when disabled' }

    $shot = Join-Path $smokeRun 'smoke-window.png'
    Invoke-Native 'packaged window screenshot' { & $cli window screenshot --output $shot 2>&1 | Out-Null }
    if (-not (Test-Path -LiteralPath $shot) -or (Get-Item -LiteralPath $shot).Length -lt 5000) {
      throw 'Packaged app did not produce a window screenshot'
    }
    $smokeEvidence = Join-Path $OutputDirectory "smoke-$Version.png"
    Copy-Item -LiteralPath $shot -Destination $smokeEvidence -Force
    Write-Host ("    scanned={0}; playing={1}->{2}; paused={3}; resumed={4}; lua={5}; screenshot={6} bytes" -f $state.library_count, $first.position_label, $second.position_label, (-not $paused.playing), $resumed.playing, $lua.plugins[0].status, (Get-Item -LiteralPath $shot).Length)
  } finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 300
    if ($smokeRun -and (Test-Path -LiteralPath $smokeRun)) { Remove-Item -LiteralPath $smokeRun -Recurse -Force -ErrorAction SilentlyContinue }
    foreach ($name in $saved.Keys) {
      if ($null -eq $saved[$name] -or $saved[$name] -eq '') {
        Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
      } else {
        Set-Item -LiteralPath "Env:$name" -Value $saved[$name]
      }
    }
  }

  Write-Host '==> Creating ZIP and checksum'
  Compress-Archive -LiteralPath $stage -DestinationPath $zip -CompressionLevel Optimal
  $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
  Write-Utf8 $checksum "$hash  $packageName.zip`n"

  [PSCustomObject]@{
    ok = $true
    product = 'Sulafat / 天琴'
    version = $Version
    stage = $stage
    zip = $zip
    checksum = $checksum
    sha256 = $hash
    zipBytes = (Get-Item -LiteralPath $zip).Length
    tests = if ($SkipTests) { 'skipped' } else { 'passed' }
    smokeTest = 'passed; isolated scan, playback progress, native pause/resume, shuffle mode state, Lua plugin list on/off, screenshot'
  } | ConvertTo-Json
} finally {
  if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
