# Stop leftover processes after a timed-out local machine check

## Problem

When the hub's check of this computer passes its 25 s limit, only the outer
`sh` is killed. The login shell, a tool it asked, or their children keep
running after the check is recorded as timed out. They can overlap the next
round, and on a computer where they stay stuck they can pile up, one set per
round. This affects anyone who runs a serving hub. It is finding r1 of t-10,
reproduced again in triage.

## Outcome

When the check of this computer times out, everything it started is stopped
before the next round, and nothing else is.

## Acceptance criteria

"The check's processes" are the outer shell and every descendant that has not
moved itself to another process group or session.

- AC1 (repro): a serving hub with `SHELL` set to a stand-in that records its
  process id and outlasts the limit. Once the stored result for this computer
  reads `the check did not finish within 25 s`, that process is gone (within
  1 s of the result appearing).
- AC2: the same holds for every one of the check's processes, including a child
  and a grandchild of the stand-in, and one that ignores `TERM`, `HUP`, and
  `INT`.
- AC3: the timeout stops only the check's processes. The hub keeps serving and
  records later rounds. A process the hub's parent group holds beside it (a
  stand-in for the person's other processes) keeps running.
- AC4: the timed-out check returns and is recorded with the same problem text
  and the same earlier-tools-marked-`old` behavior as before. The next round
  starts on the usual cadence.
- AC5: a check that finishes in time gives the same result as before,
  including the plain `sh` fallback when the login shell cannot run the probe.
- AC6: an offline regression test covers AC1 and AC2 and fails on base
  `69d8d1d`.
- AC7: `docs/DESIGN.md` (Machines) says what a timeout of this computer's check
  stops, and lists the known limits below.
- AC8: the lint and test commands in `docs/sdlc/config.json` pass.

## Must stay the same

- The `ssh` calls: how they are run and stopped, their options, the shared
  connection and its socket handling, and jump-host refusal. This holds even
  though they share the time-limited helper with the local check.
- The check limit (25 s), the round cadence, the probe's questions, the stored
  result and `/api/machines` shapes, and the CLI output.
- Listed machines are still checked at once; a stuck local check holds back
  none of them.
- No step waits on a prompt.
- No new dependency. Behavior on systems without Unix process groups is as
  before.

## Non-goals

- Stopping processes left by a check that finished in time (for example
  something a login profile starts in the background).
- Changing how other time-limited commands are stopped (gate, update, git,
  service, the general helper in `util`).
- Stopping processes the far machine still runs after a timed-out `ssh` check.
- Cleaning up processes left over by earlier timeouts.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Scope is the check of this computer only | The ticket names it and asks to keep shared SSH connections separate | ticket |
| The check runs apart from the hub's process group and the timeout stops that whole group, then reaps the shell | Only a group of its own can be stopped without touching the hub | ticket |
| Prefer a session of its own, as `own_session` in `src/branch.rs` does | No controlling terminal, so nothing in the check can ask a question there | factory default; "no step may wait on a prompt" |
| Stop with `KILL`, no grace period | The work is already past its limit; the gate does the same | factory default |
| Ctrl-C or a group signal to the hub during a check is a known limit, not handled | A healthy check ends by itself within seconds; only an already stuck one is left, and forwarding signals adds handling the hub does not have | factory default |
| Tests may shorten the limit through an internal seam; no user setting is added | AC6 need not wait 25 s everywhere; the limit stays 25 s in the product | factory default |

Known limits to record in the design (AC7):

- A process that leaves the check's group or session is not stopped.
- Ctrl-C on a hub in a terminal, or a hub stopped during a check, no longer
  reaches the check's processes, and nothing then enforces their limit.

## Open questions

None.

## Follow-ups

- Stop an in-flight local check when the hub itself is stopped, if a leftover
  from that is ever seen.
