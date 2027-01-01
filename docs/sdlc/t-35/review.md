# T-35 independent review

**Fail → Build → Verify again.** One major and two minor findings are open.
Risk is **medium**. Recovery affects every per-run seat and can start two
writers on one ticket. Sign-in, privileges and merge authority are unchanged.

Codex run q-0395-r1 took over q-0394-r1 at attempt 2. Build used Claude Code.
I reviewed the cumulative change from `5fc9d07` to pushed head `6dc3977`.
Verify q-0393-r1 passed at `91d8927` on the implementation gated at
`64bf138`. The retained factory gate for that commit passed lint and tests
under main `5fc9d07`. `git diff --exit-code 64bf138 HEAD -- . ':!docs/sdlc/t-35'`
exited 0 at review claim `fdb03dc`.

## Findings

### r6 · Major · Triage retries while Define owns the same ticket · open: true

AC8, AC12, AC15 and the one-writer invariant in DESIGN §13. In the ordinary
intake handoff, triage pushes its brief, sets `ready-for-agent` and then
completes its item. An overload between the last two operations left the
original intake item queued. The next tick started Define. The following
tick restarted triage with Define still running. Both had open run records,
live tmux sessions and successful heartbeats on T-1. This took one error,
with no manual queue changes, clock changes or competing dispatchers.

| Triage fixture | Starts on release | Next tick | Following tick | Live claims |
|---|---|---|---|---|
| Claude Code overload | 0 | Define q-0002-r1 | Triage q-0001-r2 | 2 |
| Codex overload | 0 | Define q-0002-r1 | Triage q-0001-r2 | 2 |
| Claude Code lost session control | Triage q-0001-r2 | 0 | 0 | 1 |

`src/queue.rs:1014–1039` requeues the item. The new wait at
`src/runner.rs:238–243` lets the router move on while triage is unclaimed.
The first item comes from intake (`src/tickets.rs:585–599`), so it survives
phase withdrawal (`src/queue.rs:1694–1703`) and skips admission
(`src/sdlc.rs:486–499`). Once Define starts, `src/runs.rs:352–359` stops
the history at that different phase. The retry no longer sees the overload.
Reservation checks seat capacity and item ownership at
`src/queue.rs:802–846`, leaving both phases free to change the same
worktree and ticket state. The probe checked custody without writing
competing changes.

Withdraw a released intake item once the route supersedes triage. Recheck
the route before restarting it and guard against a second active phase
under the queue lock. Preserve fresh intake, reporter replies and a retry
that is still due. Add both harness cases below and assert the stale item
stays closed even after the wait expires.

### r7 · Minor · The attempt-cap brief omits the error · open: true

AC6. On a two-try build with no fallback, push running at attempts 1 and 2
and end each with `invalid_request`. The question card names Claude Code,
the code and the count. The generated `packets/t-1-human.md` says only
`Reason: build reached the attempt cap (2/2) while running`. The person
reading the brief loses the diagnosis. `src/proof.rs:528–539` replaces the
card facts but builds the brief's reason with `tried`, which returns none
without a fallback (`src/runs.rs:1391–1395`). `src/sdlc.rs:2408–2409`
prints that reason. Include the same fixed error sentence in the brief
when the cap involves session errors. Keep the cap details and check both
outputs.

### r8 · Minor · External work tells the person to answer · open: true

AC6. In an isolated instance with no local ticket, queue work for GH-42
and end it with `model_not_found`. The card says “Check the model of Claude
Code in the agent settings, then answer.” The page offers only
`queue show` ([retained example](evidence/r3-browser/page-question-elsewhere.png)).
`factory answer GH-42 fixed` exited 1 with `ticket 'GH-42' not found in instance 'demo'`.
Handing the item back to its seat succeeded and the next tick started one run.
`src/questions.rs:233–235` always appends the answer instruction when
there is advice, even where `src/web/app.js:352` correctly omits the form.
For external and ticketless work, direct the person to hand the item back
after the correction. Check the instruction alongside the missing form.

## Review axes and prior findings

- **Correctness** fails on r6. I traced continuation, limit precedence,
  error classification, release, orphan recovery, retries and escalation.
  r7 and r8 affect guidance. The earlier findings remain closed.
- **Scope** passes. Changes cover the runtime, page, tests, design and
  ticket artifacts. The diff for skills, specs and project policy is empty.
- **Security** passes for the reviewed flows. Only selected fields feed
  the error record. Codes are bounded and filtered on read, provider links
  are constants, and retry packets omit the refusal. Judge selection still
  excludes the builder. I used invented records and isolated stand-ins.
- **Tests** cover both parsers and 37 session-error cycle cases. Existing
  assertions remain in place. The suite misses r6's transition from intake
  to Define and the wording gaps in r7 and r8. I checked Verify's probe
  logs, browser script and retained pictures. Its timed polls saw both
  overloads at about 30 seconds. Live providers and sustained load remain
  untested. Verify's two initial Codex limit failures passed serially and
  in the unchanged rerun. Their original cause remains unresolved.
- **Simplicity** passes. The shared selection function keeps the dispatcher,
  reservation and page consistent. Keep the fix for r6 at the routing and
  custody boundary, without duplicating the error policy.

