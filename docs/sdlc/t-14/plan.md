# Plan: T-14

## Approach

`void_status` (`src/sdlc.rs`) sets a status aside from the ticket's history and
state alone. Keep that rule for old text, and ask one question before it: did
the ticket's latest triage run write this text? T-12's `held_at_start` answers
that. The result is one of three standings, used by `advance_ticket_locked`,
`decide` (so `factory route` and claims agree with the tick), and
`completion_refusal`:

| Standing | Meaning | Router |
| --- | --- | --- |
| routes | follow the text | as for any status; a mark for this text is cleared |
| unfinished | the open triage run wrote it, today's rule would set it aside | `waiting`, nothing queued, no mark written |
| set aside | old or settled text | as today: mark, no status, `Factory route:` line |

### The rule

`aside` is today's condition, unchanged: the mark equals the digest, or the
text is foreign to a proposal, or it is an ask and the state is
`ready-for-agent`.

`author` is the ticket's latest run whose outcome is not `launch-failed`, if
that run is a triage run, the status is not `running` (text that does not parse
counts as a result), and `held_at_start` is false for its `start_sha`.

1. No `author`: set aside if `aside`, else routes.
2. `author` is open: unfinished if `aside`, else routes.
3. `author` has ended: set aside if one of these holds, else routes.
   - **Sent back** (S5): the ticket is a proposal, its state is `needs-triage`,
     and its last history event is the operator's and later than the run's
     `ended_at`.
   - **Settled ask** (S3, S4): it is an ask, `aside` holds, and either a person
     made the ticket ready or a reply is recorded that the run's packet did not
     hold (`answers_recorded > answers_seen`). "A person made it ready": the
     last history event other than `in-progress`, `ready-for-human`, and
     `blocked` is `ready-for-agent` by `operator`.

Points that are easy to get wrong:

- Look for `author` before trusting the mark. The earlier version wrote marks
  for fresh results (AC5).
- Clear the mark when its text routes. Otherwise the text is set aside again as
  soon as a define run becomes the latest run.
- A settled ask must stay settled after define is queued. The state is then
  `in-progress`, so the mark and the history decide, not the state.
- `completion_refusal` keeps its own `held_at_start` check. "Set aside" there
  means any standing other than routes (S7).
- History times have whole seconds. Compare "sent back" with `>`: an approval
  in the second the run ended must not count.

### The lane check (AC8)

`proof::check_inner` checks the whole branch only while there is no status.
Extend that condition: also when the ticket is a proposal and the status is
from triage. Plain tickets keep today's check (S8). The message says the branch
"has no status.json"; drop those words when there is one. The label stays
`lane`, because the answer accepts the head through it.

A small `Ticket::is_proposal()` (`src/tickets.rs`) serves both places. No field
is added to a record.

### Tried out

The rule was built in a throwaway clone of `1ddbd95`; nothing of it is kept.

- 12 draft cycle tests over AC1 to AC8 and S1 to S6 passed with it. On the
  unchanged base 11 of them failed; the one for S2 to S4 passed. Two of the 11,
  for bad results on a plain ticket, failed only through a mark that the
  earlier version never writes there; the base handles those results correctly.
- All 244 existing tests passed unchanged, and clippy was clean.
- AC9 was seen only in part: claims of the queued define item worked, but
  `factory route` was not compared with the tick.

## Slices

### Slice 1: a fresh ask reaches a person

- Criteria: AC1, AC2, AC6, AC7; AC5 and AC9 for asks; S2, S3, S4; S5 for asks.
- Changes: first merge `origin/main` into the branch (T-12; a trial merge had
  no conflict). Then the standing and its three callers in `src/sdlc.rs`,
  `is_proposal`, and tests in `tests/cycle.rs`. Until slice 2, use `author` for
  asks only, so that no other result of a proposal routes without the lane
  check.
- Tests:
  - both kinds of ticket, the three asks, state set before and after the push,
    a tick before completion, and a mark written by hand;
  - an ask corrected in the same run; a reply, then a second ask or a pass;
  - S2, S3, and S4 on both kinds of ticket, each with three more ticks.
- Check: `cargo test --locked --test cycle fresh_ask` -> all pass, and at least
  one test ran. Before the change the AC1, AC2, and AC6 tests fail; keep that
  output for `build.md`.
- Also: `cargo test --locked --test cycle triage` -> pass, no test edited.
- Risk / rollback: a settled ask that comes back would pull started work to a
  person; the S3 and S4 tests with repeated ticks guard it. Revert the commit.

### Slice 2: every fresh result of a proposal routes, behind the lane check

- Criteria: AC3, AC4, AC8; the rest of AC5 and AC9; S1, S5, S6, S8.
- Changes: use `author` for every result, and extend the lane check in
  `src/proof.rs`. Both go in one commit: apart, code from before triage would
  pass unseen.
- Tests:
  - `pass` with next `define`, with and without `ready-for-agent`: one define
    item after three more ticks, and no `Factory route:` line in the packet;
  - `fail` without a next, an unknown status, and text that is not JSON: the
    same outcome as on a plain ticket;
  - a branch that changed `src/` or a protected path before triage: a person
    first, then define after the answer, and the item can be claimed;
  - S1; S5 with and without a tick before, and after a decline; S6.
- Check: `cargo test --locked --test cycle fresh_result` -> all pass, and at
  least one test ran. The AC3, AC4, and AC8 tests fail before the change.
- Also: `cargo test --locked --test cycle proposal` and
  `cargo test --locked --test cycle an_agents_follow_up` -> pass, no test
  edited.
- Risk / rollback: the lane check is the safety part of this ticket. Revert the
  commit; slice 1 stands on its own.

### Slice 3: the design says so, and the whole suite is green

- Criteria: AC10, S7, S9.
- Changes: `docs/DESIGN.md`:
  - ticket intake: what "a status its branch already carries" leaves out;
  - Triage's lane: it also holds for a proposal's triage result;
  - `advance_ticket`: the three standings, in the triage step;
  - the completion check: its wording still fits, adjust only if needed;
  - the list of cycle tests.

  Also fix the comments that name `void_status`, in `src/sdlc.rs` and
  `src/tickets.rs`.
- Check: `factory gate t-14` -> `gate: pass`.
- Check: `git diff origin/main -- tests` -> only added lines. The test modules
  inside `src/` are unchanged.
- Risk / rollback: text only.

## Keeping the tests fast

- Each new `Cycle` costs a few seconds. Claim once per kind of ticket, save
  `records()`, and use `restore` between cases, as
  `completion_is_as_before_for_everything_else` does. Each case pushes its own
  text.
- For S5, move the run's `ended_at` back in its record instead of sleeping.
- `directive` panics when a packet has no `Factory route:` line. Read the
  packet itself to show that the line is absent.
- Write a mark by hand only where the earlier version wrote one: any fresh
  text on a proposal, but only asks on a plain ticket.

## Verification surface

The real `factory` binary against a bare remote, as `tests/cycle.rs` drives it:
`add`, `queue claim`, `ticket state`, a push, `queue complete`, `serve --once`,
then `queue list` and `route`. No new harness is needed.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Known limits to record in `build.md`

- A person who sends a proposal back in the same second its triage run ended
  gets the step of the old result.
- A person who sends a proposal back while a question is open gets a new triage
  run, and the question stays open (first follow-up of the spec).
- Triage that pushes a result and changes a path outside its artifacts on a
  proposal now goes to a person as `scope`, as on a plain ticket. An answer does not accept that
  change, as it did under `lane`; it has to come off the branch.

## Follow-ups

None beyond those in the spec.
