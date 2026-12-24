param(
  [string]$MusicDir = (Join-Path $env:USERPROFILE 'Music'),
  [string]$Destination = (Join-Path (Split-Path $PSScriptRoot -Parent) '.lilt-demo\library')
)

# Build a small demo library from files already on this computer. Hard links
# are preferred so 450 MB of demo music does not cost another 450 MB. The
# script is not needed for normal use; Lilt scans your Music folder directly.
$ErrorActionPreference = 'Stop'
$names = @(
  '陈奕迅 - 孤勇者.flac',
  '李玟,周杰伦 - 刀马旦.flac',
  '林俊杰 - 曹操.flac',
  '米津玄師 - LOSER.flac',
  'Aimer - End of All.flac',
  'Alan Walker - Faded.flac',
  'Alan Walker - The Spectre.flac',
  'Imagine Dragons - Believer.flac',
  'Imagine Dragons,JID,英雄联盟 - Enemy (from the series Arcane League of Legends).flac',
  'Linkin Park - In the End.flac',
  'Linkin Park - Numb.flac',
  'YOASOBI - アイドル.flac',
  'YOASOBI - 三原色.flac',
  'Avicii - The Nights.flac',
  'OneRepublic - Sunshine.flac',
  'Taylor Swift - Welcome To New York.flac'
)
if (-not (Test-Path -LiteralPath $MusicDir -PathType Container)) {
  throw "没有找到音乐文件夹：$MusicDir"
}
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
$linked = 0
$missing = @()
foreach ($name in $names) {
  $source = Get-ChildItem -LiteralPath $MusicDir -Recurse -File -Filter $name -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $source) {
    $missing += $name
    continue
  }
  $target = Join-Path $Destination $source.Name
  if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Force }
  try {
    New-Item -ItemType HardLink -Path $target -Target $source.FullName -ErrorAction Stop | Out-Null
  } catch {
    Copy-Item -LiteralPath $source.FullName -Destination $target -Force
  }
  $linked++
}
[pscustomobject]@{
  destination = $Destination
  linked = $linked
  missing = $missing
  audioFiles = @(Get-ChildItem -LiteralPath $Destination -File | Where-Object Extension -in '.flac', '.mp3').Count
} | ConvertTo-Json -Depth 3
