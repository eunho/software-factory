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
| S1 | `fresh_result_is_not_what_a_proposals_branch_held_before` |
| S3, S4 | `fresh_ask_is_settled_by_a_person_or_a_reply_its_run_did_not_hold` |
| S5 | `fresh_ask_on_a_proposal_sent_back_is_triaged_again`, `fresh_result_of_a_proposal_sent_back_is_triaged_again` |
| S6 | `fresh_result_is_not_a_run_that_only_started` |
| S7, S9 | existing tests, unchanged |
| S8 | existing tests; the plain case of `fresh_result_starts_define_once` |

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

`factory gate t-14` on `1d452a1`, the last commit that changes code or tests:

```
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

`git diff origin/main -- tests` has no removed line, and the test modules inside
`src/` are unchanged.

## Findings fixed

None were open.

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
- The new tests make the cycle suite slower: 222 s against 133 s without them,
  measured on the build machine after slice 2.
