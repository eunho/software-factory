#!/bin/bash
set -u
export PATH=/home/eunho/.local/node-v24/bin:/usr/bin:/bin
repo=/home/eunho/sf-gh3-verify-2e649c57dbc86b34e24c46f98d12625598395c01
out=/mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r3
case "$1" in
  setup)
    mkdir -p "$repo"
    tar -xf /mnt/c/Users/eunho/AppData/Local/Temp/gh3-verify-r3.tar -C "$repo" || exit 2
    cd "$repo" || exit 2
    printf 'archive_head=2e649c57dbc86b34e24c46f98d12625598395c01\nproduct_head=e93a678\n'
    node --version
    python3 --version
    bash -n scripts/test.sh || exit 3
    bash -c 'bash scripts/test.sh' > "$out/gate-linux.txt" 2>&1
    rc=$?
    echo "exit_code=$rc" >> "$out/gate-linux.txt"
    tail -15 "$out/gate-linux.txt"
    exit "$rc";;
  boundaries)
    node "$repo/docs/sdlc/gh-3/evidence/verify-boundaries.mjs" "$repo" "$out";;
  extra)
    node "$repo/docs/sdlc/gh-3/evidence/r2/extra-boundaries.mjs" "$repo" "$out";;
  deadline)
    node "$repo/docs/sdlc/gh-3/evidence/r2/follow-deadline.mjs" "$repo" "$out";;
  reduced)
    cd "$repo" || exit 2
    python3 "$repo/docs/sdlc/gh-3/evidence/verify-capture.py" "$out/ac15-reduced-linux.json" bash "$repo/docs/sdlc/gh-3/evidence/verify-reduced-path.sh" | tail -12;;
  node-fail|python-fail)
    python3 "$repo/docs/sdlc/gh-3/evidence/verify-gate-probes.py" "$repo" "$out" "$1";;
  *)
    node "$repo/docs/sdlc/gh-3/evidence/verify-driver.mjs" "$repo" "$1" "$out";;
esac
