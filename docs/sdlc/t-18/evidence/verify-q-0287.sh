#!/bin/bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp -R tests/support "$tmp/"
python3 - > "$tmp/probe.rs" <<'PY'
from pathlib import Path
s=Path('tests/cycle.rs').read_text()
a=s.index('fn fallback_build_keeps_its_judges_after(')
a=s.index('        let started = cycle.started_with',a)
s=s[:a]+'''        let paths=sdlc_factory::state::FactoryPaths::with_home(cycle.home());
        assert_eq!(sdlc_factory::runs::attempts(&paths,"demo","t-1","build",0),1);
        let rid=run["id"].as_str().unwrap();
        cycle.set_runtime(rid,"codex");
        let route=cycle.json(None,&["route","T-1"]);
        assert!(route.to_string().contains("same model family"),"{route}");
        cycle.set_runtime(rid,"claude-code");
        println!("{phase}: 1 Build attempt, Codex pass refused, actual run {rid} {} {}",run["runtime"],run["fallback"]);
'''+s[a:]
a=s.index('    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);',a)
b=s.index('\n}',a)
s=s[:b]+'''
    for phase in ["verify","review"] {
        assert!(cycle.home().join(format!("instances/demo/verdicts/t-1/{phase}.json")).is_file());
    }
    println!("launch-failed, both receipts, ship queued; rework case {}",rework_was as u8);'''+s[b:]
print(s)
PY
export CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory"
args=()
for dir in target/debug/build/*/*/out target/debug/deps; do args+=(-L "dependency=$dir"); done
for name in chrono serde_json sdlc_factory; do
  lib=$(find target/debug -name "lib$name-*.rlib" | head -1)
  args+=(--extern "$name=$lib")
done
rustc --edition=2021 --test "$tmp/probe.rs" "${args[@]}" -o "$tmp/probe"
"$tmp/probe" fallback_build_keeps --nocapture --test-threads=2
