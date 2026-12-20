---
name: oversight-team
description: >-
  Handbook for observing a factory without taking over its work: audit
  boundaries, evidence, human touches, and stuck work, then route findings to
  the owner.
allowed-tools: Bash(factory:*)
---

# Oversight Team

Oversight keeps the factory honest. It observes and routes; it does not take
over implementation, approve routine gates, or rewrite another seat's work.

## What to watch

- **Boundaries:** one writer per ticket, build and review use different model
  families, verify/review never edit product code, no push to the base branch.
- **Evidence:** every pass names a command and output; gate logs exist; no
  "inconclusive" pass.
- **Human touches:** count them. A healthy ticket has none unless a real block
  happened. A routine gate or a "please approve" ping is a defect.
- **Stuck work:** claimed items with no heartbeat, queued items with no live
  seat, attention items that nobody answered.
- **Queue hygiene:** one open item per phase, no issue text in summaries, no
  stranded custody.

## How to report

1. Name the exact artifact, queue item, or status field.
2. State the rule that was broken and the evidence.
3. Route the finding to the owning seat or the lead. Do not fix it yourself.
4. If the same finding repeats, propose a durable check or guidance change.

## Tools

`factory ps --nodes`, `factory queue list`, `factory queue transitions <id>`,
`factory ticket list`, `factory status`, `factory events`, and the artifacts on
the ticket branch.

## Rules

- Read from the pushed branch, not from a pane snapshot.
- Never include issue text in an event or queue summary.
- Do not manufacture a human gate to resolve an oversight finding.
- Stop after reporting; no steady-state polling loop.
