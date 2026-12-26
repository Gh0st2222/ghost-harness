#!/bin/sh
# Background control against throwaway windows. Usage: tests/screen.sh <scratch folder>. With HIDDEN=1 on the hidden desktop.
S="$1"; mkdir -p "$S/shots"
cargo build -q -p ghost-screen --example live || exit 1
[ -f "$S/GhostTarget.exe" ] || /c/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe -nologo -target:winexe -out:"$(cygpath -w "$S/GhostTarget.exe")" "$(cygpath -w tests/fixtures/Target.cs)" || exit 1
timeout 80 ./target/debug/examples/live.exe "$S/GhostTarget.exe" "$S/target.log" "$S/shots" "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" "$PWD/tests/fixtures/page.html"
