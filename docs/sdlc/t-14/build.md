# Build: T-14

## Slices

The base (`origin/main`, with T-12) was merged first, without conflicts.

1. **A fresh ask reaches a person** (`078769d`). `void_status` became
   `standing` in `src/sdlc.rs`: routes, unfinished, or set aside. The tick,
   `decide` (`factory route` and claims), and the completion check use it.
   `Ticket::is_proposal` is new.
2. **Every fresh result of a proposal routes, behind the lane check**
   (`1241a83`). The lane check in `src/proof.rs` now also covers an approved
   proposal while its status is triage's.
3. **Design and the last test**. `docs/DESIGN.md`: ticket intake, Triage's
   lane, the triage step of `advance_ticket`, and the list of cycle tests. The
   completion check's wording still fits. S8 got its missing case, a plain
   ticket's `pass` without `ready-for-agent`.

## Beyond the plan

- The lane check also holds for a proposal while no phase after triage has
  run, whatever phase its status names. Otherwise a triage run that pushed a
  `blocked` status of `build` would, once answered, start build on code from
  before triage that nobody had looked at.

- The plan adds no field to a record. The fix of r1 needed one: a state event
  in the ticket's history now keeps the number of answers there were when a
  seat or a person set that state. It is optional, so old records still load.
- Triage items the router queued now pass admission, as phase items do (r2).

## Tests

| Criterion | Tests in `tests/cycle.rs` |
| --- | --- |
| AC1, AC2 | `fresh_ask_reaches_a_person` |
| AC3 | `fresh_result_starts_define_once` |
| AC4 | `fresh_result_the_router_cannot_follow_goes_to_a_person` |
| AC5 | the `tick` and `mark` orders of the three above; `fresh_ask_set_aside_by_the_earlier_version_is_asked_after_the_update` |
| AC6 | `fresh_ask_can_be_corrected_while_its_run_is_open` |
| AC7, S2 | `fresh_ask_after_a_reply_is_a_new_question` |
| AC8 | `fresh_result_does_not_hide_what_a_proposals_branch_changed_before` |
| AC9 | `dispatches`, which nearly every case above goes through, compares `factory route` with the tick; the define items are claimed |
| S1 | `fresh_result_is_not_what_a_proposals_branch_held_before`, `fresh_ask_is_not_what_a_proposals_branch_held_before`, `fresh_ask_on_a_branch_that_held_an_older_one_reaches_a_person` |
| S3, S4 | `fresh_ask_is_settled_by_a_person_or_a_reply_its_run_did_not_hold` |
| S5 | `fresh_ask_on_a_proposal_sent_back_is_triaged_again`, `fresh_result_of_a_proposal_sent_back_is_triaged_again` |
| S6 | `fresh_result_is_not_a_run_that_only_started` |
| S7, S9 | existing tests, unchanged |
| S8 | existing tests; the plain case of `fresh_result_starts_define_once` |

| r1 | `fresh_ask_answered_after_the_ticket_was_made_ready_is_triaged_again` |
| r2 | `fresh_result_retires_the_triage_item_the_earlier_version_queued` |
| r3 | `fresh_result_that_only_started_never_starts_define` |

## Red before green

`cargo test --locked --test cycle fresh_ask`, before slice 1: 4 of 5 failed.
The S3 and S4 test passed, as the plan said it would.

```
plain: pass -> 'human', ready, push
  left: ["delivery-define@demo"]
 right: ["human@demo"]
```

The sent-back test for an ask was added after the slice 1 code. It was then run
against the code from before the slice, where it failed.

`cargo test --locked --test cycle fresh_result`, before slice 2: 4 of 6 failed.
The S1 and S6 tests passed, since they guard what already worked.

```
fresh_result_on_a_proposal_starts_define_once: push
  left: ["intake-triage@demo"]
 right: ["delivery-define@demo"]
fresh_result_does_not_hide_...: code, ready false
  left: ["intake-triage@demo"]
 right: ["human@demo"]
```

(The first of these is now `fresh_result_starts_define_once`.)

One expectation of mine was wrong, not the code: a define item queued before a
person sends a proposal back stays listed, on the base too. The test now
asserts what matters, that nobody can claim it.

## Checks

First run, `factory gate t-14` on `1d452a1`:

```
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

Second run, on the code of `223c802`, the last commit that changes code or tests.
The gate's commands were run directly, with the test command split by target
and run side by side (`factory gate` itself was not run again):

```
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings   exit=0
cargo test --locked --test cycle                          105 passed, 0 failed
cargo test --locked --lib --bins --test cli_flow --test machines
                                                          153 passed, 0 failed
