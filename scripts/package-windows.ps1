# Builds dist\Kestrel-<version>-windows-x64.zip containing kestrel.exe (icon embedded).
param([string]$Version = "")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
if (-not $Version) { $Version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value }
$Version = $Version.TrimStart("v")
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$name = "Kestrel-$Version-windows-x64"
$dir = "dist\$name"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item target\release\kestrel.exe "$dir\Kestrel.exe"
Compress-Archive -Path "$dir\*" -DestinationPath "dist\$name.zip" -Force
Write-Output "dist\$name.zip"
