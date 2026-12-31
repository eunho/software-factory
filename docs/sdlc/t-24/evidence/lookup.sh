#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive c6a355d Cargo.toml Cargo.lock build.rs src tests skills specs | tar -x -C "$tmp"
i=instances/software-factory
mkdir -p "$tmp/data/$i"
for f in instance.json queue.json runs; do cp -R "$HOME/.factory/$i/$f" "$tmp/data/$i/"; done
cd "$tmp"
cat >>src/lib.rs <<'RS'
#[test]
fn verify_lookup() {
    let p = state::FactoryPaths::with_home(std::env::current_dir().unwrap().join("data"));
    let n = "software-factory";
    let s = state::load_instance(&p,n).unwrap();
    let mut items = queue::archived_items(&p,n);
    items.extend(queue::load_all_items(&p,n).unwrap());
    let mut ids = std::collections::HashSet::new();
    let (mut total,mut stops,mut known)=(0,0,0);
    for mut r in runs::list(&p,n) {
        if !r.per_run || r.runtime.as_deref()!=Some("codex") || r.is_open() {continue}
        total+=1;
        r.agent_session=None;
        runs::update(&p,n,&r.id,|one|one.agent_session=None).unwrap();
        let item=items.iter().rfind(|i| i.id==r.item).unwrap();
        if let Some(stop)=limits::stop_of_run(&p,&s,item,&r) {
            stops+=1;
            known+=usize::from(stop.until.is_some());
        }
        if let Some(id)=runs::load(&p,n,&r.id).unwrap().agent_session {ids.insert(id);}
    }
    println!("completed Codex runs {total}, distinct sessions {}, stops {stops}, known resets {known}",ids.len());
    assert!(total>0 && total==ids.len());
}
RS
CODEX_HOME="$HOME/.codex" cargo test --offline --locked --lib verify_lookup -- --nocapture
