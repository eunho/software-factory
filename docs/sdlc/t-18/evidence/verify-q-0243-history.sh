#!/bin/bash
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp -R tests/support "$tmp/"
cp tests/cycle.rs "$tmp/probe.rs"
cat >> "$tmp/probe.rs" <<'RS'

#[test]
fn permission_and_legacy() {
    use std::os::unix::fs::PermissionsExt;
    assert!(tmux_present());
    let c = with_judges("permission");
    to_build(&c, "History check");
    build(&c, |w| write(w, "src/a.rs", "pub fn a() {}\n"));
    let id = c.built_on("claude-code");
    let path = c.run_file(&id);
    let original = c.run_record(&id);
    let mode = fs::metadata(&path).unwrap().permissions();
    c.tick();
    c.finish_run(VERIFY, "verify", "pass", "review");
    fs::set_permissions(&path, fs::Permissions::from_mode(0)).unwrap();
    assert!(fs::read(&path).is_err());
    for _ in 0..3 {
        c.tick();
        let brief = asked(&c);
        assert!(brief.contains(&id) && brief.contains("cannot be read"), "{brief}");
        assert_eq!(human_items(&c), 1);
        assert!(!path.parent().unwrap().read_dir().unwrap().flatten()
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .any(|s| serde_json::from_str::<Value>(&s).unwrap()["phase"] == "review"));
    }
    println!("{id} mode 000: three ticks, one question, zero review starts");
    fs::set_permissions(&path, mode).unwrap();
    c.ok(None, &["answer", "T-1", "restored"]);
    c.tick();
    let judge = c.finish_run(REVIEW, "review", "pass", "ship");
    assert_eq!(judge["runtime"], "codex");
    let mut legacy = original.clone();
    legacy.as_object_mut().unwrap().remove("runtime");
    fs::write(&path, legacy.to_string()).unwrap();
    assert_eq!(queued_phase(&c.tick()), ["human:answer"]);
    let brief = asked(&c);
    assert!(brief.contains("names no harness") && brief.contains("does not count"), "{brief}");
    assert!(!c.home().join("instances/demo/verdicts/t-1/review.json").exists());
    println!("legacy record: review pass refused, no receipt");
    fs::write(&path, original.to_string()).unwrap();
    assert_eq!(queued_phase(&c.tick()), ["queued:ship"]);
    println!("restored claude-code build: codex verdict counts, ship queued");
}
#[test]
fn alternate_builder() {
    assert!(tmux_present());

    if !tmux_present() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let seat = "delivery-build@demo";
    let cycle = with_judges("probe-alt")
        .with_per_run_seat(seat)
        .with_fallback(seat, "codex");
    let claude = cycle.tmux.clone().unwrap().join("fake-harness");
    let away = claude.with_extension("away");
    fs::rename(&claude, &away).unwrap();
    to_build(&cycle, "Built on the fallback");
    let id = cycle.open_item(seat)["id"].as_str().unwrap().to_string();
    cycle.tick();
    cycle.skip_backoff(&format!("{id}-r1"));
    cycle.fails_to_start(&format!("{id}-r2"));
    cycle.tick();
    let built = cycle.finish_run(seat, "build", "pass", "verify");
    assert_eq!(built["runtime"], "codex", "{built}");
    fs::rename(&away, &claude).unwrap();

    cycle.tick();
    let verify = cycle.finish_run(VERIFY, "verify", "pass", "review");
    assert_eq!(verify["runtime"], "claude-code");
    let rid = format!("{id}-r3");
    let path = cycle.run_file(&rid);
    let original = fs::read(&path).unwrap();
    let damage = |missing| if missing {fs::remove_file(&path).unwrap()} else {cycle.set_runtime(&rid, "")};
    for missing in [true,false] {
        damage(missing);
        let result = queued_phase(&cycle.tick());
        println!("{rid} codex after two failed launches, missing={missing}, pre-review {result:?}");
        assert!(!result.contains(&"queued:review".to_string()));
        assert!(asked(&cycle).contains(&rid));
        assert!(!path.parent().unwrap().read_dir().unwrap().flatten()
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .any(|s| serde_json::from_str::<Value>(&s).unwrap()["phase"] == "review"));
        fs::write(&path, &original).unwrap();
    }
    cycle.tick();
    let judge = cycle.finish_run(REVIEW, "review", "pass", "ship");
    assert_eq!(judge["runtime"], "claude-code");
    for missing in [true,false] {
        damage(missing);
        let result = queued_phase(&cycle.tick());
        println!("{rid} missing={missing}, post-review {result:?}");
        assert!(!result.contains(&"queued:ship".to_string()));
        assert!(asked(&cycle).contains(&rid));
        assert!(!cycle.home().join("instances/demo/verdicts/t-1/review.json").exists());
        fs::write(&path, &original).unwrap();
    }
    assert_eq!(queued_phase(&cycle.tick()), ["queued:ship"]);
    println!("restored codex builder, claude-code review counts, ship queued");
}
RS
export CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_factory="$PWD/target/debug/factory"
args=()
for dir in target/debug/build/*/*/out target/debug/deps; do args+=(-L "dependency=$dir"); done
for name in chrono serde_json sdlc_factory; do
  lib=$(find target/debug -name "lib$name-*.rlib" | head -1)
  args+=(--extern "$name=$lib")
done
rustc --edition=2021 --test "$tmp/probe.rs" "${args[@]}" -o "$tmp/probe"
"$tmp/probe" permission_and_legacy alternate_builder --nocapture
