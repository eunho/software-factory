#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive c6a355d Cargo.toml Cargo.lock build.rs src tests skills specs | tar -x -C "$tmp"
cd "$tmp"
python3 - <<'PY'
s=open('tests/cycle.rs').read()
a=s.index('    let mut update = command',s.index('fn the_factory_updates_itself'))
b=s.index('    assert_ne!(pid(), before);',a)
open('tests/persist.rs','w').write(s[:a]+"""
    let state_file=cycle.home().join("state/pauses.json");
    let since=from_now(-1);
    let until=from_now(19);
    let data=json!({"harnesses":{
        "codex":{"pause":{"kind":"weekly","known":false,"since":since,"until":until,"by":"previous"},
                 "unknown":{"minutes":20,"since":since,"until":until}},
        "claude-code":{"ended_by_person_at":since}
    }}).to_string();
    fs::write(&state_file,&data).unwrap();
""" +s[a:b]+"""
    assert_eq!(fs::read_to_string(&state_file).unwrap(),data);
    let (ok,board)=run(&["api","/api/board"]);
    assert!(ok);
    let board:Value=serde_json::from_str(&board).unwrap();
    println!("after update {:?}",board["pauses"]);
    assert_eq!(board["pauses"][0]["harness"],"codex");
    assert_eq!(board["pauses"][0]["known"],false);
""" +s[b:])
PY
cat >>tests/persist.rs <<'RS'
#[test]
fn project_stays_paused() {
    let (c,id)=limits_cycle("project-hold").unwrap();
    c.session_adds(&format!("{id}-r1"),&[claude_refusal("seven_day",from_now(20))]);
    c.tick();
    c.set_paused(true);
    let hub=Hub::start(&c);
    hub.done("harness",json!({"harness":"claude-code","to":"resume"}));
    assert_eq!(c.started(&c.tick()),0);
    assert_eq!(c.open_item(BUILD)["status"],"queued");
    assert_eq!(records(&c)["paused"],true);
}
RS
cargo test --locked --offline --test persist -- the_factory_updates_itself project_stays_paused --nocapture
