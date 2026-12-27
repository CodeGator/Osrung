<#
.SYNOPSIS
  Build Osrung and its Windows installer (.msi).

.DESCRIPTION
  Requires the WiX Toolset v5 on PATH, with its UI extension:
    dotnet tool install --global wix --version 5.0.2
    wix extension add -g WixToolset.UI.wixext/5.0.2
  Output: target\installer\Osrung-<version>-x64.msi

.PARAMETER Manufacturer
  Publisher name shown in Windows' installed-apps list.
#>
param([string]$Manufacturer = "CodeGator")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "Building release executable..."
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

# Version from the manifest (MSI versions are major.minor.patch).
$version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
    Where-Object { $_.name -eq "osrung" } | Select-Object -ExpandProperty version
$version = ($version -split "[-+]")[0]

$out = Join-Path $root "target\installer"
New-Item -ItemType Directory -Force $out | Out-Null
$msi = Join-Path $out "Osrung-$version-x64.msi"

$program = Join-Path $out "Osrung.exe"
Copy-Item -LiteralPath (Join-Path $root "target\release\osrung.exe") -Destination $program -Force

# The installer shows the license as rich text.
$license = Join-Path $out "license.rtf"
$body = (Get-Content -LiteralPath LICENSE -Raw) -replace '([\\{}])', '\$1' -replace '\r?\n\r?\n', '\par\par ' -replace '\r?\n', ' '
Set-Content -LiteralPath $license -Encoding ascii -Value "{\rtf1\ansi{\fonttbl{\f0 Segoe UI;}}\f0\fs18 $body}"

Write-Host "Building installer $msi ..."
wix build installer\osrung.wxs -arch x64 -ext WixToolset.UI.wixext `
    -d "Version=$version" `
    -d "Manufacturer=$Manufacturer" `
    -d "Program=$program" `
    -d "License=$license" `
    -o $msi
if ($LASTEXITCODE -ne 0) { throw "wix build failed" }
Write-Host "Done: $msi"
