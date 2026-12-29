# T-18 independent review

**Fail. Return to Build for r14.** A single failed queue write left an
unclaimed Build record. Before recovery, the factory accepted both passes
from the harness that actually built the code and queued Ship. Recovery
restored the correct decision. No clearance or merge was attempted.

## Candidate

Run `q-0289-r1` (Codex) reviewed the diff from merge base `979e773` to
`6826703e0c1cc42dbc50601d89eb172ec9a24627`. Build `q-0282-r1` ran on
Claude Code. The factory's lint and test receipt covers `cb88615` under
`main@979e773`. [Verify](verify.md) checked that Build in `q-0287-r1`.
At the Review claim `40ae80c`, `git diff --exit-code cb88615 HEAD -- .
':(exclude)docs/sdlc/t-18'` exited 0. Base `837232b` adds the severity rule
in [answer 5](answers.md) and leaves the gate policy unchanged.
The previous review is in `178825e`.

## r14 — Major, open — An unsaved Build claim changes who may judge

The factory counts an open run record as a Build even when the queue still
shows the item has never been claimed. This weakens the author and judge
separation in AC6–AC8 and S3. The following case needs **one failure** under
answer 5. The settings change succeeds, both harnesses are available, the gate
passes and the queue remains readable. The timing matters because a manual
claim and `advance` can run before the watchdog's next sweep.

### Reproduction

