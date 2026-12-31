#!/bin/bash
set -eu
unset TMUX
e=docs/sdlc/t-26/evidence
base=f42352aa978410980b277faada4d62008f137c7e
tmp=$(mktemp -d)
run() {
  local file=$1
  shift
  printf '$ ' > "$e/$file.log"
  printf '%q ' "$@" >> "$e/$file.log"
  printf '\n' >> "$e/$file.log"
  local rc=0
  "$@" > "$tmp/out" 2>&1 || rc=$?
  sed -e "s|$PWD|.|g" -e "s|$tmp|<temp>|g" -e "s|$HOME|<home>|g" -e 's|/private/var/folders/[^ ]*|<temp>|g' -e 's|/var/folders/[^ ]*|<temp>|g' -e 's/ *$//' "$tmp/out" >> "$e/$file.log"
  echo "exit $rc" >> "$e/$file.log"
  echo "$file $rc"
  return "$rc"
}
run tmux tmux -V
run forced cargo test --locked --test cycle late_stop_ -- --nocapture
run orders python3 -I docs/sdlc/t-26/prototype/orders.py target/debug/factory
run lint bash -ec 'cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings'
run suite cargo test --locked
run page bash -ec '
T=$(cargo test --locked --test cycle --no-run 2>&1 | sed -n "s/.*(\(.*\))$/\1/p")
L=$(mktemp -d)
export T L
seq 40 | xargs -P 20 -I{} bash -c "\"\$T\" --exact a_person_runs_a_project_from_the_page --nocapture >\"\$L/{}\" 2>&1 || echo failed-{}"
for i in $(seq 40); do echo run-$i; cat "$L/$i"; done
test "$(grep -l "test result: ok. 1 passed" "$L"/* | wc -l)" -eq 40'
mkdir "$tmp/base"
git archive "$base" | tar -x -C "$tmp/base"
cp tests/cycle.rs "$tmp/base/tests/"
run baseline cargo test --locked --manifest-path "$tmp/base/Cargo.toml" --test cycle late_stop_ -- --nocapture || test $? = 101
