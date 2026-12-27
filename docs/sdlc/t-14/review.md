# T-14 independent review, round 2

**Pass to Ship with three minor limits.** No open major or blocker. The
previous review below records the failures on the earlier candidate.

I reviewed the changes from `1ddbd9553bea21132a9ae3286edfccd426539fc5`
to `bf30a0c490ccc2d3c36589122ce7ccd88b999db8`. Verify judged
`9038a22207fe23f81a22d71dfa009c9b75de1e4a`.
`git diff --exit-code 9038a22 bf30a0c -- . ':!docs/sdlc/t-14'` exited 0
with no output. The review claim changed only this ticket's status.

## Review by axis

- **Correctness passes with limits.** I traced the status from the run's
  starting commit through classification, routing, dispatch and claim.
  The router now follows a fresh result even with a saved digest. It waits
  on an open run that could still correct the result. The exceptions I
  found require simultaneous questions or a state change during launch.
- **Scope passes.** The changes to queue and runner address the old retry
  in r2. The optional answer count in ticket history preserves the order
  needed by r1 and lets older records load. The CLI, pushed status format,
  skills and dependencies are unchanged.
- **Security passes.** The proposal check at `src/proof.rs:490-529`
  examines the branch from the fork even when triage's own changes are
  clean. It checks protected paths and other tickets' artifacts and binds
  acceptance to the head named in the question. The normal phase scope
  check still runs. I found no new disclosure or change to permissions.
- **Tests pass.** `git diff --numstat origin/main...bf30a0c -- tests`
  reported 707 additions and zero deletions in `tests/cycle.rs`. Existing
  in-module tests are intact. The cycles exercise real CLI claims, route
  output, packet contents and repeat ticks. Add the two cases below.
- **Simplicity passes.** Sharing `standing` between advance, admission and
  completion keeps the rules consistent. The separate unfinished and
  only-started cases have different effects on dispatch and reply delivery.

## Fresh checks

