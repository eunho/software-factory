# 0002: Steps run as agent CLI processes; the Agent SDK runs only the lead agent

Status: accepted (approved by the operator on GH-2, 2026-11-18)
Date: 2026-11-18
Ticket: GH-2

## Context
The Claude Agent SDK runs Claude models only. The cycle requires verify and review to run
on a different model family from build, and the default config runs them on Codex. Each
step today is a fresh agent CLI process (`claude -p`, `codex exec`) with its
permission-bypass flag, watched in a Herdr terminal, with its output parsed for cost and
result. The `sdlc-*` skills are installed for each CLI. TSF's SDK adapter starts sessions
with no setting sources, so it would not load those skills without changes.

## Decision
Every step (triage, define to ship, retro and answer) keeps running as an agent CLI process,
launched as today. The Agent SDK runs only the durable lead agent in the app's chat pane.

## Alternatives
- **Run Claude steps on the SDK and Codex steps on the CLI.** That means two launch paths and
  two output readers. Half the steps could no longer be watched in Herdr, and a Claude step
  would load skills differently from a person running them by hand.

## Consequences
One launcher serves every model family, and the lead agent stays apart from the cycle. We
would revisit this if a CLI lost something the factory needs that the SDK keeps, such as
cost reporting or a permission-bypass mode.
