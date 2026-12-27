# T-12

## Ticket (quoted data)

> Refuse to complete a phase whose next step is not valid
>
> From https://github.com/eunho/software-factory/issues/14
> 
> An agent swapped `next` and `summary` in `status.json`, pushed, and completed its queue item. It saw the mistake seconds later, but its run was already closed, so the correction was never pushed and the ticket waited for a person.
> 
> **Wanted**
> 
> - `factory queue complete` for a phase run refuses while the pushed `status.json` holds a result the router cannot follow, and says what is wrong and which values are allowed. The item stays claimed, so the agent corrects it in the same run.
> 
> **Done when**
> 
> - For a finished phase, an unknown `status`, or a `next` that the routing table does not allow, is refused with a message that names the field, its value, and the allowed values.
> - The check uses the router's own rules. There is no second copy of the routing table.
> - After the correction is pushed, completing works and the ticket goes on without a person.
> - When the branch or the remote cannot be read, completing works as it does today, and the router decides later.
> - Items without a ticket phase, and items a person or the factory completes, are not affected.
> - Tests cover a refusal followed by a correction, and `docs/DESIGN.md` is updated.
> 
> **Not now:** other checks of the content of `status.json`. The router keeps its own check.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: completing a routed phase run is refused while the pushed `status.json` holds a finished result the router cannot follow. The message names the field, its value, and the allowed values, and the item stays claimed.
- Verified on base `69d8d1d`, by reading code (no live repro):
  - The `queue complete` command goes straight to the queue's close step, which checks item status and custody. It reads `status.json` only to record what a judge reported, and validates nothing.
  - The routing table (`allowed_next`) and the unknown-status check live in the router only. A bad result is sent to a person when the router decides, after the run has ended.
  - The reported mistake has happened here: the first triage commit of T-10 had the `next` and `summary` values swapped, and was corrected by a second commit.
  - No open or closed GitHub issue or local ticket duplicates or rejects the request.
- Where it lives: queue completion, the SDLC router (routing table and status reading), and `docs/DESIGN.md` (queue, and router and advance).
- Blocked by: none.
- Not checked: the refusal path was not run end to end; overlap with the open T-11 branch was not compared.
- Assumptions:
  - "Finished phase" means the pushed status is this item's phase and is neither `running` nor `blocked`. `next: human` stays allowed.
  - An empty `next` stays valid where the router has a default for it.
  - The allowed `status` values named in the message are those a finished run may write: `pass`, `fail`, `blocked`.
  - A status for another phase or ticket, or one that is not valid JSON, is outside this ticket ("other checks of the content"); the router keeps handling it.
  - "A person or the factory completes" follows the queue's existing notion of who is calling; only agent runs are refused.
