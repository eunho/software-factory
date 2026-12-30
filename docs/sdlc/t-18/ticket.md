# T-18

## Ticket (quoted data)

> Fall back to the other harness when a role's own cannot do the run
>
> From https://github.com/eunho/software-factory/issues/19
> 
> A role has one harness. When it cannot run (no credit, a broken program), its work stalls, and a second try can only change the model or effort of the same harness. Give each role a fallback on the other harness.
> 
> **Wanted**
> 
> - A setting may hold a fallback: `harness`, `model`, `effort`. Its harness differs from the main one. It takes the place of `retry_model` and `retry_effort` in the settings and on the page.
> - A run starts on the fallback in two cases only:
>   1. The main harness cannot run it: two failed starts in a row for the item, or its last run was taken back because the session died or stopped responding.
>   2. For verify and review: the main harness is the one that ran the ticket's latest build.
> - Rework after findings is not such a case. It stays on the main harness, so the author does not change with every round.
> 
> **Done when**
> 
> - The judge of a build never runs on the harness of that build. When a role's main and fallback are both ruled out, the ticket goes to a person with the reason; nothing starts on the same harness.
> - The rule that build and verify/review differ holds for the main harnesses as today, and is checked for each run against the harness that really built.
> - Each run records the harness, model, and effort it used, and the page shows a fallback run as such with its reason.
> - The next item of the role starts on the main harness again.
> - A role without a fallback works as today. Team specs and settings that have `retry_model` or `retry_effort` still load and keep their meaning.
> - Limits on attempts and failed starts count over both harnesses.
> - Tests cover both cases, the judge rule after a fallback build, rework that stays on the main harness, and both harnesses failing. `docs/DESIGN.md` is updated.
> 
> **Not now:** a fallback for the lead, choosing a harness by cost, and more than one fallback.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a role's setting may hold one fallback (harness, model, effort) on the other harness. A run uses it only when the main harness cannot run the item, or when a judge's main harness is the one that ran the latest build. It replaces the second-try model and effort in the settings and on the page.
- Verified on base `2ca069f`, by reading the code and the live output of `factory api /api/agents` (nothing was run to provoke a failure):
  - No fallback exists. A role has one harness, and a retry can change only the model and effort (`retry_model`, `retry_effort`).
  - A retry today is an item that was taken back, or any phase that already ran since the latest answer. So rework after findings uses the retry values today; the ticket wants rework on the main harness.
  - A failed start is recorded as a run with the outcome `launch-failed`, waits with a growing delay, and holds the ticket for a person after six in a row. A dead or silent run is taken back by the watchdog and its item is queued again; this counts against `max_attempts`.
  - A run records its harness, taken from the seat's configuration, but not its model or effort. The run list on the ticket page shows none of the three.
  - The judge rule is checked in three places: when a team spec is validated, when settings are saved (refused if an open ticket's last build ran on the harness that would now judge it), and when a verdict is counted (a same-harness pass is refused and the ticket goes to a person). Nothing checks it before a judge starts.
  - The starter team spec sets `retry_effort` for build. The settings on this machine set no retry values.
  - No other local ticket, GitHub issue, or pull request covers or rejects this.
- Where it lives: team settings and their checks, the team spec shape and validation, the per-run launch and its retry decision, run records, the verdict check, the watchdog's take-back, the agent settings and ticket run list on the dashboard, and `docs/DESIGN.md`.
- Blocked by: none. T-17 is in progress and also changes the dashboard script and `docs/DESIGN.md`; expect a merge, not a dependency.
- Not checked: how each harness behaves without credit. By the code, one that exits at once is a failed start, and one that stays open and silent is taken back after `stale_minutes`.
- For define to settle:
  - Which harness starts after the fallback also fails, and how a main harness ruled out by failures combines with a judge rule that rules out the fallback. The ticket fixes the outcome when both are ruled out: a person, with the reason.
  - A build taken back after it pushed code, then finished on the fallback, has two authors. The ticket names the latest build's harness as the one that counts.
  - The check on saving settings must not refuse a change that a judge's fallback makes safe.
  - The run's recorded harness must be the one it really used, since the verdict check relies on it.
  - What a setting with both a fallback and old retry values means.
- Assumptions:
  - "Taken back" covers only a run that died or went silent, not one that finished with findings or a block.
  - Failed starts and take-backs are counted per queue item, so the next item starts on the main harness.
  - Old retry values without a fallback keep today's behavior, rework included. The page no longer offers them, but saving another change must not silently drop them.
  - The lead, and any other seat that is not per-run, gets no fallback.
  - The starter team spec stays without a fallback unless define finds a reason to add one.
