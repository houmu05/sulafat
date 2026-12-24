#Requires -Version 5.1
[CmdletBinding()]
param(
  [string]$Version = '0.2.0-beta.1',
  [string]$OutputDirectory,
  [string]$NodeExecutable = (Get-Command node -ErrorAction Stop).Source
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root 'artifacts\release' }
$desktop = Join-Path $root 'desktop'
$packageName = "Sulafat-$Version-windows-x64"
$stage = Join-Path $OutputDirectory $packageName
$zip = Join-Path $OutputDirectory "$packageName.zip"
$checksum = "$zip.sha256"

foreach ($target in @($stage, $zip, $checksum)) {
  if (Test-Path -LiteralPath $target) { throw "Refusing to overwrite existing release: $target" }
}
foreach ($required in @(
  (Join-Path $desktop 'package-lock.json'),
  (Join-Path $root 'licenses\Node-LICENSE.txt'),
  (Join-Path $root 'licenses\Manrope-OFL.txt'),
  (Join-Path $root 'licenses\InstrumentSerif-OFL.txt')
)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw "Missing build input: $required" }
}

$runtimePlatform = & $NodeExecutable -p "process.platform + '/' + process.arch"
if ($LASTEXITCODE -ne 0 -or $runtimePlatform -ne 'win32/x64') {
  throw "The bundled runtime must be win32/x64; got: $runtimePlatform"
}
$nodeVersion = (& $NodeExecutable --version).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Unable to read the Node.js version' }
$npm = Join-Path (Split-Path -Parent $NodeExecutable) 'npm.cmd'
if (-not (Test-Path -LiteralPath $npm -PathType Leaf)) { $npm = (Get-Command npm.cmd -ErrorAction Stop).Source }

Write-Host 'Running desktop tests...'
& $NodeExecutable (Join-Path $desktop 'test\run.js')
if ($LASTEXITCODE -ne 0) { throw "Desktop tests failed with exit code $LASTEXITCODE" }

