---
name: factory-queue
description: >-
  Use durable queue items for custody and handoff between seats or to a person.
  Use when creating, claiming, completing, blocking, handing off, or resolving
  work.
allowed-tools: Bash(factory:*)
---

# Queue

The queue is the work ledger. Chat messages notify; they do not carry custody.
Every piece of work has an owner, a status, and a closure condition.

## Item lifecycle

```
queued → claimed → done
             ├──→ blocked → claimed
             └──→ queued (handoff to another seat)
```

Every transition appends to the item's history with time, actor, and note.

## Commands

```bash
# Create work for a seat, or for a person (attention item). With --ticket the
# list shows only "T-42 <phase>"; the summary text moves into the item's body.
factory queue create --destination delivery-build@sdlc-factory \
  --summary "T-42 slice 1" --body-file /tmp/packet.md --ticket T-42

# Read
factory queue list
factory queue list --destination delivery-build@sdlc-factory --status queued --json
factory queue show <id>

# Claim before work; only one claimed owner. It prints the run you hold.
factory queue claim <id> --by delivery-build@sdlc-factory

# A seat presents that run on every later command for the item. A per-run
# session has it in FACTORY_RUN already and can leave --run out.
# Show you are alive during long work (renews that run only)
factory heartbeat --run <run>

# Complete with a short outcome and artifact reference
factory queue complete <id> --outcome "spec.md written; next: plan" --run <run>

# Wait for other tickets: --on holds only their references. The factory
# queues the item again when they are all closed.
factory queue block <id> --reason "needs T-12 on main" --on T-12 --run <run>

# Block on a real question. Record the question first (see factory-human).
factory queue block <id> --reason "needs product call" --on "q1" --run <run>

# Hand off custody to another seat. A phase item goes only to a seat of that
# phase or to a person; `factory advance` starts the next phase.
factory queue handoff <id> --to human@sdlc-factory --note "needs an operator" --run <run>

# The lead leaves an open question to the person, with a note and a
# recommended answer. The question stays open.
factory queue leave <id> --note-file /tmp/note.md --recommend-file /tmp/answer.md

# See history
factory queue transitions <id>
```

The instance is chosen by `--instance`, `FACTORY_INSTANCE`, or the only
running instance. Seat addresses are `<pod>-<member>@<instance>`. A unique
member name (`delivery-build`, `build`) also resolves, and `human@<instance>` is
the attention queue.

## Rules

- `--ticket` takes a reference (`T-42`), never a title. The summary
  you give is stored in the body, and the board shows a neutral label.
- Write a body that points to files and artifacts. **Never put issue text or
  question text in a summary, body, or event line.** A summary is one short
  line; a phase is `triage`, `answer`, or a cycle phase.
- One open item per unit of work. Before creating, search for an existing open
  item for the same ticket and phase. When a question to a person is open,
  the lead leaves that one with `factory queue leave`; file a new one only when
  none is open.
- Claim only what you will work now. Do not hold a claimed item while idle.
- A seat acts only as itself: `--by` and `--actor` name your own address or
  are left out. You claim only items addressed to you, and a person's
  attention item is answered with `factory answer --factory --question <item>`, not closed.
- A claim is refused when the item is no longer due (the branch, the gate, or
  the policy moved on, or the remote cannot be read). Do not work around it:
  run `factory advance <ticket>` and claim what it queues.
- A close, block, or handoff without the run you hold is refused. If the
  factory says the run no longer holds the item, it was taken back: stop
  work on it, even if you claimed it again since.
- Only the claimant completes, fails, blocks, or hands off a work item. Each
  claim is a run on record; a run silent for `limits.stale_minutes` is taken
  back and queued again as a takeover, and a run that was taken back can no
  longer close the item.
- A per-run seat's item is claimed for it before its session starts; do not
  claim anything else from that session. When `factory heartbeat` says the
  run no longer holds an item, stop: it was taken back.
- Complete with a short outcome and the artifact path; the artifact holds detail.
- A block names the reason and what would unblock it. A blocked item frees the
  seat; do not sit on it. An item blocked on anything but tickets goes to a
  person after a few minutes, and so do tickets that wait for each other.
- A human attention item is complete when the person answers, or is replaced by
  a new item with a link to the old one. Never silently drop it.
- Do not use direct `factory send` as custody. A message can be missed; a queue
  item cannot.

## Verification

- [ ] Every handoff has an owner, status, and closure condition.
- [ ] Every claimed item has exactly one claimant.
- [ ] No item summary or event carries issue text.
- [ ] Completed items point to the artifact that proves the outcome.
