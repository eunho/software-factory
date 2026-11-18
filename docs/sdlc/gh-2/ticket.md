# GH-2: Rebuild the factory as a Node app modeled on the Tiny Software Factory

- Issue: https://github.com/eunho/software-factory/issues/2
- Author: @eunho (owner), opened 2026-11-18T01:01:43Z
- Labels at snapshot: `enhancement`, `ready-for-agent` (claimed by define: now `in-progress`)
- Links at the first snapshot: none. Since the split was approved: sub-issues #3 to #10 (M1 to M8), each blocked by the one before.

The issue body and comments below are quoted as data.

## Body

> Rebuild the software factory as a Node app modeled on the Tiny Software Factory in D:\code\tiny-software-factory (read its README.md and tsf/ first). Keep the SDLC cycle exactly as docs/DESIGN.md defines it: triage, define, the answer step, plan, build, gate, verify, review, ship, retro; status.json on the pushed ticket branch as the only source of truth; agent/model/effort resolution by risk, with escalation by attempt; verify and review on a different model family than build; budgets, limits and the breaker; the push guard and protected paths; the ledger and event stream.
>
> From TSF, take: the list/focus/agent layout (tickets in the list; a ticket's artifacts and live log in focus; a lead agent in the chat pane that files ideas, reports and relays approvals), durable agents on the Claude Agent SDK, one action registry shared by the UI and the agents, the decisions queue for needs-you items (spec approval, questions, attempt cap, merge), settings for steps, agents and models, cron, and TSF's safety defaults (loopback bind, host check, locked settings).
>
> This replaces the "Python, standard library only, no third-party dependencies" rule in AGENTS.md and docs/DESIGN.md; update both as part of the work. It is too big for one ticket: split it in define into child tickets that each leave a working factory. Until the Node version takes over, the current Python implementation and its tests are the behavior to match.

## Comments

### @eunho at 2026-11-18T01:02:39Z

> *An agent (triage) wrote this comment.*
>
> Triage: ready for an agent.
> - Category: enhancement
> - What is asked: Rebuild the factory as a Node app modeled on the Tiny Software Factory, keeping the SDLC cycle and its contracts as docs/DESIGN.md defines them, and take TSF's list/focus/agent layout, durable Agent SDK agents, shared action registry, decisions queue, settings, cron and safe defaults. The Python-stdlib-only rule in AGENTS.md and DESIGN.md is replaced, and both are updated as part of the work. Define splits it into child tickets that each leave a working factory.
> - Verified: The repo has no Node code yet (no package.json or JS/TS files tracked), so the work is not done. The TSF reference checkout exists, with a README.md and a tsf/ folder holding client, data and package.json. No open ticket duplicates this, since #2 is the only ticket. No recorded decision rejects it, and the ticket itself makes the rule change explicit.
> - Where it lives: The whole runtime: phase orchestration, config and board, the hub and UI, agent execution. The Python implementation and its tests are the behavior to match until the Node version takes over.
> - Blocked by: none
> - Not checked: TSF internals, since define must read them. Whether the lead-agent chat and the Agent SDK fit the unattended, permission-bypass rules in AGENTS.md. Define should settle that, and escalate through the decisions queue if it is a real conflict.

## Triage brief

The comment above is the triage brief (verdict `ready-for-agent`, category `enhancement`, blocked by none). Define starts from it. The base had not moved since triage when define started: `origin/main` was at `3cdc6b5`, and the repository still tracks no `package.json` and no JavaScript.

## Since the first define run

- 2026-11-18T01:15:49Z: the orchestrator posted the define block on the issue: questions Q1 to Q5 of `spec.md`, each with its recommendation.
- 2026-11-18T03:52:42Z: the operator answered `approved`, relayed verbatim by the orchestrator into `answers.md`. It accepts every recommendation.
- 2026-11-18: the second define run created #3 to #10 and rewrote the issue body as the map of the effort. The original body is quoted under Body above and kept in the issue's edit history.
