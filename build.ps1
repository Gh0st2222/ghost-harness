# Builds the installer: target\release\bundle\nsis\Ghost_<version>_x64-setup.exe
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Test-Path app\ui\node_modules)) { npm --prefix app\ui ci; if ($LASTEXITCODE) { exit 1 } }
# The terminal version travels inside the installer, so it has to exist first.
cargo build --release -p ghost-cli
if ($LASTEXITCODE) { exit 1 }
Set-Location app\src-tauri
& ..\ui\node_modules\.bin\tauri.cmd build --config bundle.json
exit $LASTEXITCODE
