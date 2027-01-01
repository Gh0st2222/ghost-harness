#!/bin/sh
# Runs the terminal version against the scripted model. Usage: tests/agent.sh <scratch folder>
# Without a folder it would work, and commit, in the project itself.
S="${1:?name a scratch folder}"; cd "$(dirname "$0")/.."; ROOT="$(pwd -W 2>/dev/null || pwd)"
rm -rf "$S/agent"; mkdir -p "$S/agent/home"
node tests/fake-model.mjs 8199 > "$S/agent/server.log" 2>&1 & SERVER=$!
trap 'kill $SERVER 2>/dev/null' EXIT
export GHOST_BASE_URL=http://127.0.0.1:8199 GHOST_API_KEY=test-key GHOST_HOME="$S/agent/home" GHOST_YOUR_BROWSER=none
sleep 1
one() { # name, extra options
  mkdir -p "$S/agent/$1"; cd "$S/agent/$1" || exit 1; printf 'hello from notes\n' > notes.txt
  shift_name=$1; shift
  timeout 100 "$ROOT/target/debug/ghost.exe" "$@" "[$shift_name] Tide clock please, one file" > "../$shift_name.log" 2>&1; echo "$shift_name: exit $?" >> ../exits
}
for n in build loop skills helper repair flaky; do one $n & JOBS="$JOBS $!"; done
(echo n | one refuse) & JOBS="$JOBS $!"
(mkdir -p "$S/agent/copy"; cd "$S/agent/copy" || exit 1; printf 'hello from notes\n' > notes.txt; git init -q; git add .; git -c user.name=Test -c user.email=test@example.invalid commit -qm Start; cd "$ROOT"; one copy --copy) & JOBS="$JOBS $!"
wait $JOBS
grep -h 'The work is in' "$S/agent/copy.log"; echo "the project itself: $(git -C "$S/agent/copy" status --porcelain | wc -l) changed files"
# Without Git there is no undo, and the log has to say so.
(PATH="/usr/bin:/c/Windows/System32:/c/Windows/System32/WindowsPowerShell/v1.0"; one nowhere)
grep -h -o '"no_undo":"[^"]*"' "$S"/agent/home/sessions/*/log.jsonl | sort | uniq -c
# Only `loop` is meant to fail.
grep -v 'exit 0\|loop' "$S/agent/exits" | cut -d: -f1 | while read n; do echo "--- $n"; tail -5 "$S/agent/$n.log"; done
sort "$S/agent/exits"; echo "--- problems the model server saw"; curl -s http://127.0.0.1:8199/problems; echo
