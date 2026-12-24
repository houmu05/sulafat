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
  [string]$Version = '0.2.0-beta.1',
  [string]$OutputDirectory,
  [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root 'artifacts\release' }
$lilt = Join-Path $root 'lilt'
$tools = Join-Path $root '.tools'
$buildDir = Join-Path $lilt 'target\bern\windows'
$packageName = "Sulafat-$Version-windows-x64"
$stage = Join-Path $OutputDirectory $packageName
$zip = Join-Path $OutputDirectory "$packageName.zip"
$checksum = "$zip.sha256"

foreach ($target in @($stage, $zip, $checksum)) {
  if (Test-Path -LiteralPath $target) { throw "Refusing to overwrite existing release: $target" }
}
foreach ($required in @(
  (Join-Path $root 'README.md'),
  (Join-Path $root 'docs\BETA-RELEASE.md'),
  (Join-Path $root 'licenses\Bern-LICENSE.txt'),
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
    Write-Host '==> Rust tests (domain, audio, lua, core, protocol)'
    Invoke-Native 'Rust tests' { & $cargo test --locked -p lilt-domain -p lilt-audio -p lilt-lua -p lilt-core -p lilt-protocol 2>&1 | Out-Host }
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
  Copy-Item -LiteralPath (Join-Path $root 'docs\BETA-RELEASE.md') -Destination (Join-Path $stage 'docs\BETA-RELEASE.md')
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
  [void]$notice.AppendLine('Sulafat statically links the Rust crates below (resolved from `Cargo.lock`).')
  [void]$notice.AppendLine('Their full license texts are published with each crate; `licenses/` holds the')
  [void]$notice.AppendLine('Bern runtime license and the Fluent icon font license.')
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
- 搜索：歌曲 / 专辑 / 艺术家 / 来源 分类；音乐库：本地音乐 / 我喜欢 / 专辑 / 艺术家，可排序（加入时间/歌曲名/歌手名/收藏时间）。
- 专辑详情与艺术家详情：封面、曲目排序、格式/时长等信息、该艺术家的专辑与歌曲。
- 专辑与封面：从音频标签读取内嵌封面并缓存；封面原图存在数据目录 covers。
- 正在播放：大封面、歌曲/专辑信息、逐行同步歌词（内嵌歌词或同名 .lrc）、进度与音量；**强调色跟随当前专辑封面动态变化**。
- 歌单：新建、重命名、删除、播放、添加当前播放、移除、上移/下移曲序。
- 播放队列：底部栏右侧按钮展开/收起；排序、上移/下移、移除、点击播放。
- 播放：列表循环 / 单曲循环 / 随机播放 / 顺序播放；自动接续下一首。
- 界面：Sulafat 深色设计（左侧导航 + 内容区 + 底部常驻播放栏 + 右侧队列抽屉），Sulafat V2 天琴座图标。
- Lua 插件：设置页有启用开关、插件目录与重新加载；启用后列出本地插件（名称、版本、权限、describe 结果）。
  测试版只做加载与展示，不提供在线搜索、歌词或音频。示例插件在 examples\plugins。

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
不做账号登录、不上传曲库、没有遥测；应用不启动本地网络服务。

测试版边界
- 只接入本地曲库、本地封面与本地歌词；在线音源、在线歌单与在线歌词/封面补全将在下一轮实现。
- Lua 插件在测试版中仅支持加载与清单展示（不提供音源、搜索或播放）。
- 固定深色主题 + 动态专辑强调色，使用系统字体；未提供浅色主题、手动封面/歌词匹配。
- 不使用 Windows 安装器（MSI）；删除整个文件夹即可卸载，用户数据需要时手动删除 %LOCALAPPDATA%\Lilt。
- 这是测试版，不是正式稳定版。
'@
  Write-Utf8 (Join-Path $stage '使用说明.txt') ($usage -replace "`r?`n", "`r`n")

  $exeHash = (Get-FileHash -LiteralPath (Join-Path $stage 'lilt.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
  $gitCommit = ''
  try { $gitCommit = (& git -C $root rev-parse --short HEAD 2>$null | Out-String).Trim() } catch { }
  $info = [ordered]@{
    product = 'Sulafat / 天琴'
    version = $Version
    appVersion = '0.2.0'
    platform = 'windows'
    architecture = 'x64'
    kind = 'portable-beta'
    ui = 'Rust + Bern 0.7.1 (WinUI 3 / XAML Islands)'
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
  $smoke = Join-Path $work 'smoke'
  New-Item -ItemType Directory -Path (Join-Path $smoke 'library') -Force | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $smoke 'data\plugins\sulafat-example') -Force | Out-Null
  Get-ChildItem -LiteralPath (Join-Path $lilt 'fixtures\music') -Filter '*.wav' |
    ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $smoke 'library') }
  Copy-Item -Path (Join-Path $root 'examples\plugins\sulafat-example\*') -Destination (Join-Path $smoke 'data\plugins\sulafat-example') -Force
  $saved = @{}
  foreach ($name in @('LILT_DATA_DIR', 'LILT_LIBRARY_DIR', 'LILT_NO_AUTOSCAN', 'BERN_APPEARANCE', 'TEMP', 'TMP', 'BERN_IPC_DIR')) {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
  }
  $proc = $null
  try {
    $env:LILT_DATA_DIR = Join-Path $smoke 'data'
    $env:LILT_LIBRARY_DIR = Join-Path $smoke 'library'
    $env:BERN_APPEARANCE = 'dark'
    # The build uses a long workspace-local TEMP for Cargo; the app's IPC
    # socket is derived from TEMP on Windows and must stay under 100 bytes.
    $env:TEMP = $originalTemp
    $env:TMP = $originalTmp
    [Environment]::SetEnvironmentVariable('BERN_IPC_DIR', $null, 'Process')
    [Environment]::SetEnvironmentVariable('LILT_NO_AUTOSCAN', $null, 'Process')

    $cli = Join-Path $stage 'bin\lilt.exe'
    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = Join-Path $stage 'lilt.exe'
    $startInfo.WorkingDirectory = $stage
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

    $shot = Join-Path $smoke 'smoke-window.png'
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
    foreach ($name in $saved.Keys) {
      [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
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
    smokeTest = 'passed; isolated scan, playback progress, native pause/resume, Lua plugin list on/off, screenshot'
  } | ConvertTo-Json
} finally {
  if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
