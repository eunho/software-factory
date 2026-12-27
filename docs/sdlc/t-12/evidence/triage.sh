#!/bin/bash
set -eu
p=$(mktemp -d)
trap 'rm -rf "$p"' EXIT
cp -R tests/support "$p/"
cat tests/cycle.rs > "$p/probe.rs"
cat >> "$p/probe.rs" <<'RS'
#[test]
fn rewritten() {
 let c=Cycle::new("rewrite",json!({"commands":{"test":"true"}}));
 let repo=c.repo().display().to_string();
 c.ok(Some("delivery-build@demo"),&["add","Proposal","--repo",&repo]);
 let bad=|w:&Path|status(w,result("triage","pass","ship"));
 c.push_ticket("old",bad);
 assert_eq!(c.act(None,"ticket",&json!({"project":"demo","ticket":"T-1","to":"approve"})).0,0);
 c.tick();
 let seat="intake-triage@demo";
 let (_,id,run)=c.claim(seat);
 c.ok(Some(seat),&["--run",&run,"ticket","state","T-1","ready-for-agent"]);
 c.push_ticket("start",|w|status(w,result("triage","running","")));
 c.push_ticket("same text",bad);
 let before=c.records();
 let msg=c.refused(seat,&id,&run);
 println!("rewritten {run}: {msg}");
 assert!(msg.contains("allowed: `define`, `human`."));
 assert!(before==c.records());
 c.ok(Some(seat),&["heartbeat","--run",&run]);
 c.push_ticket("correct",|w|status(w,result("triage","pass","define")));
 c.ok(Some(seat),&["queue","complete",&id,"--run",&run]);
 c.tick();
 assert_eq!(c.open_item("delivery-define@demo")["phase"],"define");
 assert_eq!(human_items(&c),0);
 println!("records unchanged on refusal, heartbeat OK, same run corrected, define open, no human item");
}
RS
libs=()
while read -r dir; do libs+=(-L "dependency=$dir"); done < <(find target/debug -name '*.rlib' -exec dirname {} \; | sort -u)
CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory" rustc --edition=2021 --test "$p/probe.rs" "${libs[@]}" --extern serde_json="$(find target/debug -name 'libserde_json-*.rlib' | head -1)" -o "$p/probe"
"$p/probe" --exact rewritten --nocapture
