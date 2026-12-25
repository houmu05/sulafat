#requires -Version 5.1
<#
.SYNOPSIS
Build, smoke-test and package one Windows test build of Sulafat.

.DESCRIPTION
A tiny convenience entry over scripts/build-windows-beta.ps1. With no
-Version it chooses a unique label so repeated runs do not overwrite an
existing release. Pass -Version to choose a name, or -SkipTests to only check
and build.
#>
[CmdletBinding()]
param(
    [string]$Version,
    [switch]$SkipTests,
    [string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($Version)) {
    $Version = '0.3.0-beta.4-test-' + (Get-Date -Format 'yyyyMMdd-HHmmss')
}
$buildScript = Join-Path $PSScriptRoot 'build-windows-beta.ps1'
$params = @{ Version = $Version }
if ($SkipTests) { $params.SkipTests = $true }
if ($OutputDirectory) { $params.OutputDirectory = $OutputDirectory }
Write-Host ('Sulafat Windows test build: ' + $Version)
& $buildScript @params
if ($LASTEXITCODE -and $LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = if ($OutputDirectory) { $OutputDirectory } else { Join-Path $root 'artifacts\release' }
Write-Host ''
Write-Host ('Done. Portable ZIP and SHA-256 are in: ' + $out)
Write-Host ('Unzip the Sulafat-' + $Version + '-windows-x64.zip before launching lilt.exe.')