cargo test --locked --doc                                   0 tests, exit=0
```

Third run, `factory gate t-14` on `99a36e0`, the last commit that changes code
or tests (108 cycle tests, 153 others):

```
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

`git diff origin/main -- tests` has no removed line, and the test modules inside
`src/` are unchanged.

## Findings fixed

- **v1** (major, `223c802`): a triage question that a proposal's branch held
  before approval went to a person instead of starting triage.
  - Cause: `standing` left every triage question out of "held before the
    factory worked on it", as the base did, so that a question an earlier triage
    run asked was not lost.
  - Fix: such a question now counts as inherited when the ticket's first triage
    run started from it, or when no run has started. One a triage run wrote is
    still the ticket's own.
  - Red first: the new test for the three asks failed at approval with
    `left: ["human:answer"]`, `right: ["queued:triage"]`. The test for a
    question the run asks itself on such a branch fails when every question of a
    proposal is treated as inherited.
  - The verifier's `evidence/router-probe.py`, run on the fixed binary, passes
    its S1 case and both AC7/AC9 cases. Its log in `evidence/` is still the one
    of the failed verify.

- **r1** (major, `99a36e0`): a reply after the run had completed skipped triage.
  - Cause: any reply beyond the run's packet counted as one the run had dealt
    with, and the ticket stayed `ready-for-agent` when the open question was
    reused.
  - Fix: a reply settles the question only if it was there when the run made
    the ticket ready (S4). The ticket is `ready-for-human` while the question
    is open, and `needs-triage` when a reply sends it back from
    `ready-for-agent`.
  - A reply that comes after the run set the state, but before it completed,
    now goes to triage too: that run did not decide with it.
- **r2** (major, `99a36e0`): a triage item the earlier version had queued could
  still start beside define.
  - Cause: a phase route left all triage work alone, and claims of triage items
    were not checked against the route.
  - Fix: a phase route withdraws queued triage items the router created. Such an
    item cannot be claimed or launched either, also before the first tick, when
    the route is a phase, a person, or done. A run that already started goes on.
    Triage still starts when the remote cannot be read. The item intake files
    for a plain ticket is left alone, as before (S8).
- **r3** (minor, `99a36e0`): a proposal's triage run that pushed only `running`
  could lead to define.
  - Cause: the status was set aside, and the ticket state alone then decided.
  - Fix: where define would be due, triage is due again and the ticket is
    `needs-triage`. A person's `ready-for-agent` still leads to define. The new
    packet lists the replies the unfinished run was given.
- **v2** (minor) stays open as a known limit, the first one below.

Red first, before the fix, all three new tests failed:

```
fresh_ask_answered_...: plain: pass -> 'human', push, tick, ready, tick, done, tick, answer
  left: ["delivery-define@demo"]   right: ["intake-triage@demo"]
fresh_result_retires_...: pass define: the retry started
fresh_result_that_only_started_...: ready, push, tick
  left: ["delivery-define@demo"]   right: ["intake-triage@demo"]
```

The review's own steps were replayed with the fixture of
`evidence/router-probe.py`, for r2 with a binary built from `1ddbd95` and then
the fixed one on the same records:

| Finding | Result |
| --- | --- |
| r1, both ticket kinds, `pass` and `blocked` | `triage (answer pending for blocked triage)`, one triage item, claimed |
| r2, base | `triage (new ticket)`, q-0002 triage |
| r2, fixed, claim of q-0002 before the first tick | refused |
| r2, fixed, both ticks | `define (triage pass -> define)`, only q-0003 define, claimed |
| r3, made ready; after a reply | `triage (triage ended without a result)`, one triage item |

The three cases of `evidence/router-probe.py` pass as well.

## Known limits

- A person who sends a proposal back in the same second its triage run ended
  gets the step of the old result (event times have whole seconds).
- A person who sends a proposal back while a question is open gets a new triage
  run, and the question stays open (first follow-up of the spec).
- Triage that pushes a result and changes a path outside its artifacts on a
  proposal goes to a person as `scope`, as on a plain ticket. An answer does
  not accept that change; it has to come off the branch.
- A `ready-for-agent` a person set before the triage run started also settles
  that run's ask, as it did before, unless the run sets the state itself.
- State events the earlier version wrote do not say how many answers there
  were. A question whose run dealt with a reply just before the update may go
  to triage once more, if no run started since.
- A triage retry that had already started at the update, and ends without
  pushing a status, waits for the watchdog to ask a person, as before (read
  from the code, not run).
- The new tests make the cycle suite slower: 216 s against 133 s without them,
  measured on the build machine.