`cargo test` exited 0 with 261 passed and zero failed or ignored
(126 library, 12 CLI, 108 cycle, 15 machines).
`cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
and `git diff --check origin/main...bf30a0c` exited 0 without diagnostics.
Verify's [locked test run](evidence/q-0158-checks.log) covers the same code.

## Previous findings

- **v1 closed.** The [approval replay](evidence/q-0158-router.log) and
  inherited-question cycles show that an old question leaves triage due.
- **r1 closed.** The [replay](evidence/q-0158-review-replay.log) covers
  both ticket types and three ask forms through a later answer and second
  result. Reusing a human item now restores the waiting state. A reply
  after readiness goes back to triage.
- **r2 closed.** The upgrade replay at lines 6542–6774 shows the old
  retry refused before the first tick and after withdrawal. Only define
  could claim. The cycle also preserves a retry that already started.
- **r3 closed.** The same replay at lines 6775–7753 and the new cycles
  cover readiness and a prior reply. The replacement triage run gets
  the reply and can publish a pass.
- **v2 minor, open.** A send-back in the same second as completion can
  reuse the prior route. The [timing control](evidence/q-0158-send-back.log)
  confirms that a later timestamp works. See `src/sdlc.rs:1261-1268`.

## r4 — Minor, open — Answering a separate question can release define

The design at `docs/DESIGN.md:1229-1231` holds the router's question open
when a reply concerns another item. The ticket keeps that distinction at
`src/tickets.rs:980-986`, but the state event at line 734 stores every
recorded answer. At `src/sdlc.rs:1242-1249` even a context-only answer
then counts as settling the ask.

I built with `cargo build --locked --bin factory` and used
[Fixture](evidence/router-probe.py) in temporary homes with bare remotes.
On both a plain ticket and an approved proposal, claim triage, push
`blocked` with next `human`, and tick. With the router's q-0002 open, run
`queue create --destination human --ticket T-1 --summary context` and
`answer T-1 --question q-0003 reply`. Have triage set ready, complete and
tick. Both cases had one recorded answer, zero released, and the following
result.

```text
define (no status.json yet)
q-0002 human@demo
q-0004 delivery-define@demo
define claim succeeded as q-0004-r1
```

In the proposal controls, no reply or the same unrelated reply after
readiness left only q-0002 open. Answering q-0002 before readiness sent
only define, as S4 requires. Record the released count at readiness and
test these orders. This requires two open questions and a reply to the
other one within the original run, an unusual setup under AGENTS.md.

## r5 — Minor, open — A route can change during the checkout update

Dispatcher admission drops the ticket lock for triage at
`src/runner.rs:270-274`. After the update at lines 354–365, reservation
checks custody and approval but does not recompute the route
(`src/queue.rs:774-818`). An operator state change to ready-for-human
leaves the queued item in place until advance (`src/tickets.rs:736-740`).

I approved a proposal in the same fixture and ticked to queue triage.
I enabled its per-run template with capacity one and ran `serve --once`
with a recording tmux stand-in. A Git wrapper paused the first checkout
command after `checkout.lock` appeared. During that pause I ran
`ticket state T-1 ready-for-human` and `route T-1`. The route printed
`human: ticket is blocked` while q-0001 was queued. After releasing Git,
the tick reported zero errors, q-0001 was claimed as q-0001-r1 and tmux
received a new-session request for that run. No live agent was launched.

This requires an operator action between admission and reservation.
Recheck routed triage under the ticket lock after checkout and hold it
through reservation. Keep the existing behavior for an unreadable remote.
The probe controlled this one interleaving and did not exercise concurrent
production agents.

## Historical round 1 on 11f59a9

**Fail. Return to Build, then Verify again.** Two major findings affect ordinary
routing. One additional minor finding concerns an unfinished run.

I reviewed the diff from `1ddbd9553bea21132a9ae3286edfccd426539fc5` to
`11f59a9124dd06ccaf0df38b1ab77546c12c3882`. Verify judged
`e91d7531c88fbe78b1fe3c2a579e4202cd8d8c03`. The command
`git diff --exit-code e91d753 11f59a9 -- . ':!docs/sdlc/t-14'` exited 0
with no output. The review claim changed only this ticket's status.

## r1 — Major — A reply after completion can bypass triage

**Open. AC1, AC2, AC5 and AC7 together.** A dispatcher tick between the
push and the readiness change is enough. Both plain tickets and approved
proposals showed one human item after completion. Answering that item sent
the work straight to define. The define seat could claim it.

The first tick creates the human item. Triage then sets `ready-for-agent`.
Reusing the item leaves that state intact (`src/sdlc.rs:1948-1964`, compare
the new item at lines 2040–2050). Recording the answer leaves it intact too
(`src/tickets.rs:1011-1018`). At `src/sdlc.rs:1172-1193`, any increase in
the answer count now looks like a reply during the run. The router sets
the ask aside and takes the no-status fallback at lines 1616–1631 and
949–955. This skips the run that must assess the reply and may ask again.

I used `cargo build --locked --bin factory` and the isolated local Git
fixture from [Verify](evidence/router-probe.py). Reproduce from the repository
root with the following command.

```sh
python3 - target/debug/factory <<'PY'
import runpy, tempfile
from pathlib import Path
m = runpy.run_path("docs/sdlc/t-14/evidence/router-probe.py")
for proposal in [False, True]:
    with tempfile.TemporaryDirectory() as root:
        f = m["Fixture"](Path(root), proposal)
        if proposal:
            f.approve()
            f.tick()
        item, run = f.claim(m["TRIAGE"])
        f.push("pass", "human")
        f.tick()
        f.ready(run)
        f.tick()
        f.complete(item, run)
        assert f.expect(m["HUMAN"], "human:")
        brief = f.item(m["HUMAN"])
        f.factory("answer", "T-1", "--question", brief["id"], "reply")
        f.tick()
        print("After answer", proposal, f.route())
        dest = f.open_items()[0]["destination"]
        print("Admitted", dest, f.claim(dest))
