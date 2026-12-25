#Requires -Version 5.1
<#
.SYNOPSIS
Install the locally present Lazer NetEase plugin into Sulafat's plugin folder.

.DESCRIPTION
Copies only plugin code and text resources from an existing local Lazer
installation. It never copies Lazer's lua_plugin_data (cookies/settings) and
does not download the closed-source plugin. The plugin itself is not included
in Sulafat packages.
#>
[CmdletBinding()]
param(
  [string]$Source,
  [string]$DataDir
)

$ErrorActionPreference = 'Stop'
if (-not $Source) {
  $Source = Join-Path $env:APPDATA 'dev.naominet\lazer_nextgen\lua_plugins\lazer.netease'
}
if (-not $DataDir) {
  if ($env:LILT_DATA_DIR) { $DataDir = $env:LILT_DATA_DIR }
  else { $DataDir = Join-Path $env:LOCALAPPDATA 'Lilt' }
}
if (-not (Test-Path -LiteralPath (Join-Path $Source 'manifest.json') -PathType Leaf)) {
  throw "No installed Lazer NetEase plugin found at $Source"
}
New-Item -ItemType Directory -Path (Join-Path $DataDir 'plugins') -Force | Out-Null
$pluginsDir = Join-Path $DataDir 'plugins'
$destination = Join-Path $pluginsDir 'lazer.netease'
$stage = Join-Path $pluginsDir ('.install-lazer-netease-' + [Guid]::NewGuid().ToString('N'))
$backup = $null
$allowedExtensions = @('.lua', '.json', '.md', '.txt', '.html', '.css', '.js', '.svg')

try {
  New-Item -ItemType Directory -Path $stage -Force | Out-Null
  $copied = 0
  Get-ChildItem -LiteralPath $Source -Recurse -File -Force | ForEach-Object {
    $relative = $_.FullName.Substring($Source.Length + 1)
    $segments = $relative -split '[\\/]'
    if ($segments | Where-Object { $_ -eq '__MACOSX' -or $_ -eq '.DS_Store' -or $_ -eq 'Thumbs.db' }) {
      return
    }
    $extension = [IO.Path]::GetExtension($_.Name).ToLowerInvariant()
    $isRootLicense = ($segments.Count -eq 1 -and $_.Name -eq 'LICENSE')
    if ($allowedExtensions -notcontains $extension -and -not $isRootLicense) { return }
    $target = Join-Path $stage $relative
    $targetDir = Split-Path -Parent $target
    if (-not (Test-Path -LiteralPath $targetDir)) {
      New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
    }
    Copy-Item -LiteralPath $_.FullName -Destination $target -Force
    $copied += 1
  }
  $manifest = Get-Content -LiteralPath (Join-Path $stage 'manifest.json') -Raw -Encoding UTF8 | ConvertFrom-Json
  $entry = if ($manifest.entry) { [string]$manifest.entry } else { 'main.lua' }
  if (-not (Test-Path -LiteralPath (Join-Path $stage $entry) -PathType Leaf)) {
    throw "Copied plugin has no entry file: $entry"
  }

  if (Test-Path -LiteralPath $destination) {
    $backup = "$destination.bak-" + [Guid]::NewGuid().ToString('N')
    Move-Item -LiteralPath $destination -Destination $backup
  }
  try {
    Move-Item -LiteralPath $stage -Destination $destination
    if ($backup -and (Test-Path -LiteralPath $backup)) {
      Remove-Item -LiteralPath $backup -Recurse -Force
    }
  } catch {
    if (Test-Path -LiteralPath $destination) {
      Remove-Item -LiteralPath $destination -Recurse -Force
    }
    if ($backup -and (Test-Path -LiteralPath $backup)) {
      Move-Item -LiteralPath $backup -Destination $destination
    }
    throw
  }
  Write-Output ("Installed {0} {1} ({2} files) to {3}" -f $manifest.name, $manifest.version, $copied, $destination)
  Write-Output "Open Sulafat, enable Settings > Lua plugins, then use Search > NetEase search."
} finally {
  if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
  }
}
