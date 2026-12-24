#Requires -Version 5.1
<#
.SYNOPSIS
  Installs or removes the Sulafat / 天琴 Windows shortcuts.

.DESCRIPTION
  Creates a Start Menu shortcut by default. Use -Desktop to also add one to
  the current user's desktop. No scheduled task, registry change, admin rights
  or background service is installed. The shortcut only invokes the existing
  project-local launcher and uses the bundled favicon.ico.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Desktop
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Demo -Desktop
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-shortcuts.ps1 -Uninstall
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
  [switch]$Desktop,
  [switch]$Demo,
  [switch]$Uninstall,
  [string]$StartMenuDirectory = [Environment]::GetFolderPath('Programs'),
  [string]$DesktopDirectory = [Environment]::GetFolderPath('Desktop')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$launcher = Join-Path $root 'start-sulafat.cmd'
$icon = Join-Path $root 'desktop\public\favicon.ico'
$shortcutName = 'Sulafat 天琴.lnk'

if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) { throw "Missing launcher: $launcher" }
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) { throw "Missing icon: $icon; run scripts\build-brand-assets.py first" }

$targets = @((Join-Path $StartMenuDirectory $shortcutName))
if ($Desktop) { $targets += (Join-Path $DesktopDirectory $shortcutName) }

if ($Uninstall) {
  foreach ($target in $targets) {
    if (Test-Path -LiteralPath $target -PathType Leaf) {
      if ($PSCmdlet.ShouldProcess($target, 'Remove Sulafat shortcut')) {
        Remove-Item -LiteralPath $target -Force
        Write-Output "Removed $target"
      }
    } else {
      Write-Output "Already absent: $target"
    }
  }
  return
}

$cmd = Join-Path $env:SystemRoot 'System32\cmd.exe'
if (-not (Test-Path -LiteralPath $cmd -PathType Leaf)) { throw "Missing cmd.exe: $cmd" }
# With /S, cmd strips the first and last quote, leaving the quoted .cmd path
# plus an optional --demo argument. No shell is left waiting afterwards.
$arguments = '/d /s /c ""' + $launcher + '"' + $(if ($Demo) { ' --demo' } else { '' }) + '"'

$shell = New-Object -ComObject WScript.Shell
foreach ($target in $targets) {
  $parent = Split-Path -Parent $target
  if ($PSCmdlet.ShouldProcess($target, 'Create Sulafat shortcut')) {
    if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
      New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $shortcut = $shell.CreateShortcut($target)
    $shortcut.TargetPath = $cmd
    $shortcut.Arguments = $arguments
    $shortcut.WorkingDirectory = $root
    $shortcut.IconLocation = "$icon,0"
    $shortcut.Description = '打开 Sulafat / 天琴 — 本地优先音乐播放器'
    $shortcut.WindowStyle = 7
    $shortcut.Save()
    Write-Output "Created $target"
  }
}
