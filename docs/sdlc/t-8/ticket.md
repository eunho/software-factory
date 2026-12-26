# T-8

## Ticket (quoted data)

> Name other machines and check them over SSH
> From https://github.com/eunho/software-factory/issues/6
> 
> Needs #5.
> 
> The person names the machines this factory may reach over SSH, and sees whether each is ready.
> 
> **Wanted**
> 
> - `factory machine add <name> <ssh destination>`, `list`, `remove <name>`, and `check [<name>]`, kept in `$FACTORY_HOME/machines.json`.
> - `check` connects with the system's `ssh` and reports: reachable; versions of `factory`, `tmux`, and `git`; and whether `claude`, `codex`, and `gh` are installed and signed in. Each missing thing comes with the command that fixes it.
> - Connections never ask anything (`BatchMode=yes`), have a time limit, and are shared between calls (`ControlMaster` with a socket under `$FACTORY_HOME`), so repeated calls are quick.
> 
> **Done when**
> 
> - Names are safe names. A destination that starts with `-` or holds white space or control characters is refused, and it is never read as an `ssh` option.
> - An unknown host key is an error that says how to accept it. The host key check is never turned off.
> - No password, key, or token is read, stored, or printed; for sign-ins only yes or no is reported.
> - An unreachable machine is reported within the time limit, and does not hold up the check of the others.
> - Agents cannot add or remove machines.
> - Tests use a stand-in for `ssh` (like the one for `gh`) and never the network. `docs/DESIGN.md` is updated.
> 
> **Not now:** the page, remote projects, and installing anything on the other machine.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a `factory machine` command group (`add`, `list`, `remove`, `check`) that keeps named SSH destinations in `$FACTORY_HOME/machines.json` and reports whether each machine is reachable and has the needed tools and sign-ins.
- Verified on base `f9aa6da`:
  - `factory machine list` exits non-zero with `error: unrecognized subcommand 'machine'`, and `factory --help` lists no such command.
  - A search of `src`, `tests`, and `docs/DESIGN.md` for `machines.json` and `ControlMaster` finds nothing. The existing SSH use only sets batch mode for git.
  - The prerequisite (issue #5, T-5, `factory api`) is closed, merged, and listed by `factory --help`.
  - Issues #7, #8, and #9 are later dashboard steps, not duplicates. No local ticket or ADR rejects this.
- Where it lives: the CLI command surface, user state under the factory home, and tool/sign-in health checks. Existing patterns to follow: the agent-session refusal used by `api --do`, and the `gh` stand-in used by the flow tests.
- Blocked by: none.
- Not checked: behavior against a real SSH server (tests must use a stand-in and never the network); how each of `claude`, `codex`, and `gh` reports sign-in status, which define or build must confirm from each tool.
- Assumptions:
  - "Agents cannot add or remove machines" uses the same test as `api --do`: `FACTORY_SEAT` or `FACTORY_RUN` is set. `list` and `check` stay available to agents.
  - The ticket's "Not now" list is out of scope: the page, remote projects, and installing anything remotely.
  - Fix commands are printed for the person to run; the factory never runs them.
