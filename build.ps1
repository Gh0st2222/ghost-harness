# Builds the installer: target\release\installer\Ghost_<version>_x64-setup.exe
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Test-Path app\ui\node_modules)) { npm --prefix app\ui ci; if ($LASTEXITCODE) { exit 1 } }
cargo build --release -p ghost-cli -p ghost-setup
if ($LASTEXITCODE) { exit 1 }
Push-Location app\src-tauri
& ..\ui\node_modules\.bin\tauri.cmd build --no-bundle
$bad = $LASTEXITCODE
Pop-Location
if ($bad) { exit 1 }
# The installer packs itself: it is also the uninstaller, and lies in front of the compressed files.
$version = (Get-Content app\src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$out = "target\release\installer\Ghost_${version}_x64-setup.exe"
$parts = 'ghost-app.exe=target\release\ghost-app.exe', 'cli\ghost.exe=target\release\ghost.exe', 'ghost.png=app\src-tauri\icons\128x128.png', 'skills=skills', 'LICENSE.md=LICENSE.md', 'font-licence.txt=crates\ghost-setup\assets\hanken-grotesk-OFL.txt'
$p = Start-Process target\release\ghost-setup.exe -ArgumentList (@('--pack', $out) + $parts) -NoNewWindow -PassThru -Wait
exit $p.ExitCode
