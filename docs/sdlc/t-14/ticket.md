# T-14

## Ticket (quoted data)

> Router: keep fresh triage requests for a person
>
> Found while building T-12: the router sets aside a fresh triage result on an approved proposal, or one asking for a person once the ticket is ready, as if it were old text. An accepted next human then goes to define. Evidence: docs/sdlc/t-12/build.md, Known limits and follow-ups

## Brief

Triage: ready for an agent.
- Category: bug
- What is asked: when a triage run itself pushes a result, the router follows it, even on an approved proposal or when the ticket state is already `ready-for-agent`. In particular, a triage result that asks for a person reaches a person and does not go to define.
- Verified on base `8960273`, with a throwaway cycle test (not committed). A triage run claimed its item, pushed `status.json`, set the ticket state where noted, completed, and the factory ticked once. What was open afterwards:

  | Ticket | State set by the run | Pushed triage result | Open item | |
  | --- | --- | --- | --- | --- |
  | plain | `ready-for-agent` | `pass`, next `human` | define | wrong |
  | plain | `ready-for-agent` | `blocked`, next `human` | define | wrong |
  | approved proposal | `ready-for-agent` | `pass`, next `human` | define | wrong |
  | approved proposal | `ready-for-agent` | `blocked`, next `human` | define | wrong |
  | approved proposal | `ready-for-agent` | `fail`, no next | define | wrong |
  | approved proposal | none | `pass`, next `define` | triage again | wrong |
  | plain | none | `pass`, next `define` | define | right |
  | either | none | `pass`, next `human` | a person | right |
  | either | `ready-for-agent` | `pass`, next `define` | define | right |

  - The T-12 branch (`0d29fb4`) gives the same results, except that `fail` with no next is refused at completion, so the run can correct it.
  - Cause, by code: the rule that sets a status aside looks at the ticket's history and state, not at whether a triage run wrote the text. For a proposal it counts only delivery phase runs, so a triage run's own result still counts as inherited.
  - The sixth row is not in the ticket. It has the same cause: the router ignores the result and dispatches triage again.
  - No other local ticket, GitHub issue, or pull request covers or rejects this. T-12 left it out on purpose.
- Where it lives: the SDLC router (the rule that sets a status aside, and its callers), the cycle tests, and `docs/DESIGN.md` (ticket intake; router and advance).
- Blocked by: none. T-12 (pull request 17) merged during this triage, after this branch was cut. Bring the base into the branch before the build: T-12 changed the same code and added the check for "this text was there when the run started" that the fix can share.
- Not checked: whether repeated ticks on the sixth row keep dispatching triage without end; a second triage run after a reply; the effect on tickets whose recorded set-aside digest was written before the fix.
- Assumptions:
  - A result pushed by a triage run wins over the `ready-for-agent` state the same run set: the pushed branch is the truth.
  - These stay as they are: text a proposal's branch already carried before the factory worked on it does not route, and an old triage block stops routing once a later triage run sets `ready-for-agent` without pushing another status.
  - The set-aside digest is recorded while a run is still open, so a fix must also cover a result the router looked at before the run completed.
  - T-12's completion check keeps refusing and accepting what it does now.
