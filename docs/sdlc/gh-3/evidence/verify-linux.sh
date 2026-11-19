#!/bin/bash
set -u
export PATH=/home/eunho/.local/node-v24/bin:/usr/bin:/bin
repo=/home/eunho/sf-gh3-verify-2aaba96
out=/mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence
if [ "$1" = setup ]; then
  mkdir -p "$repo"
  tar -xf /mnt/c/Users/eunho/AppData/Local/Temp/gh3-verify-head.tar -C "$repo"
  cp "$out/verify-driver.mjs" "$repo/verify-driver.mjs"
  printf 'archive_head=2aaba96\nproduct_head=0b627f59bf498a9eaf71ac66ab4e0cd274c66083\n'
  cd "$repo"
  pwd
  sha256sum scripts/test.sh
  bash -n scripts/test.sh || exit 3
  node --version
  python3 --version
  bash -c 'bash scripts/test.sh' > "$out/verify-gate-linux.txt" 2>&1
  result=$?
  echo "exit_code=$result" >> "$out/verify-gate-linux.txt"
  tail -15 "$out/verify-gate-linux.txt"
  exit "$result"
fi
cp "$out/verify-driver.mjs" "$repo/verify-driver.mjs"
node "$repo/verify-driver.mjs" "$repo" "$1" "$out" > "$out/$1-linux-console.txt" 2>&1
result=$?
cat "$out/$1-linux-console.txt"
exit "$result"
