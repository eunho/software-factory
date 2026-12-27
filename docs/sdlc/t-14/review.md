# T-14 independent review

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
