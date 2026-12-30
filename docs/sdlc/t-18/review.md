# T-18 independent review

**Pass to Ship.** [Answer 6](answers.md) accepts r14 as a minor known limit.
The design now describes when the builder’s harness can judge its own work
and when the router stops counting that pass. The behavior remains unchanged.
No new findings. Five minor findings remain open (v1, v2, r3, r4, r14).

## Candidate and coverage

Review `q-0301-r1` (Codex) examined all seven changed files from `56b1e2b`
through `c9b8231ac4933195142c40269b6a7d5f8e137cd8`. Build `q-0294-r1`
(Claude Code) pushed `19cbef9`. The factory recorded green lint and test
checks there under `main@837232b`. The [Verify](verify.md) receipt names
`q-0299-r1` at `c9b8231`. The checks below confirm coverage through Review.
Answer 6 limits this judgment to the documentation and ticket records.
The earlier verdicts stand for unchanged work, subject to that answer.
The reproduction below is retained from Review `q-0289-r1` at `56b1e2b`.

## r14 — Minor, open under answer 6 — An unsaved Build claim changes who may judge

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
Answer 6 supersedes the earlier severity judgment for these cases.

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

### Earlier diagnosis and proposed fix, outside the scope of answer 6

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

## Review axes for the change since 56b1e2b

- **Correctness passes.** `docs/DESIGN.md:2141–2146` matches both cases
  above. A failed queue save leaves a misleading open record. Successful
  recovery marks it `launch-failed` and the router rejects the pass even
  when the receipt remains on disk. See `src/queue.rs:1416–1430`.
- **Scope passes.** The only change outside this ticket is one bullet in
  [Known limits](../../DESIGN.md#known-limits), as answer 6 directs.
  The answer, Build and Verify reports, decision rows, log and status agree.
- **Security passes with r14 open.** The text identifies the manual claim
  window and its impact on AC6–8 and S3. It describes sweep order accurately
  (`src/hub.rs:358–368`). Calling the sweep alone cannot guarantee recovery.
  The change introduces no permissions, executable paths or secrets.
- **Tests pass for this scope.** The [Verify log](evidence/verify-q-0299.log)
  matches the diff and previous observations. No test changed or weakened.
  The earlier gap before recovery remains accepted under answer 6.
- **Simplicity passes.** One entry places the exception with the other
  fallback limits and explains both the trigger and the consequence.

The following dispositions and runtime evidence come from the prior review.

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

## Retained checks from q-0289-r1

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

## Independent checks in q-0301-r1

| Command | Observed result |
| --- | --- |
| `git diff --check 56b1e2b c9b8231` | Exit 0 |
| `git log --name-status --format=%h 56b1e2b..c9b8231` | Four commits. Only Build changed a file outside this ticket. |
| `git diff -U0 56b1e2b c9b8231 -- docs/DESIGN.md` | Six lines added under Fallback harness, none removed |
| `git diff --exit-code 56b1e2b b213325 -- . ':(exclude)docs/sdlc/t-18' ':(exclude)docs/DESIGN.md'` | Exit 0 |
| `git diff --exit-code 19cbef9 b213325 -- . ':(exclude)docs/sdlc/t-18'` | Exit 0, including the design document |

I used the factory gate receipt and prior verdicts under answer 6. I did
not rerun Cargo, browser checks or the failure probes in this review.
