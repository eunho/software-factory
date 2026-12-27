# T-14: Follow the result a triage run pushed itself

## Problem

The router sets some triage results aside as old text. It decides that from the
ticket's history and state, not from who wrote the text, so it also drops a
result the triage run has just pushed. A question for a person is lost and
define starts without the answer. On an approved proposal, a clean `pass` is
dropped too: triage is queued again after every run, without end.

## Outcome

What a triage run pushes is followed, on an approved proposal as on any other
ticket. A question reaches a person; a `pass` starts define once. Text that was
there before the run is still set aside.

## Terms

- **Fresh result**: a pushed `status.json` that the ticket's latest triage run
  wrote, with a `status` other than `running`, while no later run of the ticket
  has started. Text already on the branch when that run started is not fresh.
  Launches that failed do not count as runs.
- **Ask**: a triage status that is `blocked` or has `next: human`.
- **Plain ticket**: one a person filed. **Approved proposal**: one an agent
  filed and a person approved.
- **Outcome after a run**: what is open after the run completed and the factory
  ticked once.

## Acceptance criteria

- AC1 (repro, plain ticket): a triage run sets `ready-for-agent` and pushes an
  ask (`pass` with next `human`, `blocked` with next `human`, or `blocked` with
  no next). Whether the state is set before or after the push, the outcome is
  exactly one open item, for a person, and no define item.
- AC2: AC1 holds on an approved proposal.
- AC3: on an approved proposal, a fresh `pass` with next `define` queues define,
  whether or not the run set `ready-for-agent`. Three more ticks queue no
  further item. The define packet has no `Factory route:` line.
- AC4: any other fresh result on an approved proposal has the outcome the same
  result has on a plain ticket. A `fail` without a next, an unknown `status`,
  and text that is not JSON go to a person. (An operator completes the item
  where the completion check refuses the agent.)
- AC5: the outcomes of AC1 to AC4 are the same when the router looked at the
  result before the run completed, and when the ticket record already holds the
  set-aside mark for that text (as the version before this fix wrote it).
- AC6: when the run set `ready-for-agent` and then pushed an ask, a tick while
  the run is still open queues no item. If the run then pushes `pass` with next
  `define` and completes, define is queued and no person was asked.
- AC7: answering the question of AC1 or AC2 queues triage with the reply. If
  that second run sets `ready-for-agent` and pushes a new ask with
  `answers_consumed` up to date, it goes to a person; if it pushes `pass` with
  next `define`, define is queued.
- AC8: an approved proposal whose branch already changed a path outside its own
  artifact directory, or a protected path, before triage started goes to a
  person before define, also when triage pushed a fresh `pass`. The person's
  answer accepts the branch at that commit, and define follows.
- AC9: in each case above `factory route` names the step the tick dispatched,
  and a define item queued by it can be claimed.
- AC10: cycle tests cover AC1 to AC9 and each point under "Must stay the same"
  that no test covers yet. `docs/DESIGN.md` describes the rule where it covers
  ticket intake and the router. `cargo test --locked` and the repository lint
  command pass, with no existing test changed or removed.

## Must stay the same

- S1: text a proposal's branch held before its first triage run does not route.
  Define starts after triage, and its packet says that define is due.
- S2: an ask that was there when a later run started stops routing once that
  run sets `ready-for-agent` without pushing another status.
- S3: a person who sets `ready-for-agent` after the triage run ended settles
  its ask: define is queued.
- S4: a reply recorded while the triage run is open, which its packet did not
  hold, settles the ask when the run then sets `ready-for-agent`: define is
  queued and its packet lists the reply.
- S5: a person who sends an approved proposal back to `needs-triage`, also
  after declining it, gets a new triage run, not the step of the old result.
- S6: a `running` triage status on an approved proposal whose run has ended
  makes triage due again.
- S7: the completion check refuses and accepts what it does now.
- S8: routing of plain tickets whose triage run did not set `ready-for-agent`,
  and of every phase after triage.
- S9: the shape of `status.json` and the CLI. Existing ticket and run records
  still load.

## Non-goals

- Other statuses the router sets aside or refuses, and other phases' results.
- Closing a person's item that a later step made moot (see Follow-ups).
- Changes to bundled skills.

## Findings on the base

Checked on `1ddbd95` (the base with T-12) with throwaway cycle tests:

- Every wrong row of the triage brief still happens, with the state set before
  or after the push.
- Triage on an approved proposal repeated in 5 of 5 rounds; each run that
  pushes a new text starts the next one.
- A define packet of an approved proposal tells define to replace the fresh
  triage status as "never this ticket's work".
- Treating every status the latest triage run wrote as valid is not enough. It
  broke AC6, AC8, S3, S4, S5, and S6. Two existing tests failed
  (`a_fresh_triage_result_is_checked_where_the_router_would_set_it_aside`,
  `triage_settles_its_own_block_without_a_new_status`); nothing else in the
  suite noticed AC8, S3, S5, or S6.
- AC8 matters most: once a status routes, the check of the whole branch is
  skipped and only changes since triage started are looked at, so code that was
  there before would pass unseen.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| A fresh ask wins over `ready-for-agent` set by the same run, in either order | The pushed branch is the truth | AGENTS.md; triage brief |
| A person's later `ready-for-agent` wins over the ask | It is the person's decision, and it works so today | factory default |
| A person's `ready-for-agent` while the triage run is still open keeps today's outcome, define | The order of the two cannot be told reliably; unusual | factory default |
| Repeated triage of approved proposals is in scope | Same cause | triage brief |
| `running` is not a result | It says no more than that a run started | T-12 spec, Terms |
| Nothing is queued on an ask while its run is open and has set `ready-for-agent` | The run may still correct it; T-12 relies on it | T-12 spec, AC6 |
| A ticket set aside by the earlier version, with no run since, follows its ask after the update; one with a later run is left alone | The question was never answered; started work is not pulled back | factory default |
| Text pushed between the triage packet and the claim counts as the run's own | Same limit as the completion check | T-12 build, Known limits |

## Open questions

None.

## Follow-ups

Seen on the base, not part of this ticket:

- A person's item opened while a triage run was open stays open after the run
  corrects itself and define starts. The same happens when a person sets
  `ready-for-agent` instead of answering.
- A plain ticket sent back to `needs-triage` after a triage `pass` goes to
  define, not to triage.
- A plain ticket whose triage run ended on a `running` status goes to a person
  as an invalid phase.

## Note for plan and build

The branch was cut before T-12 merged. Read the code on `origin/main`, and merge
the base into the branch before the first change.
