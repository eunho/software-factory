# T-12: Refuse to complete a phase whose next step is not valid

## Problem

An agent can push a finished `status.json` that the router cannot follow (for
example with `next` and `summary` swapped) and then complete its queue item.
Completion ends the run, so a correction made seconds later is never pushed and
the ticket waits for a person.

## Outcome

`factory queue complete` tells the agent what is wrong while its run is still
open. The agent corrects `status.json`, pushes, completes again, and the ticket
goes on without a person.

## Terms

- **Agent completion**: `queue complete` run by a process that has
  `FACTORY_SEAT` or `FACTORY_RUN` set.
- **Phase item**: a work item the router created for a ticket phase.
- **Pushed status**: the `status.json` of the item's ticket, read from the same
  place the router reads it, fetched at the time of completion.
- **Finished result**: a pushed status that parses, names the item's phase,
  names this ticket or none, and has a `status` other than `running` and
  `blocked`.

## Acceptance criteria

- AC1 (repro): a claimed build item, pushed status `phase: build`,
  `status: pass`, `next` holding the summary sentence. An agent completion
  exits non-zero. The message names the field `next`, its value, and the allowed
  values (`verify`, `human`).
- AC2: a finished result whose `status` is not `pass`, `fail`, or `blocked` is
  refused, whatever `next` says. The message names the field `status`, its
  value, and `pass`, `fail`, `blocked`.
- AC3: a finished `pass` or `fail` result is refused when the routing table does
  not allow its `next` (a skipped phase, `done` from a failed result, an unknown
  word). The allowed values named are those of the table for that phase and
  status, plus `human`. Where the table has none (such as `triage` `fail`), only
  `human` is named.
- AC4: these are accepted: every `next` in the routing table; `next: human`
  with `pass` or `fail`; an empty `next` where the router has a default;
  `status: blocked` with any `next`. Case and surrounding spaces in `phase`,
  `status`, and `next` are ignored, as the router ignores them.
- AC5: a refusal changes nothing. The item stays `claimed` by the same seat and
  run, the run stays open and can heartbeat, no queue history or event line is
  added, and no verify or review result is recorded.
- AC6: after AC1, the agent pushes a corrected status and completes with the
  same run. Completion succeeds and `factory advance` routes to the corrected
  phase with no human item. The same holds for a verify or review item, whose
  recorded result is the corrected one.
- AC7: completion behaves as it does today when the pushed status cannot be
  read (branch or remote unreadable), is absent, does not parse, is for another
  phase or ticket, or says `running`. A verify or review item with an unreadable
  branch still fails with today's message.
- AC8: no check applies to a completion with neither `FACTORY_SEAT` nor
  `FACTORY_RUN` (a person or operator, also with `--actor`), to a close the
  factory makes itself, to an item that is not a phase item, or to
  `queue fail`, `block`, and `handoff`.
- AC9: the completion check and `route_status` share one definition of the
  allowed statuses, the routing table, and the default `next`. No second list
  exists in the code.
- AC10: tests cover a refusal followed by a correction and completion;
  `docs/DESIGN.md` describes the refusal under the queue and router sections.
  `cargo test --locked` and the repository lint command pass.

## Must stay the same

- The router keeps its own check and routes every status as it does today.
- Custody errors stay: a run that was taken back, or a seat without the claim,
  is refused for that reason, not for the content of `status.json`.
- Queue file, run records, and `status.json` shapes; CLI arguments.
- No step waits on a prompt.

## Non-goals

- Other checks of `status.json`: `ticket`, `phase`, findings, `split_into`,
  `merged_sha`, `answers_consumed`, attempt caps, lane scope.
- Repairing or rewriting `status.json` for the agent.
- Changes to bundled skills.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| "Agent" means `FACTORY_SEAT` or `FACTORY_RUN` is set | The queue and tickets already tell agents from people this way | factory default |
| "Phase run" means a router-created phase item | A hand-made item does not route a ticket | factory default |
| `next: human` stays allowed | The router always allows it | `docs/DESIGN.md`, Router |
| An unknown `status` is refused even with `next: human` | The ticket asks to refuse an unknown `status`; the agent can fix it at once | ticket, Done when |
| `running` is not refused | It is not a finished result | triage brief |
| A status at the attempt cap is not refused | The router can follow it, to a person | ticket, Wanted |
| The message quotes the value with control characters escaped and a long value cut short, on the command's own output only | The value is agent-written text and may carry issue text | AGENTS.md, issue text rule |

## Open questions

None.

## Follow-ups

- Other content checks of `status.json` at completion (ticket: "Not now").
