# T-11

## Ticket (quoted data)

> Stop leftover processes after a timed-out local machine check
>
> Kill the whole process group when the hub's local machine check times out: today only the outer shell is killed, so a stuck login shell or tool can outlive the deadline and overlap the next check (t-10 review finding r1). Keep shared SSH connections separate.

## Brief

Triage: ready for an agent.
- Category: bug
- What is asked: when the hub's check of this computer times out, stop everything the check started, not only the outer shell. Shared SSH connections are not to be affected.
- Verified on base `69d8d1d`:
  - Reproduced. `cargo build`, then `factory serve --host 127.0.0.1` with an empty environment except `PATH`, a fresh `HOME` and `FACTORY_HOME`, no listed machines, and `SHELL` set to a script that logs its process id and runs `exec sleep 47`.
  - 32 s after start the stored result for this computer read `"problem": "the check did not finish within 25 s"`, and `ps` still listed the logged process: `49732 49730 49625   00:31 sleep 47` (pid, ppid, pgid, elapsed, command). Its group was not one of its own.
  - By code: the shared helper that runs a command with a time limit kills only its direct child, and the local check uses it to run `sh -s`, which starts the login shell in a pipeline.
  - Open GitHub issues (8, 9, 14) and the local tickets do not cover or reject this. It is finding r1 in `docs/sdlc/t-10/review.md`, left open there as minor.
- Where it lives: the machines module (the local check and the time-limited command helper) and its tests. `docs/DESIGN.md` (Machines) if it states what a timeout stops.
- Blocked by: none. T-10 is merged.
- Not checked: the overlap with a following check was not rerun here (t-10 review observed it). Linux was not tried. No real remote machine or shared SSH connection was exercised.
- Assumptions:
  - Scope is the local check. How remote `ssh` calls are stopped, and the shared connection that stays open, do not change.
  - The local check gets a process group (or session) of its own, and a timeout kills that group and reaps the shell. An existing pattern in the repository may be reused.
  - A tool that deliberately leaves the group (starts its own session) is a known limit.
  - A group of its own no longer receives a terminal's Ctrl-C sent to the hub; define decides whether that needs handling or is a known limit.
  - The check's time limit, round cadence, and stored result do not change.
  - The regression test is offline, with a stand-in shell that outlasts the deadline, and shows the old process is gone.
