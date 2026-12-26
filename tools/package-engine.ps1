<#
.SYNOPSIS
Copies a built hotwire-core (engine/, VODKA-based) into a package folder.
.DESCRIPTION
Expects `cargo build --release --locked -p larp --target x86_64-pc-windows-msvc` to have run in
engine/. Copies vodka.exe as hotwire-core.exe (the engine finds its files from its own path, not its
name, so the rename is safe), the replacement shaders (minus the RETIRED list in
crates/larp-gpu/src/retired_shaders.rs, the same selection as VODKA's scripts/build-release.ps1),
the runtime downloader, licenses, and writes BUILD.txt.

BUILD.txt line 1: `hotwire-core <version> <commit>`, the version being Hotwire's own (the engine
ships and updates with it). The launcher reads it.
.EXAMPLE
.\tools\package-engine.ps1 -Out out\Hotwire\engine
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$Out,
    [string]$Engine = (Join-Path $PSScriptRoot '..\engine'),
    [string]$TargetDir = ''
)
$ErrorActionPreference = 'Stop'

$engine = (Resolve-Path -LiteralPath $Engine).Path
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
if (-not $TargetDir) { $TargetDir = Join-Path $engine 'target' }
$exe = Join-Path $TargetDir 'x86_64-pc-windows-msvc\release\vodka.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Engine build missing at '$exe'." }

# Hotwire's own version, counted as CI counts it: the last v* tag, plus the commits since it.
$version = ''
$described = (& git -C $repo describe --tags --match 'v*' --long 2>$null)
if ($described -match '^v(\d+)\.(\d+)\.(\d+)(?:\.(\d+))?-(\d+)-g') {
    $since = [int]$Matches[5]
    $edit = $(if ($Matches[4]) { [int]$Matches[4] } else { 0 }) + $since
    $version = $(if ($since -eq 0 -and -not $Matches[4]) { "$($Matches[1]).$($Matches[2]).$($Matches[3])" } else { "$($Matches[1]).$($Matches[2]).$($Matches[3]).$edit" })
}
if (-not $version) { $version = (Get-Content -Raw -LiteralPath (Join-Path $repo 'hotwire-core.version')).Trim() }
if ($version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') { throw "Bad engine version '$version'." }
$commit = (& git -C $repo rev-parse --short=12 HEAD).Trim()

# Replacement shaders: build.rs writes them under engine\target\shader-replace.
$shaderSource = Join-Path $engine 'shaders\replace'
$shaderOutput = Join-Path $engine 'target\shader-replace'
$retiredRs = Get-Content -Raw -LiteralPath (Join-Path $engine 'crates\larp-gpu\src\retired_shaders.rs')
$blocks = [regex]::Matches(($retiredRs -replace '(?m)//.*$', ''), '(?ms)^[ \t]*const RETIRED:\s*&\[&str\]\s*=\s*&\[(.*?)\];')
if ($blocks.Count -ne 1) { throw 'Expected one RETIRED shader list in retired_shaders.rs.' }
$retired = @()
$block = $blocks[0].Groups[1].Value.Trim() -replace ',$', ''
if ($block) {
    foreach ($entry in $block.Split(',')) {
        if ($entry.Trim() -cnotmatch '^"([0-9a-f]{16}\.(?:compute|pixel|vertex|mesh))"$') {
            throw "Invalid RETIRED shader entry: '$entry'."
        }
        $retired += $Matches[1]
    }
}
$sources = @(Get-ChildItem -LiteralPath $shaderSource -File |
    # VODKA 0.7.2+: the binding sidecars (.cbvs .srvs .tsrvs .tuavs) must ship beside their shaders.
    Where-Object Extension -In '.hlsl', '.views', '.interface', '.cbvs', '.srvs', '.tsrvs', '.tuavs' |
    Where-Object { $retired -notcontains [IO.Path]::GetFileNameWithoutExtension($_.Name).ToLowerInvariant() })
if (-not ($sources | Where-Object Extension -EQ '.hlsl')) { throw 'No replacement shader sources found.' }

if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Recurse -Force }
$shaderDest = Join-Path $Out 'shader-replace'
New-Item -ItemType Directory -Force -Path $shaderDest, (Join-Path $Out 'scripts'), (Join-Path $Out 'licenses') | Out-Null

$count = 0
foreach ($source in $sources) {
    $name = if ($source.Extension -eq '.hlsl') { [IO.Path]::ChangeExtension($source.Name, '.dxil') } else { $source.Name }
    $built = Join-Path $shaderOutput $name
    if (-not (Test-Path -LiteralPath $built -PathType Leaf)) { throw "Missing shader output '$built'." }
    if ($source.Extension -eq '.hlsl' -and (Get-Item -LiteralPath $built).Length -lt 32) { throw "Shader output '$built' is incomplete." }
    if ($source.Extension -ne '.hlsl' -and (Get-FileHash -LiteralPath $built).Hash -ne (Get-FileHash -LiteralPath $source.FullName).Hash) {
        throw "Shader metadata '$built' differs from its source."
    }
    Copy-Item -LiteralPath $built -Destination (Join-Path $shaderDest $name)
    $count++
    # The one shader with an unoptimized Blackwell variant.
    $od = Join-Path $shaderOutput "nvidia-od\$name"
    if (Test-Path -LiteralPath $od -PathType Leaf) {
        New-Item -ItemType Directory -Force -Path (Join-Path $shaderDest 'nvidia-od') | Out-Null
        Copy-Item -LiteralPath $od -Destination (Join-Path $shaderDest "nvidia-od\$name")
    }
}

Copy-Item -LiteralPath $exe -Destination (Join-Path $Out 'hotwire-core.exe')
$copies = [ordered]@{
    'LICENSE' = 'LICENSE'
    'VODKA-README.md' = 'README.md'
    'VODKA-CHANGELOG.md' = 'CHANGELOG.md'
    'scripts\get-runtimes.ps1' = 'scripts\get-runtimes.ps1'
    'licenses\D3D12MA-LICENSE.txt' = 'crates\larp-gpu\d3d12ma\LICENSE.txt'
    'licenses\D3D12MA-NOTICES.txt' = 'crates\larp-gpu\d3d12ma\NOTICES.txt'
    'licenses\VI-Ultrawide-CREDITS.txt' = 'crates\larp-ultrawide\CREDITS.txt'
}
foreach ($name in $copies.Keys) {
    Copy-Item -LiteralPath (Join-Path $engine $copies[$name]) -Destination (Join-Path $Out $name)
}
$changes = Join-Path $repo 'engine-changes.md'
if (Test-Path -LiteralPath $changes) { Copy-Item -LiteralPath $changes -Destination (Join-Path $Out 'HOTWIRE-CHANGES.md') }

$line = "hotwire-core $version $commit"
Set-Content -LiteralPath (Join-Path $Out 'BUILD.txt') -Value @(
    $line,
    'Hotwire''s engine, built from VODKA by skuza (github.com/skuza-oss/vodka), GPL-3.0-or-later.',
    'Source: the engine/ folder of the Hotwire repository at the commit above.'
) -Encoding utf8
Write-Host "$line : hotwire-core.exe + $count shaders -> $Out"
