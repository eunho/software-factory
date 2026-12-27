#!/bin/bash
set -eu
p=$(mktemp -d)
trap 'rm -rf "$p"' EXIT
cp -R tests/support "$p/"
cat tests/cycle.rs > "$p/probe.rs"
cat >> "$p/probe.rs" <<'RS'
#[test]
fn independent() {
 let c=Cycle::new("independent",json!({"commands":{"test":"true"}}));
 to_build(&c,"Probe");
 for (seat,phase,next,allowed) in [
 ("delivery-build@demo","build","verify","`build`, `plan`, `define`, `human`"),
 ("assurance-verify@demo","verify","review","`build`, `human`"),
 ("assurance-review@demo","review","ship","`build`, `human`")] {
 let (_,id,run)=c.claim(seat);
 for (state,to,expected) in [("pass","Completed the probe.",format!("`next` is \"Completed the probe.\"; allowed: `{next}`, `human`.")),
 ("fail","done",format!("`next` is \"done\"; allowed: {allowed}.")),
 ("unknown","human","`status` is \"unknown\"; allowed: `pass`, `fail`, `blocked`.".into())] {
 c.push_ticket("bad",|w|{
 let mut v=result(phase,state,to);v["summary"]=json!(next);status(w,v)
 });
 let before=c.records();
 let o=c.command(None,&["queue","complete",&id]).env("FACTORY_RUN",&run).output().unwrap();
 let msg=String::from_utf8_lossy(&o.stderr);
 println!("{phase} {run} {} {msg}",o.status);
 assert!(!o.status.success() && msg.contains(&expected));
 assert!(before==c.records());
 c.ok(Some(seat),&["heartbeat","--run",&run]);
 }
 c.push_ticket("fix",|w|status(w,result(phase,"pass",next)));
 c.ok(Some(seat),&["queue","complete",&id,"--run",&run]);
 assert_eq!(c.item_status(&id),"done");
 let r:Value=serde_json::from_slice(&fs::read(c.home().join(format!("instances/demo/runs/{run}.json"))).unwrap()).unwrap();
 println!("unchanged on refusal, heartbeat OK, corrected {run} done, end_result={}",r["end_result"]);
 if phase!="build" {assert!(r["end_result"].is_string());}
 let a=c.json(None,&["advance","T-1"]);
 println!("advance {} {}",a["action"],a["phase"]);
 if a["action"]!="queued" {println!("dispatcher {:?}",queued_phase(&c.tick()));}
 c.open_item(if next=="ship" {"delivery-ship@demo"} else if next=="verify" {"assurance-verify@demo"} else {"assurance-review@demo"});
 assert_eq!(human_items(&c),0);
 println!("{next} open, zero human items");
 }
}
RS
libs=()
while read -r dir; do libs+=(-L "dependency=$dir"); done < <(find target/debug -name '*.rlib' -exec dirname {} \; | sort -u)
CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory" rustc --edition=2021 --test "$p/probe.rs" "${libs[@]}" --extern serde_json="$(find target/debug -name 'libserde_json-*.rlib' | head -1)" -o "$p/probe"
"$p/probe" --exact independent --nocapture
