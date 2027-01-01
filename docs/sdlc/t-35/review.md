# T-35 independent review

**Fail → Build, then Verify again.** One major and four minor findings remain
open. Risk is **medium**. The dispatcher changes when per-run seats stop, retry
and ask for help across every project. The change does not alter sign-in,
launch permissions or merge authority.

Run q-0387-r1 took over q-0386-r1 at attempt 1. I reviewed
`5fc9d07...a009737` from the pushed branch, including the design, implementation,
tests and ticket evidence. Build used Claude Code. This review used Codex.
`git diff --exit-code eb96b33 a009737 -- . ':!docs/sdlc/t-35'` exited 0, so
Verify's second pass covers this code. The earlier v1 and v2 remain closed.
The handback tests and recheck log cover fresh tries and tied timestamps.

## Findings

### r1 · Major · External references never reach a person · open: true

AC1, AC6, AC9 and AC15. The documented queue workflow (README.md:322–323)
accepts a ticket reference without a local ticket. In a new fixture with no
local tickets, create work for a per-run seat with `--ticket GH-42` and no
fallback. After Codex reported an unavailable model, two successive ticks
reported `gh-42: ticket 'gh-42' not found in instance 'demo'`. The item was
still queued for the seat, with zero questions. Claude Code signed out on
`--ticket 42` produced the same repeated error for t-42. The work cannot
restart or get the required human decision. A local triage ticket in a control
run produced one question and resumed triage after an answer.

`src/runner.rs:380–386` treats every reference as a local ticket.
`src/sdlc.rs:1794` requires that record before creating a hold. The item itself
never reaches `queue::ask_instead`. Use the item path for an external reference,
distinguish a missing local record from a read failure, and exercise the
question and handback on both harnesses. Keep local phase holds intact.

### r2 · Minor · A reused packet can prescribe the wrong attempt · open: true

AC14. With a two-try build, push running at attempt 1, end overloaded, then
let the next run end with a charged error before it pushes. After each wait
the same packet for q-0005 prescribed `set attempts.build to 1`. On r2 the
item had `retries=1` and the retry model, so the new attempt was 2.
The factory still enforced the cap on the second charged error. This wrong
instruction required two different error ends.

`src/sdlc.rs:2671–2684` reuses the queued item before the computation at
2726–2735. The basis at 474–482 omits attempt changes. Refresh the instruction
when the next reservation reuses a packet, including same-tick starts, without
disclosing why an attempt was free.

### r3 · Minor · The board counts spent tries after an answer · open: true

AC5, AC14 and AC15. After the cap in r2, answer the question and tick.
The first new build (q-0007-r1) used the ordinary model, but
`/api/ticket?instance=demo&ticket=t-1` returned `work.attempts=3`.
`src/dashboard.rs:136–139` filters by phase and outcome across the whole
ticket. The board uses that number for the try label (`src/web/app.js:458`).
Apply the same answer boundary as the factory's count in
`src/runs.rs:1281–1295,1330–1335`. Keep the full run history visible.
This affects the displayed count only.

### r4 · Minor · Readdressing a queued item clears its wait · open: true

AC8, AC12 and AC15. On ticketless work, after an overload, handing the queued
item to its own seat before the next tick produced `started=1 status=claimed`
inside the first minute. It had never been with a person.
`src/runs.rs:301–307` treats every transition to queued from a non-claimed
state as a human handback. A same-seat handoff also writes that transition.
Record the actual human-to-seat boundary identified at `src/queue.rs:1360–1364`
and apply the claim-number cutoff only there. This needs an unusual manual
handoff during the wait.

### r5 · Minor · A lost release race still reports a failure · open: true

AC3. Static concurrency finding. If the agent completes after the watchdog's
open check but before the queue lock, `src/queue.rs:973–975,1008–1010`
correctly returns `Ok(false)`. `src/watchdog.rs:159–168` maps that to
`Ok(())` and appends the completed item to the tick's failed list. The run
stays done. Preserve the boolean and report only a successful release.
Test a completion between the read and release. I did not force that race.

## Axes and checks

- **Correctness** fails on r1. The remaining findings concern accounting,
  an unusual handoff and a reporting race. I traced limit precedence, the
  continuation window, queue recovery, harness choice and escalation.
