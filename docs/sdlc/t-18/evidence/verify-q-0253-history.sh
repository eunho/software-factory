#!/bin/bash
set -eu
cd docs/sdlc/t-18/evidence
python3 - <<'PY' | (cd ../../../.. && bash)
from pathlib import Path
s=Path('verify-q-0243-history.sh').read_text()
s=s.replace('    cycle.tick();\n    let verify =', '''    for n in 1..=2 {
        let p = cycle.run_file(&format!("{id}-r{n}"));
        assert_eq!(cycle.run_record(&format!("{id}-r{n}"))["outcome"],"launch-failed");
        fs::write(p, "{").unwrap();
    }
    println!("Both released failed-start records unreadable, successful third claim on codex");
    cycle.tick();
    let verify =''')
s=s.replace('    let damage = |missing|', '''    println!("Verify ran on {}",verify["runtime"]);
    let damage = |missing: &str| if missing=="stale" {
        let mut data:Value=serde_json::from_slice(&original).unwrap();
        data["outcome"]=json!("launch-failed");
        fs::write(&path,data.to_string()).unwrap();
    } else''').replace('else if missing {','else if missing=="deleted" {')
s=s.replace('in [true,false]', 'in ["stale","deleted","blank"]').replace('missing={missing}', 'fault={missing}')
s=s.replace('assert!(asked(&cycle).contains(&rid));','''assert!(asked(&cycle).contains(&rid));
        if missing=="stale" {assert!(asked(&cycle).contains("says it did not start"));}
        assert_eq!(result, ["human:answer"]);''')
a,b=s.split("fn alternate_builder()")
b=b.replace(".filter_map(|e| fs::read_to_string(e.path()).ok())", """ .filter(|e| e.path()!=cycle.run_file(&format!("{id}-r1")) && e.path()!=cycle.run_file(&format!("{id}-r2")))
            .map(|e| fs::read_to_string(e.path()).unwrap())""")
print(a+"fn alternate_builder()"+b)
PY
