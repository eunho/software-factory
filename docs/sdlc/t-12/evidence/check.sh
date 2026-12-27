#!/bin/bash
set -eu
p=$(mktemp -d)
trap 'rm -rf "$p"' EXIT
rustc -o "$p/hash" - <<'RS'
use std::hash::{Hash,Hasher,DefaultHasher};
fn main(){
 for (phase,next) in [("verify","review"),("review","ship")] {
 let raw=format!("{{\n  \"next\": \"{next}\",\n  \"phase\": \"{phase}\",\n  \"status\": \"pass\",\n  \"ticket\": \"t-1\"\n}}");
 let mut h=DefaultHasher::new();
 raw.hash(&mut h);
 println!("{phase} corrected digest {:016x}",h.finish());
 }
}
RS
"$p/hash"
set -x
git grep -nE 'ROUTED_STATUSES|finished_step\(|allowed_next\(|default_next\(' -- src
git grep -nE 'Completion check|same rule .+finished_step|^## 8. Queue|^### Router and advance' docs/DESIGN.md
git grep -nE 'Authority::Factory|authority == Authority::Caller|completion_refusal' src/queue.rs
set +x
