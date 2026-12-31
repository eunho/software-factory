#!/bin/sh
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive c6a355d Cargo.toml Cargo.lock build.rs src tests skills specs | tar -x -C "$tmp"
sed -n '10,20p;72,110p' docs/sdlc/t-20/evidence/page.mjs >"$tmp/browser.mjs"
cat docs/sdlc/t-24/evidence/browser.js >>"$tmp/browser.mjs"
cd "$tmp"
sed '4000s/, "poll_seconds": 1//' tests/cycle.rs > tests/verify.rs
cat >>tests/verify.rs <<'RS'
#[test]
fn verify_live() {
    use chrono::{Utc,Duration};
    let c=limits_tries_cycle("verify-live").unwrap().with_per_run_seat(VERIFY);
    let a=claims_build(&c,1);
    let b=c.plain_work("demo",VERIFY);
    c.tick();
    let b1=format!("{b}-r1");
    c.started_with(&b1);
    let hub=Hub::start(&c);
    let t=Utc::now();
    let reset=t+Duration::seconds(85);
    c.session_adds(&a,&[claude_refusal("five_hour",reset)]);
    c.session_adds(&b1,&[codex_usage(None),codex_stop()]);
    println!("default poll, stops {t}, Claude reset {reset}");
    for r in [&a,&b1] {
        while c.run_record(r)["session_closed"]!=true {
            assert!(Utc::now()-t<Duration::seconds(60),"timeout {r}");
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        assert!(!c.has_session(r));
        assert_eq!(c.run_record(r)["outcome"],"usage-limit");
        println!("{r} usage-limit, session gone at {}",Utc::now());
    }
    let pauses=c.pauses();
    println!("{pauses}");
    drop(hub);
    let hub=Hub::start(&c);
    assert_eq!(pauses,c.pauses());
    println!("restart kept both pauses");
    assert!(Command::new("node").arg("browser.mjs").arg(hub.port.to_string()).env("TEST_KEY",&hub.key).status().unwrap().success());
    while !c.has_session(&format!("{b}-r2")) {
        assert!(Utc::now()<reset+Duration::seconds(60));
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    println!("Codex replacement after click {}",Utc::now());
    loop {
        let items=c.json(None,&["queue","list","--status","claimed"]);
        if let Some(i)=items.as_array().unwrap().iter().find(|i|i["destination"]==BUILD){
            let id=i["run"].as_str().unwrap();
            let r=c.run_record(id);
            let start=r["started_at"].as_str().unwrap().parse::<chrono::DateTime<Utc>>().unwrap();
            println!("Claude replacement {id} started {start}");
            assert_ne!(id,a);
            assert!(start.timestamp()>=reset.timestamp() && start<reset+Duration::seconds(120));
            break;
        }
        assert!(Utc::now()<reset+Duration::seconds(120));
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    assert_eq!(human_items(&c),0);
    assert!(!c.events().contains("SECRET-TEXT"));
}
RS
cargo test --locked --offline --test verify verify_live -- --nocapture
