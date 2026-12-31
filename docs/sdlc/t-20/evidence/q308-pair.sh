#!/bin/bash
# Add card assertions to a disposable copy of the two-harness CLI fixture.
set -eu
tmux -V
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp -R tests/support "$tmp/"
python3 - "$tmp/cycle.rs" <<'PY'
from pathlib import Path
import sys
src=Path('tests/cycle.rs').read_text()
a=src.index('fn fallback_and_main_both_failing_reach_a_person')
b=src.index('#[cfg(unix)]',a)
body=src[a:b]
needle='assert!(brief.contains(tried), "{brief}");'
assert body.count(needle)==2
for expected in ['The build step cannot start: its agent failed to start 6 times in a row.', 'The build step has used up its tries: it had 3.']:
    body=body.replace(needle,'''assert!(brief.contains(tried));
        let card = the_card(&cycle);
        println!("{} | {}", tried, card["reason"]);
        assert_eq!(card["reason"], "'''+expected+'''");''',1)
Path(sys.argv[1]).write_text(src[:a]+body+src[b:])
PY
export CARGO_BIN_EXE_factory="$PWD/target/debug/factory" CARGO_MANIFEST_DIR="$PWD"
args=()
while read -r dir; do args+=(-L "dependency=$dir"); done < <(find target/debug -type f -exec dirname {} \; | sort -u)
rustc --edition=2021 --test "$tmp/cycle.rs" "${args[@]}" --extern sdlc_factory=target/debug/libsdlc_factory.rlib --extern chrono="$(find target/debug -name "libchrono-*.rlib" | head -1)" --extern serde_json="$(find target/debug -name 'libserde_json-*.rlib' | head -1)" -o "$tmp/pair"
"$tmp/pair" --exact fallback_and_main_both_failing_reach_a_person --nocapture
