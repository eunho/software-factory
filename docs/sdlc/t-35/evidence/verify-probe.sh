#!/bin/bash
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp tests/cycle.rs "$tmp/probe.rs"
cp -R tests/support "$tmp/"
cat >>"$tmp/probe.rs" <<'RS'

#[test]
fn verify_clock() {
    for h in ["codex","claude-code"] {
        let (c,id)=errors_cycle("verifyclock",h).unwrap();
        let r=format!("{id}-r1");
        let start=std::time::Instant::now();
        c.session_adds(&r,&[error_record(h,"overloaded",0).0]);
        for i in 1..=3 {
            std::thread::sleep(std::time::Duration::from_secs(15));
            let report=c.tick();
            let record=c.run_record(&r);
            println!("{h} poll {i} {:?} outcome={} error={} session={} item={}",start.elapsed(),record["outcome"],record["error"],c.has_session(&r),c.item_status(&id));
            if record["outcome"]=="session-error" {
                assert_eq!(record["error"]["kind"],"overloaded");
                assert!(!c.has_session(&r));
                assert_eq!(c.item_status(&id),"queued");
                assert_eq!(c.started(&report),0);
                break
            }
        }
        assert_eq!(c.run_record(&r)["outcome"],"session-error");
        assert!(start.elapsed().as_secs()<60);
        c.keeps_no_message();
    }
}
#[test]
fn verify_handback() {
    let (c,id,_)=errors_pair("verifyhand","codex").unwrap();
    c.errs(&format!("{id}-r1"),"signed-out");
    c.errs(&format!("{id}-r2"),"model");
    asked_once(&c);
    c.ok(None,&["queue","handoff",&id,"--to",BUILD]);
    assert_eq!(c.started(&c.tick()),1);
    let r=format!("{id}-r3");
    let item=c.json(None,&["queue","show",&id]);
    println!("history={} started={}",item["history"],c.run_record(&r)["started_at"]);
    let report=c.errs(&r,"overloaded");
    println!("after overload started={} status={}",c.started(&report),c.item_status(&id));
    assert_eq!(c.started(&report),0);
}
#[test]
fn verify_reset() {
    for h in ["codex","claude-code"] {
        let (c,id)=errors_cycle("verifyreset",h).unwrap();
        for i in 1..=3 {
            let r=format!("{id}-r{i}");
            c.errs(&r,"other");
            if i<3 { c.skip_backoff(&r); c.tick(); }
        }
        println!("{h} before handoff: {}",asked_once(&c));
        c.ok(None,&["queue","handoff",&id,"--to",BUILD]);
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert_eq!(c.started(&c.tick()),1);
        let show=||c.json(None,&["queue","show",&id]);
        println!("{h} handback retries={}",show()["retries"]);
        c.errs(&format!("{id}-r4"),"other");
        let item=show();
        println!("{h} after one new error retries={} destination={} reason={}",item["retries"],item["destination"],item["blocked_reason"]);
        c.keeps_no_message();
    }
}
RS
export CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory"
flags=()
for f in $(find target/debug -name 'lib*.*'); do flags+=(-L "dependency=$(dirname "$f")"); done
for name in serde_json chrono sdlc_factory; do flags+=(--extern "$name=$(find target/debug -name "lib$name-*.rlib" | head -1)"); done
rustc --edition=2021 --test "$tmp/probe.rs" "${flags[@]}" -o "$tmp/probe"
"$tmp/probe" "$@" --nocapture --test-threads=2