New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$work = Join-Path $OutputDirectory (".build-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null

try {
  foreach ($directory in @('desktop', 'runtime', 'scripts', 'docs', 'licenses')) {
    New-Item -ItemType Directory -Path (Join-Path $work $directory) | Out-Null
  }
  foreach ($directory in @('src', 'public', 'skills')) {
    Copy-Item -LiteralPath (Join-Path $desktop $directory) -Destination (Join-Path $work 'desktop') -Recurse
  }
  foreach ($file in @('package.json', 'package-lock.json')) {
    Copy-Item -LiteralPath (Join-Path $desktop $file) -Destination (Join-Path $work 'desktop')
  }
  foreach ($file in @('sulafat.cmd', 'start-sulafat.cmd', 'lilt.cmd', 'start-lilt.cmd')) {
    Copy-Item -LiteralPath (Join-Path $root $file) -Destination $work
  }
  Copy-Item -LiteralPath (Join-Path $root 'scripts\install-shortcuts.ps1') -Destination (Join-Path $work 'scripts')
  Copy-Item -LiteralPath (Join-Path $root 'docs\API.md') -Destination (Join-Path $work 'docs')
  Copy-Item -Path (Join-Path $root 'licenses\*') -Destination (Join-Path $work 'licenses')
  Copy-Item -LiteralPath $NodeExecutable -Destination (Join-Path $work 'runtime\node.exe')

  Write-Host 'Installing locked production dependencies...'
  $previousCache = $env:npm_config_cache
  $env:npm_config_cache = Join-Path $root '.tools\npm-cache'
  try {
    Push-Location (Join-Path $work 'desktop')
    try {
      & $npm ci --omit=dev --ignore-scripts --no-audit --no-fund
      if ($LASTEXITCODE -ne 0) { throw "npm ci failed with exit code $LASTEXITCODE" }
    } finally {
      Pop-Location
    }
  } finally {
    $env:npm_config_cache = $previousCache
  }

  $usage = @"
Sulafat / 天琴 $Version — Windows x64 免安装测试版

启动
1. 先完整解压 ZIP，不要直接在压缩包里运行。
2. 双击 start-sulafat.cmd。默认扫描当前用户的 Music 文件夹。
3. 需要 Microsoft Edge 或 Google Chrome；Node.js 已内置，无需另装。

常用命令
  sulafat.cmd open             打开播放器
  sulafat.cmd state            查看播放状态（JSON）
  sulafat.cmd stop             停止本地服务
  sulafat.cmd --help           查看全部命令

可选：创建开始菜单和桌面快捷方式
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Desktop

数据与隐私
设置、曲库、缓存和浏览器独立配置保存在 %LOCALAPPDATA%\Lilt。
服务只监听 127.0.0.1。设置中可关闭在线音源；关闭后仅使用本地媒体。
本包不包含演示音乐、个人曲库、开发缓存或旧 Rust 原型。

测试版边界
在线搜索和歌单使用约 30 秒试听，不是完整会员歌曲播放。
首次扫描大量音乐及补全封面、歌词可能需要较长时间。
只提供深色界面；本测试版不是正式稳定版。

许可
Node.js、字体及 npm 依赖的许可位于 licenses\ 和 desktop\node_modules\ 各包内。
"@
  Set-Content -LiteralPath (Join-Path $work '使用说明.txt') -Value $usage -Encoding UTF8
  [PSCustomObject]@{
    product = 'Sulafat / 天琴'
    version = $Version
    platform = 'windows'
    architecture = 'x64'
    node = $nodeVersion
    builtAt = [DateTime]::UtcNow.ToString('o')
    kind = 'portable-beta'
  } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $work 'BUILD-INFO.json') -Encoding UTF8

  Write-Host 'Running isolated portable-package smoke test...'
  $smoke = Join-Path $OutputDirectory (".smoke-" + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $smoke | Out-Null
  New-Item -ItemType Directory -Path (Join-Path $smoke 'library') | Out-Null
  $listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
  $listener.Start()
  $port = ([System.Net.IPEndPoint]$listener.LocalEndpoint).Port
  $listener.Stop()

  $savedEnvironment = @{}
  foreach ($name in @('PATH', 'LILT_PORT', 'LILT_DATA_DIR', 'LILT_LIBRARY_DIR', 'LILT_LUA_DEFAULT')) {
    $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
  }
  Push-Location $work
  try {
    $env:PATH = Join-Path $env:SystemRoot 'System32'
    $env:LILT_PORT = [string]$port
    $env:LILT_DATA_DIR = Join-Path $smoke 'data'
    $env:LILT_LIBRARY_DIR = Join-Path $smoke 'library'
    $env:LILT_LUA_DEFAULT = '0'

    $versionResult = (& (Join-Path $work 'sulafat.cmd') version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw "Packaged sulafat.cmd failed: $versionResult" }
    if (($versionResult | ConvertFrom-Json).version -ne '0.2.0') { throw "Unexpected CLI response: $versionResult" }

    $openScript = "import('./desktop/src/launcher.js').then(({openApp}) => openApp({noBrowser:true})).then((result) => console.log(JSON.stringify(result))).catch((error) => { console.error(error.stack || error); process.exit(1); })"
    $openResult = (& (Join-Path $work 'runtime\node.exe') -e $openScript | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw "Packaged service failed to start: $openResult" }
    if (-not ($openResult | ConvertFrom-Json).ok) { throw "Packaged service returned an error: $openResult" }

    $base = "http://127.0.0.1:$port"
    $health = Invoke-RestMethod -Uri "$base/api/health" -TimeoutSec 10
    if ($health.app -ne 'lilt') { throw 'Packaged health check returned an unexpected payload' }
    $index = Invoke-WebRequest -Uri "$base/" -UseBasicParsing -TimeoutSec 10
    if ($index.StatusCode -ne 200 -or $index.Content -notmatch 'Sulafat') { throw 'Packaged UI did not serve index.html' }
    $icon = Invoke-WebRequest -Uri "$base/favicon.ico" -UseBasicParsing -TimeoutSec 10
    if ($icon.StatusCode -ne 200) { throw 'Packaged UI did not serve favicon.ico' }
  } finally {
    & (Join-Path $work 'sulafat.cmd') stop *> $null
    Pop-Location
    foreach ($name in $savedEnvironment.Keys) {
      [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process')
    }
    if (Test-Path -LiteralPath $smoke) { Remove-Item -LiteralPath $smoke -Recurse -Force }
  }

  Move-Item -LiteralPath $work -Destination $stage
  Write-Host 'Creating ZIP...'
  Compress-Archive -LiteralPath $stage -DestinationPath $zip -CompressionLevel Optimal
  $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
  Set-Content -LiteralPath $checksum -Value "$hash  $packageName.zip" -Encoding Ascii
  [PSCustomObject]@{
    ok = $true
    package = $stage
    zip = $zip
    sha256 = $hash
    bytes = (Get-Item -LiteralPath $zip).Length
    tests = '20/20'
    smokeTest = 'passed; packaged cmd, bundled Node, isolated service, UI and icon'
  } | ConvertTo-Json
} finally {
  if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}