| Closed IDs | Evidence checked on this candidate |
|---|---|
| v1, v2 | `settled_claims`, reset of retries, both handback cycle tests and [Verify's probe](evidence/r3-probe.log) cover fresh tries and a same-second reservation. |
| r1 | Both external-reference cycle cases ask once and resume on handback. r8 concerns the instructions only. |
| r2, r3 | Both `errors_packet_and_page_count_the_same_tries` cases cover reused packets and counts after an answer. |
| r4 | Both `errors_wait_also_when_the_item_is_addressed_again` cases preserve the wait on a seat-to-seat handoff. |
| r5 | `a_run_that_finished_meanwhile_is_not_reported` checks the release result and completed run. |

## Fresh checks

`cargo fmt --check`, `node --check src/web/app.js` and
`git diff --check origin/main...6dc3977 -- src tests docs/DESIGN.md` exited 0.
A fresh `cargo test` exited 0 with 508 passes and no failures or ignored
tests (206 library, 12 CLI, 272 cycle and 18 machines).

## Reproduction

Run from the repository root after `cargo test`. This uses the compile and
cleanup steps of Verify's script with temporary copies of the cycle fixture.
I ran the block below on the unchanged candidate. It exited 101 with one
passing control and four failed checks, reproducing r6 on both harnesses,
r7 in the cap brief and r8 on the external card.

```sh
{
  sed '/^cat >>/,$d' docs/sdlc/t-35/evidence/verify-probe.sh
  cat <<'PROBE'
cat >>"$tmp/probe.rs" <<'RS'
fn review_handoff(h: &str, silent: bool) {
    let triage="intake-triage@demo";
    let define="delivery-define@demo";
    let c=Cycle::new("reviewhandoff",json!({"commands":{"test":"true"}}))
        .with_per_run_seat(triage).with_per_run_seat(define);
    c.edit_seat(triage,|s|s["run_template"]["runtime"]=json!(h));
    c.ok(None,&["add","work","--repo",c.repo().to_str().unwrap()]);
    c.tick();
    let item=c.open_item(triage);
    let r=item["run"].as_str().unwrap();
    c.push_ticket("triage",|w|write(w,"docs/sdlc/t-1/ticket.md","ready"));
    c.ok(Some(triage), &["--run",r,"ticket","state","T-1","ready-for-agent"]);
    let first=if silent { c.dies(r) } else { c.errs(r,"overloaded") };
    let next=c.tick();
    let again=c.tick();
    let items=c.json(None,&["queue","list"]);
    let mut live=Vec::new();
    for i in items.as_array().unwrap() {
        if i["ticket"]!="t-1" || i["status"]!="claimed" { continue }
        let run=i["run"].as_str().unwrap();
        let seat=i["destination"].as_str().unwrap();
        assert!(c.has_session(run));
        assert!(c.run_record(run)["ended_at"].is_null());
        c.ok(Some(seat),&["--run",run,"heartbeat"]);
        live.push((seat,run));
    }
    println!("{h} silent={silent} starts {} {} {} live={live:?}",first["runs_started"],next["runs_started"],again["runs_started"]);
    assert_eq!(live.len(),1);
}
#[test] fn race395_claude(){review_handoff("claude-code",false);}
#[test] fn race395_codex(){review_handoff("codex",false);}
#[test] fn race395_control(){review_handoff("claude-code",true);}
#[test]
fn review395_cap() {
 let c=errors_tries_cycle("395cap","claude-code").unwrap();
 let run=claims_build(&c,1);
 errs_and_goes_on(&c,&run,"other");
 let run=claims_build(&c,2);
 c.errs(&run,"other");
 c.tick();
 let why=asked_once(&c);
 let brief=fs::read_to_string(c.home().join("instances/demo/packets/t-1-human.md")).unwrap();
 println!("card={why}, brief={:?}",brief.lines().nth(2));
 assert!(why.contains("invalid_request"));
 assert!(brief.contains("invalid_request"));
}
#[test]
fn advice395_external() {
    let c=Cycle::new("395external",json!({"commands":{"test":"true"}}))
        .with_per_run_seat(BUILD);
    let q=c.json(None,&["queue","create","--destination",BUILD,
        "--summary","work","--ticket","GH-42"]);
    let id=q["id"].as_str().unwrap();
    c.tick();
    c.errs(&format!("{id}-r1"),"model");
    let card=cards(&c).pop().unwrap();
    let why=card["reason"].as_str().unwrap();
    assert_eq!(card["external"],true);
    let answer=c.run(None,&["answer","GH-42","fixed"]);
    println!("reason={why} answer={:?} {}",answer.status.code(),String::from_utf8_lossy(&answer.stderr));
    c.ok(None,&["queue","handoff",id,"--to",BUILD]);
    assert_eq!(c.started(&c.tick()),1);
    assert!(!why.contains("then answer"));
}
RS
PROBE
  sed -n '/^export CARGO_MANIFEST_DIR/,$p' docs/sdlc/t-35/evidence/verify-probe.sh
} | bash -s -- race395_ review395_cap advice395_
```
