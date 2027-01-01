# Builds the installer: target\release\installer\Ghost_<version>_x64-setup.exe
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
# Both compilers are found in their usual folders too, for a terminal that doesn't have them on its path.
$path = $env:Path
foreach ($tool in @('cargo', "$HOME\.cargo\bin"), @('blood', "$HOME\.blood\bin"), @('blood', "$env:LOCALAPPDATA\Programs\Blood\bin")) {
  if (-not (Get-Command $tool[0] -ErrorAction SilentlyContinue) -and (Test-Path "$($tool[1])\$($tool[0]).exe")) { $env:Path = "$($tool[1]);$env:Path" }
}
if (-not (Test-Path app\ui\node_modules)) { npm --prefix app\ui ci; if ($LASTEXITCODE) { exit 1 } }
# Rust writes the paths of source files into a program. Without this, the user name of whoever builds it would be in there.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$before = $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CXXFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$PSScriptRoot=ghost" -join [char]0x1f
# Libraries in C do the same in their assertions, which a release has no use for.
$env:CFLAGS = "$env:CFLAGS -DNDEBUG".Trim()
$env:CXXFLAGS = "$env:CXXFLAGS -DNDEBUG".Trim()
cargo build --release -p ghost-cli -p ghost-setup -p ghost-bridge
$bad = $LASTEXITCODE
if (-not $bad) {
  Push-Location app\src-tauri
  & ..\ui\node_modules\.bin\tauri.cmd build --no-bundle
  $bad = $LASTEXITCODE
  Pop-Location
}
$env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CXXFLAGS = $before
if ($bad) { exit 1 }
# The window in Blood. Without the compiler (github.com/anomalyco/blood) the installer has only the other window.
$new = @()
$blood = Get-Command blood -ErrorAction SilentlyContinue
if ($blood) {
  node blood\fonts.mjs
  if ($LASTEXITCODE) { exit 1 }
  $exe = Join-Path (Get-Location) 'target\release\ghost-ui.exe'
  $from = Split-Path (Split-Path $blood.Source)
  # Blood needs a clang. One beside it goes first, unless you chose another.
  $cc = $env:BLOOD_CC
  if (-not $cc -and (Test-Path "$from\llvm\bin\clang.exe")) { $env:BLOOD_CC = "$from\llvm\bin\clang.exe" }
  # Without this it would only run on processors like the one here.
  $env:BLOOD_CPU = 'generic'
  Push-Location blood
  & $blood.Source build --release -o $exe
  $bad = $LASTEXITCODE
  Pop-Location
  Remove-Item Env:BLOOD_CPU
  $env:BLOOD_CC = $cc
  if ($bad) { exit 1 }
  # Its icon, and no console behind it.
  $p = Start-Process target\release\ghost-setup.exe -ArgumentList '--dress', 'target\release\ghost-ui.exe', 'target\release\ghost-app.exe' -NoNewWindow -PassThru -Wait
  if ($p.ExitCode) { exit 1 }
  $sources = 'app\ui\node_modules\@fontsource'
  $new = 'ghost-ui.exe=target\release\ghost-ui.exe', 'ghost-bridge.exe=target\release\ghost-bridge.exe', 'fonts=blood\fonts', "licences\anton.txt=$sources\anton\LICENSE", "licences\ibm-plex-mono.txt=$sources\ibm-plex-mono\LICENSE"
  foreach ($f in 'LICENSE', 'THIRD-PARTY-NOTICES.md', 'UNICODE-LICENSE.txt') { if (Test-Path "$from\$f") { $new += "licences\blood\$f=$from\$f" } }
} else { Write-Warning 'The Blood compiler is missing, so this installer has only the other window.' }
$mine = 'ghost-app.exe', 'ghost.exe', 'ghost-setup.exe', 'ghost-bridge.exe'; if ($new) { $mine += 'ghost-ui.exe' }
foreach ($exe in $mine) {
  $bytes = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot "target\release\$exe"))
  # A text in UTF-16 can begin at an even or an odd place.
  foreach ($text in [Text.Encoding]::GetEncoding(28591).GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)) {
    if ($text.IndexOf($HOME, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Write-Error "$exe holds the path of your home folder." }
  }
}
# The installer packs itself: it is also the uninstaller, and lies in front of the compressed files.
$version = (Get-Content app\src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$out = "target\release\installer\Ghost_${version}_x64-setup.exe"
$parts = 'ghost-app.exe=target\release\ghost-app.exe', 'cli\ghost.exe=target\release\ghost.exe', 'ghost.png=app\src-tauri\icons\128x128.png', 'skills=skills', 'LICENSE.md=LICENSE.md', 'font-licence.txt=crates\ghost-setup\assets\hanken-grotesk-OFL.txt' + $new
$p = Start-Process target\release\ghost-setup.exe -ArgumentList (@('--pack', $out) + ($parts | ForEach-Object { '"' + $_ + '"' })) -NoNewWindow -PassThru -Wait
$env:Path = $path
exit $p.ExitCode
