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
# Create work for a seat, or for a person (attention item)
factory queue create --destination delivery-build@sdlc-factory \
  --summary "T-42 slice 1" --body-file /tmp/packet.md --ticket T-42

# Read
factory queue list
factory queue list --destination delivery-build@sdlc-factory --status queued --json
factory queue show <id>

# Claim before work; only one claimed owner
factory queue claim <id> --by delivery-build@sdlc-factory

# Complete with a short outcome and artifact reference
factory queue complete <id> --outcome "spec.md written; next: plan"

# Block on a real question or dependency
factory queue block <id> --reason "needs product call" --on "q1"

# Hand off custody to another seat
factory queue handoff <id> --to assurance-review@sdlc-factory --note "ready for review"

# See history
factory queue transitions <id>
```

The instance is chosen by `--instance`, `FACTORY_INSTANCE`, or the only
running instance. Seat addresses are `<pod>-<member>@<instance>`. A unique
member name (`delivery-build`, `build`) also resolves, and `human@<instance>` is
the attention queue.

## Rules

- Write a body that points to files and artifacts. **Never put issue text or
  question text in a summary, body, or event line.**
- One open item per unit of work. Before creating, search for an existing open
  item for the same ticket and phase.
- Claim only what you will work now. Do not hold a claimed item while idle.
- Complete with a short outcome and the artifact path; the artifact holds detail.
- A block names the reason and what would unblock it. A blocked item frees the
  seat; do not sit on it.
- A human attention item is complete when the person answers, or is replaced by
  a new item with a link to the old one. Never silently drop it.
- Do not use direct `factory send` as custody. A message can be missed; a queue
  item cannot.

## Verification

- [ ] Every handoff has an owner, status, and closure condition.
- [ ] Every claimed item has exactly one claimant.
- [ ] No item summary or event carries issue text.
- [ ] Completed items point to the artifact that proves the outcome.
