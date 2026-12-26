# T-8: Name other machines and check them over SSH

## Problem

A person who wants the factory to use other machines has no way to name them or
to see whether one is ready. They must log in to each and look for the tools and
sign-ins by hand. Later steps toward remote projects need this list. The
prerequisite, `factory api` (T-5), is merged.

## Outcome

A person names the machines this factory may reach over SSH with
`factory machine add`, and `factory machine check` says for each whether it is
reachable, what is installed and signed in, and the command that fixes each gap.

## Acceptance criteria

All criteria are proved with a stand-in for `ssh`; no test uses the network.

### The list

- AC1: On `f9aa6da`, `factory machine list` fails with `unrecognized
  subcommand 'machine'`. After the change it exits 0 and, with no machines,
  says there are none.
- AC2: `factory machine add <name> <destination>` records the machine in
  `$FACTORY_HOME/machines.json`. `list` then shows name and destination, sorted
  by name. `remove <name>` takes it out. `--json` gives `list` and `check` one
  JSON document with the same facts.
- AC3: A name that is not a safe name (`util::is_safe_name`), a name already in
  the list, and `remove` or `check` of an unknown name each exit 1 with one line
  and leave the file unchanged.
- AC4: A destination that is empty, starts with `-`, holds white space or a
  control character, or carries a password (a `:` in the part before `@`) is
  refused, and the file is unchanged. The error does not repeat a password.
  Every `ssh` call passes the destination after `--`, so it is never an option.
  A destination that reaches `machines.json` by hand editing is held to the same
  rules before any `ssh` call.
- AC5: With `FACTORY_SEAT` or `FACTORY_RUN` set, or `--run` given, `add` and
  `remove` exit 1 and change nothing. `list` and `check` still work.
- AC6: Two `add` calls at once both end up in the file. A `machines.json` that
  cannot be read or parsed is an error naming the file, and is not overwritten.

### The check

- AC7: `check` covers every machine; `check <name>` only that one. For a
  reachable machine it reports the versions of `factory`, `tmux`, and `git`, and
  for `claude`, `codex`, and `gh` whether each is installed and signed in
  (`yes`, `no`, or `unknown` when the tool cannot say). A tool that is not
  installed is not reported as signed in.
- AC8: Each missing tool or sign-in is followed by the command that fixes it,
  naming the machine's destination where a command needs `ssh`, quoted so it can
  be pasted. A sign-in command uses a terminal (`ssh -t`). The factory runs none
  of these commands. The commands are help for a usual setup (answer 5): a
  tool's folder is put in one only when its path is made of ASCII letters,
  digits, `/`, `.`, `_`, `-`, `+`, or `@`, and otherwise the command is the plain
  one. Known limits: a plain command for a tool in another folder, or a package
  command whose `sudo`, `doas`, or package manager is outside the far shell's
  `PATH`, may not be found there. A further finding that only affects suggested
  commands on an unusual setup is a known limit, not a failure.
- AC9: A tool installed where the remote user's login shell finds it, or in
  `~/.cargo/bin`, `~/.local/bin`, `/opt/homebrew/bin`, or `/usr/local/bin`, is
  not reported missing, although a plain non-interactive `ssh` command would not
  have it on `PATH`. Text the remote shell prints at start does not corrupt the
  report.
- AC10: Nothing a sign-in status command prints (account, plan, token, key)
  leaves the remote machine, and none of it appears in output or files. The
  factory reads no password, key, or token file.
- AC11: Every `ssh` call carries `BatchMode=yes`, a connect time limit,
  `StrictHostKeyChecking=yes` (which overrides a looser user setting), and no
  agent, X11, or port forwarding. No call turns the host key check off, and no
  call reads standard input from the person.
- AC12: An unknown host key is reported as such, with how to accept it: run
  `ssh <destination>` yourself, compare the fingerprint, then answer yes. A
  changed host key is reported differently: verify the machine before removing
  the old entry. A refused sign-in says to set up key login. Any other failure
  to connect is "unreachable" with the first line of `ssh`'s reason, with
  control characters removed.
- AC13: A machine that does not answer is reported within a fixed overall limit
  per machine (at most 30 seconds). Machines are checked at the same time: with
  one that hangs, the others' results are complete and the whole command takes
  about one limit, not one per machine.
- AC14: Calls share a connection (`ControlMaster=auto`, `ControlPersist` with a
  finite life) through a socket under `$FACTORY_HOME`, in a folder only its
  owner can open. A second `check` within that life reuses it. `remove` closes
  the machine's shared connection; a call that times out closes it too, so the
  next check does not wait on a dead one.
- AC15: When `$FACTORY_HOME` is too long for a socket path, `check` still works
  without sharing and says so once. A `FACTORY_HOME` containing spaces or `%`
  works.
- AC16: `check` exits 0 when every checked machine is reachable and nothing is
  missing (also when there are none), and 1 otherwise.

### Documentation

- AC17: `docs/DESIGN.md` describes the module, `machines.json`, the commands and
  exit codes, the agent refusal, the `ssh` options, and the stand-in variable.
  `factory --help` lists `machine`.

## Must stay the same

- Existing commands, their output, and exit codes.
- `GIT_SSH_COMMAND` handling for git reads, and `doctor`/`setup` checks.
- The hub, the page, and `factory api` paths and actions: none are added.
- Current dependencies; no new crate is expected.
- The user's `~/.ssh` files are never written by the factory's own code. Their
  `ssh` config (aliases, ports, keys, jump hosts) still applies.

## Non-goals

- The page, remote projects, and installing anything on another machine.
- Running agents, gates, or queue work on another machine.
- Accepting or storing host keys, creating keys, or signing in for the person.
- Windows as the machine being checked. A machine with no POSIX `sh` is reported
  as reachable but not checkable.
- Comparing versions or requiring a minimum one.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Command group `factory machine add\|list\|remove\|check` | Named in the ticket | spec |
| "Agents" means `FACTORY_SEAT` or `FACTORY_RUN` set (`tickets::by_an_agent`) | Same test as `api --do`; same known limit | `docs/DESIGN.md`, triage brief |
| A destination is anything else `ssh` accepts: alias, `host`, `user@host`, `ssh://` address | The person's `ssh` config stays in charge | factory default |
| A password inside a destination is refused | "No password is stored" | spec |
| Strict host key checking is forced | "The host key check is never turned off", even by user config | spec |
| Forwarding is disabled | A check needs none, and a shared connection stays open | factory default |
| Login shell plus usual install folders for the probe | Otherwise installed tools are reported missing | factory default |
| Sign-in is judged by exit status of `claude auth status`, `codex login status`, `gh auth status`, output discarded on the remote | Each exits 1 when signed out, seen locally on claude 2.1.358, codex, and gh | factory default |
| Without sharing, rather than a socket outside the home, when the path is too long | The ticket places the socket under `$FACTORY_HOME` | spec |
| `FACTORY_SSH_BIN` replaces `ssh`, else `ssh` from `PATH` | Like `FACTORY_GH_BIN` | factory default |
| `check` exits 1 on any gap | Like `doctor` failures, so scripts can use it | factory default |
| Not high risk; no person question | Read-only on remotes, explicit limits in the ticket | factory default |

## Open questions

None.

## Follow-ups

- Show machines on the page.
- Remote projects, which must handle the same non-interactive `PATH` issue.
