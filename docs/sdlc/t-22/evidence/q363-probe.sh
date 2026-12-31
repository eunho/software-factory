#!/bin/bash
set -eu
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
cp -R tests/support "$t/"
cat tests/cycle.rs - >"$t/probe.rs" <<'RS'

#[test]
fn q363() {
    use std::os::unix::fs::PermissionsExt;
    let c = Cycle::new("q363",json!({"commands":{"test":"true"}}));
    let held = at_ship(&c, |work| {
        for body in ["pub fn checked() {}\n","pub fn intermediate() {}\n"] {
            write(work,"src/f.rs",body);
            git(work,&["add","-A"]);
            git(work,&["commit","-qm","part"]);
        }
        write(work,"src/f.rs","pub fn checked() {}\n");
    });
    let oid = pushed(&c);
    let marker = c.root.join("started");
    let recorder = c.root.join("git");
    write(&c.root,"git",&format!("#!/bin/sh\ntouch '{}'\nexit 1\n",marker.display()));
    fs::set_permissions(&recorder,fs::Permissions::from_mode(0o755)).unwrap();
    let g = recorder.to_str().unwrap();
    let dest = format!("{oid}:refs/heads/main");
    for args in [
        vec!["env",g,"push","origin",&dest],
        vec![g,"-c","alias.publish=push --quiet","publish","origin",&dest],
        vec!["sh","-c","\"$0\" pu\\\nsh --quiet origin \"$1\"",g,&dest],
        vec![g,"push","--atomic","origin",&dest],
    ] {
        let mut cmd=c.command(Some(SHIP),&["--run",&held.1,"--json","merge","T-1","--"]);
        let (rc,v)=stepped(cmd.args(&args));
        println!("args={:?} rc={rc} started={} result={v}",args,marker.exists());
        assert_eq!(rc,1);
        assert_eq!(marker.exists(),args.contains(&"--atomic"));
    }
    let script=format!("{FETCH} && git cherry-pick -x --allow-empty main..$1 >&2 && echo changed >src/f.rs && git commit -qam altered && {PUSH}");
    let (rc,v)=stepped(&mut merge_step(&c,&held.1,&script));
    let tip=main_head(&c);
    let work=c.work();
    let first=git(&work,&["log","--format=%H","origin/main","--","src/f.rs"]).lines().last().unwrap().to_owned();
    let file=|rev:&str|git(&work,&["show",&format!("{rev}:src/f.rs")]);
    println!("checked={} first={} tip={} rc={rc} result={v}",file(&oid),file(&first),file(&tip));
    assert_eq!(file(&first),file(&oid));
    assert_ne!(file(&tip),file(&oid));
    assert_eq!(rc,1);
    assert!(on_record(&c,"merged").is_none());
    stays_open(&c,&held,&first);
    println!("no mark, closure refused, human:answer queued");
}
RS
flags=()
for dir in target/debug/deps target/debug/build/*/*/out; do flags+=(-L "dependency=$dir"); done
for dep in chrono serde_json sdlc_factory; do flags+=(--extern "$dep=$(find target/debug -name "lib$dep-*.rlib" | head -1)"); done
CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory" rustc --edition 2021 --test "$t/probe.rs" "${flags[@]}" -o "$t/probe"
"$t/probe" --exact q363 --nocapture