I compiled temporary extensions of `tests/cycle.rs` outside the worktree
using the compiler setup in [Verify's script](evidence/verify-q-0287.sh).
Each used a disposable home, local bare remote, private tmux and stand-ins.
The steps below use the fixture methods and the candidate CLI.

1. Use `with_judges` and `with_per_run_seat("delivery-build@demo")` with
   the passing test command. Run `to_build`, then `finish_run` for Build.
   Check that `q-0004-r1` started `fake-harness` (Claude Code) and stop
   that completed stand-in's session. With the session still present the
   one-writer check correctly refused the claim.
2. Via `factory api --do agents`, set Build to Codex and both judges to
   Claude Code with Codex fallback. The reply was `{"waiting":[]}`. Pause
   only for the gate tick so Verify queues without dispatch, then resume.
   A hand claim by Verify must use its main harness. The control refused it
   with `claude-code built the code (run q-0004-r1)`.
3. File one more item with `queue create --ticket T-1 --phase build
   --destination delivery-build@demo --summary check`. Give the fixture's
   `instances/demo` directory mode `0555` for just its `queue claim` by
   Build, leaving `runs/` writable. Restore the mode. Creating the temporary
   queue file failed with `Permission denied (os error 13)`. Item `q-0006`
   stayed queued. Its open run file `q-0006-r1` named Codex. No Build
   claim was returned and no rework took place.
4. Before a sweep, repeat the same Verify claim on `q-0005`. It succeeded
   on Claude Code. Push the pass, complete with that run and call
   `factory advance T-1`. Repeat with the routed Review item. Both judge
   claims were by hand, so their harnesses are from the run records. The
   original Build harness was checked against the executable marker.
5. Call `queue::close_orphan_runs`. It closed only `q-0006-r1` as
   `launch-failed`. On the same pushed head, `factory route T-1 --json`
   then gave `reason: judge` and refused the Review pass for running on
   the same model family as Build.

| Case | Real builder | Unclaimed record | Verify receipt | Review receipt | Before recovery |
| --- | --- | --- | --- | --- | --- |
| Single failed CLI claim | Claude Code | Codex | q-0005-r1 at 2b9ef16 | q-0007-r1 at 48caf50 | queued Ship q-0008 |
| Failed dispatch reservation | Codex | Claude Code | q-0006-r1 at 969c884 | q-0007-r1 at 66e3c3a | queued Ship q-0008 |

For the second row I used the fallback Build and corrected base check from
`tests/cycle.rs:2424`. I paused for the red gate, resumed and applied the
same directory mode for one `queue::reserve_for_run` on rework. The item
had only its creation event and no session or program marker. A paused
gate tick withdrew it after the base correction. After resume, both
Codex hand claims and passes counted until recovery closed `q-0005-r1`.
The first row alone establishes severity.

### What a normal sweep prevents

I repeated the first case, this time checking the control refusal after
creating the extra item. Its history was unchanged in the parsed
queue across the failed claim. After the same-harness Verify pass
I ran one unpaused `factory serve --once --json` instead of advancing by
hand. The tick wrote the Verify receipt at `bc56862` and queued Review
before recovering the orphan. It reported `runs_started: []`. The first
probe expected Review to start and stopped there. I checked the fixture
and repeated the cycle with assertions on recovery (receipt `1b84ef6`).
Both times the orphan ended `launch-failed` and `route` rejected Verify.
`advance` withdrew Review and requested a person, leaving the receipt on
disk. The dispatcher checks admission again after the sweep
(`src/hub.rs:290–297,358–368`, `src/runner.rs:218–228`). This limits the
window. Both Ship queues above required manual claims before recovery.

### Cause and correction

- `src/queue.rs:740–746,826–827` writes the run before the queue. If the
  queue save fails, neither path reaches event logging or the r12 recovery.
- `src/runs.rs:409–413,441–454,479–492` treats this open run as certain.
  The check for a missing claim goes only from claims to records. An open
  run with no claim displaces the author. Both the hand claim
  (`src/runs.rs:348–354,531`) and verdict (`src/proof.rs:471–474,1062–1069`)
  trust that selection.
- Use the existing evidence in `src/queue.rs:1416–1420` before selecting
  the latest builder. When an item's next unused run ID still equals the
  open record's ID, that claim never landed. Recheck under consistent queue
  state to avoid mistaking a concurrent claim for an orphan. Hold if the
  builder remains uncertain under answer 2. Test both save paths before
  recovery, after recovery and on reuse of the ID. Require refusal of the
  barred claim and pass, no receipt and no Ship from it.

## Review axes

- **Correctness fails.** The fallback, reset after rework, retry settings,
  failed-start cap and actual launch arguments matched the spec in the
  regression cases. The interval between a failed claim and orphan recovery
  still selects the wrong builder.
- **Scope passes.** Answer 1 covers the T-17 integration and the hub and
  updater fixes. The port helper is confined to tests. Dependencies, bundled
  specs, skills and gate policy are unchanged.
- **Security fails.** r14 authorizes the author's own harness. The launch
  still uses the isolation wrapper, policy and argument quoting. The new
  dashboard fields render as text. Run-start messages use fixed reasons,
  harness names and run IDs.
- **Tests have a gap.** The tests assert both launch arguments and decisions.
  `src/runs.rs:1721` recovers the orphan before checking the builder.
  `tests/cycle.rs:2390–2506` covers releases and event failure after the
  queue save. Add a check for the open record before the first sweep.
- **Simplicity passes.** One selection feeds both the run record and command.
  Keep the fix in the shared builder lookup so the router, settings,
  admission and verdict checks agree.

## Earlier findings

The current [history checks](evidence/verify-q-0287-history.log), [browser
checks](evidence/verify-q-0287-browser.log) and regression suite cover
the following dispositions. The closed cases remain distinct from r14.

- **r1, r2, r5 and r6 closed.** Unreadable or missing claimed builds and
  absent, blank or unknown harnesses prevent authorization.
- **r3 minor, open.** Hand-edited model names skip save-time validation
  (`src/team.rs:102–139,392–400,511–521`).
- **r4 minor, open.** The update test waits without its own timeout
  (`tests/cycle.rs:4697–4704`).
- **r7 and r8 closed.** A failed-start record inconsistent with a completed
  claim holds the judge. Damaged records of released starts leave a later
  builder identifiable.
- **r9 closed.** Chrome linked the terminal to the correct ticket in both
  list orders (`src/web/app.js:571–576`).
- **r10 closed.** Both withdrawal orders retain the actual builder after
  a recorded release.
- **r11 and r12 minor, closed under answer 5.** Forced shutdown and failed
  event logging now give back the claim. Both regression cycles passed.
  Verify also checked one attempt and rejected both Codex passes.
- **r13 minor, closed.** Recovery after the sixth failed start produces one
  question with both counts and no seventh start (`tests/cycle.rs:2926`).
- **v1 and v2 minor, open.** Work without a ticket retries past six starts
  and its fallback is absent from the agent list. Answers 1 and 2 retain
  these and r3–r4 in `docs/DESIGN.md:2122–2140`.

## Independent checks and limits

| Command | Observed result |
| --- | --- |
| `cargo fmt --check` | Exit 0 |
| `cargo clippy --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --locked` | 317 passed, 0 failed, 0 ignored. 160 library, 12 CLI, 127 cycle, 18 machines. All names matched [Verify's log](evidence/verify-q-0287-cargo.log). |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | 35 checks, `all passed` |

The r14 probes ran separately. Chrome used fixtures. I read Verify's
loopback hub results and did not test live provider credit or dialogs.
`git diff --check` against the merge base flagged six quoted blank lines
in the original ticket. The product diff and this review's edits were clean.

Return to Build for r14, then gate, Verify and Review again. The recorded
Build count remains 3 of 3. The router decides when another run may start.