PY
```

Both cases printed `define (no status.json yet)` after the answer and
`Admitted delivery-define@demo ('q-0003', 'q-0003-r1')`. A separate replay
with `blocked` and `next: human` also queued only define on both ticket
kinds. Omitting just the tick between push and readiness in that replay
gave `triage (answer pending for blocked triage)` and only the triage item.

Build should distinguish a reply to the completed ask from S4's reply
received during the run. In particular, keep the ticket state consistent
when reusing a human item. Extend the order at `tests/cycle.rs:5169`
through a reply, packet inspection and triage claim. The existing AC7
case at lines 5236–5248 sets readiness first.

## r2 — Major — An upgrade leaves obsolete triage work claimable

**Open. AC3, AC5 and AC9.** The old router can leave both a digest and a
queued retry. The new router clears the digest and dispatches define while
the retry can still start. This reproduces with an ordinary approval and
pass using both binaries, without editing any records.

1. Build the base with `cargo build --locked --offline --bin factory` in a
   temporary export of `git archive 1ddbd95`. Start the same fixture with
   that binary and `proposal=True`. Approve, tick, claim triage, push
   `pass` with `next: define` without setting readiness, complete and tick.
2. Keep the same repo, home and queue. Switch only the CLI executable to
   the candidate. Run `serve --once`, `route T-1` and `queue list` twice.
   Claim the old triage item as its destination in the fixture.

| Binary | Route | Open items |
| --- | --- | --- |
| Base | triage (new ticket) | q-0002 triage |
| Candidate, both ticks | define (triage pass -> define) | q-0002 triage, q-0003 define |

The old claim succeeded with `('q-0002', 'q-0002-r1')`. At
`src/sdlc.rs:1602-1615` the mark is cleared. The phase dispatch at
lines 1825–1836 preserves queued triage work under `src/queue.rs:1414-1420`.
The phase admission check excludes triage (`src/sdlc.rs:20,421-433,749-751`).
The test at `tests/cycle.rs:5387-5408` injects the digest alone.

Build should retire the obsolete unclaimed retry when following the fresh
pass and ensure it cannot start. Preserve any run that already started.
Test the full previous queue state and check that only define can claim.

## r3 — Minor — An unfinished proposal can advance to define

**Open. S6.** Using the same candidate fixture, approve, tick, claim triage,
set readiness, push `running` with an empty next step, tick, complete and
tick. I observed `define (no status.json yet)` and only the define item.
With no readiness change the control gave `triage (new ticket)`. I also
got define without setting readiness in a second run after a blocked ask,
a human reply and a triage claim, pushing `running` with one answer consumed.

At `src/sdlc.rs:1167-1183` the running status is set aside. The fallback
at lines 922–955 depends on ticket state, which can already be ready or
in progress. The S6 test at `tests/cycle.rs:5578-5585` starts from
`needs-triage` only. This requires completing a run with an unfinished
status. The base also sets this text aside. Cover these states and route
an ended proposal triage run with only its own running status back to triage.

## Axes and checks

- **Correctness fails** on r1 and r2. Both affect which seat may work.
  The earlier inherited-question finding v1 remains closed. The new
  inherited-ask tests and the [current replay](evidence/q-0153-router.log)
  cover approval and the subsequent define claim.
- **Scope passes.** The three Rust modules, cycle tests, design and ticket
  artifacts implement the planned work. Extending the lane check to a
  proposal reporting another phase before delivery is justified by AC8.
- **Security.** I checked the whole-branch comparison, protected paths,
  accepted head and phase admission. The stale admission is covered in r2.
  No additional security finding. No dependency or CLI changes.
- **Tests need additional coverage** for the sequences above. The diff
  adds 537 lines to the cycle suite and deletes none. Existing in-module
  tests are unchanged. `git diff --check origin/main...11f59a9` exited 0.
- **Simplicity passes.** The three-way decision is shared by advance,
  admission and completion. Reusing the existing run records avoids a
  migration.

Fresh `cargo test` exited 0 with 258 passed and zero failures (126 library,
12 CLI, 105 cycle, 15 machines). `cargo fmt --check && cargo clippy
--locked --all-targets -- -D warnings` exited 0 without diagnostics. The
new probes above exercised combinations missing from the passing suite.

The probes used local bare remotes and scripted seats. They did not exercise
concurrent production dispatch. The previously reported minor v2 remains
open for an operator send-back in the same second as completion. See the
[recorded comparison](evidence/q-0153-send-back.log).