- **Scope** passes. Changes are confined to the runtime and page, cycle
  tests, design and this ticket's artifacts. No policy or bundled skill edits.
- **Security** passes for the reviewed data flow. Session messages stay out
  of the error fields. Codes are bounded and checked again on read. Access
  links come from constants. The packet omits refusal details and the judge
  check still excludes the builder.
- **Tests** cover both parsers and the normal dispatcher paths. No existing
  checks were weakened. Add the external-reference case before passing.
  Verify's logs show 499 passes including 29 error cycle cases and eight
  browser checks. I inspected the retained screenshots and probe results.
- **Simplicity** passes. Selection is shared by reservation, dispatch and
  display. Keep the handback decision in one place to avoid the mismatch in r4.

## Fresh review checks

`cargo test` exited 0 with 499 passed, 0 failed and 0 ignored (205 library,
12 CLI, 264 cycle including all 29 errors_ cases, 18 machines).
`cargo fmt --check`, `node --check src/web/app.js` and
`git diff --check origin/main...a009737 -- src tests docs/DESIGN.md` exited 0.
The additional checks below ran separately.

## Reproducing r1 through r4

I used temporary copies of the cycle fixture and its support files, with
private tmux sockets, stand-ins and synthetic errors. The following focused
checks express the expected behavior. Each assertion at the end of a case
is intended to fail on this candidate. From the repository root after
`cargo test`, run the shell block below. It reuses the compile and cleanup
steps of Verify's probe and writes no source in the checkout.

```sh
{
  sed '/^cat >>/,$d' docs/sdlc/t-35/evidence/verify-probe.sh
  cat <<'PROBE'
cat >>"$tmp/probe.rs" <<'RS'
#[test]
fn review35_external() {
    let c = Cycle::new("review35ext", json!({"commands":{"test":"true"}}))
        .with_per_run_seat(VERIFY);
    let item = c.json(None, &["queue","create","--destination",VERIFY,
                              "--summary","work","--ticket","GH-42"]);
    let id = item["id"].as_str().unwrap();
    c.tick();
    let first = c.errs(&format!("{id}-r1"), "model");
    let next = c.tick();
    println!("{} {} {}", first["errors"], next["errors"], c.item_status(id));
    assert_eq!(cards(&c).len(), 1);
}
#[test]
fn review35_packet_and_page() {
    let c = errors_tries_cycle("review35counts","claude-code").unwrap();
    let r = claims_build(&c, 1);
    errs_and_goes_on(&c, &r, "overloaded");
    let current = || c.open_item(BUILD)["run"].as_str().unwrap().to_string();
    errs_and_goes_on(&c, &current(), "other");
    let item = c.open_item(BUILD);
    let packet = fs::read_to_string(item["body_file"].as_str().unwrap()).unwrap();
    println!("{} {}", item["retries"], c.run_record(&current())["model"]);
    c.errs(&current(), "other");
    c.tick();
    asked_once(&c);
    c.ok(None, &["answer","T-1","continue"]);
    c.tick();
    let t: Value = serde_json::from_str(&c.ok(None,
        &["api","/api/ticket?instance=demo&ticket=t-1"])).unwrap();
    assert_eq!((packet.contains("set `attempts.build` to 2"), &t["work"]["attempts"]),
               (true, &json!(1)));
}
#[test]
fn review35_wait() {
    let (c,id) = errors_cycle("review35wait","claude-code").unwrap();
    c.errs(&format!("{id}-r1"), "overloaded");
    c.ok(None, &["queue","handoff",&id,"--to",BUILD]);
    assert_eq!(c.started(&c.tick()), 0);
}
RS
PROBE
  sed -n '/^export CARGO_MANIFEST_DIR/,$p' docs/sdlc/t-35/evidence/verify-probe.sh
} | bash -s -- review35_
```

I ran that block on the review worktree. It exited 101 with three failed
assertions and 264 filtered out.

| Check | Observed | Expected |
| --- | --- | --- |
| review35_external | 0 questions, item queued | 1 question |
| review35_packet_and_page | (false, 3) | (true, 1) |
| review35_wait | 1 start | 0 starts |

The probes do not cover live providers or continuous scheduling under load.
