# Plan: T-8

## Approach

One new module, `src/machines.rs` (list, `ssh` runner, probe, report), plus a
`Commands::Machine` group in `src/cli.rs` and `pub mod machines` in
`src/lib.rs`. No new crate. CLI flow tests go in a new `tests/machines.rs`
(its own sandbox, `tests/support/clean_env.rs` included the same way as
`tests/cli_flow.rs`); module tests sit in `src/machines.rs`. Tests never run
the real `ssh`, `claude`, `codex`, or `gh`.

The spec is buildable as written. Facts checked here (OpenSSH 10.5):
`ssh` accepts `ssh://user:password@host`, so the factory must refuse it
itself; `-S <path>` with `%%` yields a literal `%` and keeps spaces;
`claude auth status`, `codex login status`, and `gh auth status` exist.

## Slices

### Slice 1: the list (`add`, `list`, `remove`)
- Criteria: AC1-AC6; `--help` part of AC17.
- Changes:
  - File `{"machines": {"<name>": {"destination": "..."}}}` as a `BTreeMap`.
    Missing file is an empty list; any other read or parse failure is an error
    naming the file. `add`/`remove` hold `FileLock` on `machines.json.lock`
    around read and `util::write_json`.
  - One `valid_destination` rule, used by `add` and before any use of a stored
    entry: not empty, no leading `-`, no white space or control character, and
    no `:` in the part before the last `@` (after stripping `ssh://`). Errors
    never echo the destination. A stored entry that fails it (or whose name is
    not safe) is shown by `list` as refused, without its destination.
  - Destination positional uses `allow_hyphen_values`, so `-oX=y` reaches the
    rule (exit 1, one line) instead of clap's exit 2.
  - `add`/`remove` refuse when `tickets::by_an_agent()`; `run()` already turns
    `--run` into `FACTORY_RUN`.
  - Add `Commands::Machine` to the skip list in `auto_install_enabled`, so
    output is only the command's own.
- Check: `cargo test --locked machine` -> add/list/remove/`--json` round trip,
  each refusal leaves the file byte-identical and prints one line without the
  password, two concurrent `add`s both kept, corrupt file untouched, agent
  variables and `--run` refused while `list` works.
- Risk / rollback: low; new command only. Revert the commit.

### Slice 2: `check` says whether each machine is reachable
- Criteria: AC11-AC16.
- Changes:
  - Program is `FACTORY_SSH_BIN`, else `ssh`. Every call:
    `-T -a -x -o BatchMode=yes -o ConnectTimeout=10
    -o StrictHostKeyChecking=yes -o ForwardAgent=no -o ForwardX11=no
    -o ClearAllForwardings=yes -o PermitLocalCommand=no -o RemoteCommand=none
    -o ServerAliveInterval=5 -o ServerAliveCountMax=2`, then the sharing
    options, then `--`, destination, `sh -s`. The script is fed on stdin from a
    string, never the person's stdin.
  - Sharing: `-o ControlMaster=auto -o ControlPersist=300
    -S $FACTORY_HOME/ssh/<hash_str(name + destination)>` with `%` doubled;
    folder mode 0700 (set even if it exists). Too long (path + 17-byte `ssh`
    suffix over 103 bytes), containing `${`, or not Unix: `-o ControlMaster=no
    -S none` and one note per command (stderr; `note` in JSON).
  - Runner: stdout and stderr go to private temp files, not pipes (a persisting
    master keeps them open), as in `util::output_within`; read a bounded amount.
    The limit is a parameter: 25 s in the CLI, small in tests. On expiry kill
    the child, run `ssh ... -O exit` (itself capped at 3 s), remove the socket.
    `remove` runs the same close.
  - One thread per machine (`std::thread::scope`); results printed in name order.
  - Classify exit 255 from stderr: changed host key, unknown host key, login
    refused, else unreachable with the first reason line that is not a
    `Warning:` or `**` line, control characters removed. Any other exit
    without the report's end line is "reachable, not checkable".
  - Exit 0 only when every checked machine is reachable and complete (or the
    list is empty).
- Check: `cargo test --locked machine` -> a stand-in `ssh` that logs argv shows
  every option, `--` before the destination, and the same `-S` path on a second
  `check`; canned stderr yields each message; one hanging stand-in with two
  good ones finishes in about one test limit, followed by `-O exit`; homes with
  a space and `%` share, an overlong home notes once and works; a hand-edited
  bad destination causes no call.
- Risk / rollback: highest seam (sockets, timeouts). Revert the commit.

### Slice 3: the report of tools and sign-ins
- Criteria: AC7, AC9, AC10.
- Changes:
  - Probe script: an outer `sh` script pipes the probe into
    `"${SHELL:-sh}" -lc 'exec sh -s'` so the profile's `PATH` and environment
    apply; if the end line is missing, run the probe with plain `sh -s`. Only
    lines starting `@factory@ ` are printed back.
  - The probe appends `~/.cargo/bin`, `~/.local/bin`, `/opt/homebrew/bin`,
    `/usr/local/bin` to `PATH`; every command takes `</dev/null` (the script is
    on stdin). Reports `uname -s`, available package manager, and per tool
    `command -v` path; versions from `factory --version`, `tmux -V`,
    `git --version` (first line, control characters removed, 80 chars).
  - Sign-in: first confirm the subcommand exists (`<tool> ... status --help`
    output names `auth status` / `login status`), else `unknown`; then run it
    with all output to `/dev/null`; exit 0 `yes`, 1 `no`, other `unknown`. An
    absent tool gets no sign-in value.
  - The fallback folders are a parameter of the script builder, so tests use
    temp folders and never find the host's real tools.
- Check: `cargo test --locked machine` -> a stand-in that runs the received
  script under `env -i` with a fake `HOME`: fake tools found through the
  profile `PATH` and through `~/.local/bin`; noisy profile output ignored;
  exit 0/1/2 map to yes/no/unknown; a fake token printed by a status command
  appears in neither stdout, stderr, `--json`, nor any file under
  `FACTORY_HOME`.
- Risk / rollback: remote shells vary (fish, tcsh); the plain `sh` fallback
  covers them. Revert the commit.

### Slice 4: each gap comes with its fixing command
- Criteria: AC8, AC16.
- Changes:
  - Remote commands are wrapped as `ssh -t <destination> '<command>'`, both
    parts through `util::shell_quote`. The command prefixes
    `env PATH="<tool or brew folder>:$PATH"` so it works in a non-interactive
    shell; a folder with `"`, `$`, backslash, or backtick is left out.
  - Sign in: `claude auth login`, `codex login --device-auth`, `gh auth login`.
  - Install: `factory` -> `cargo install --locked --git
    https://github.com/eunho/software-factory`; `tmux`, `git`, `gh` -> `brew`,
    `apt-get`, or `dnf` by what the probe found, else a line naming the tool;
    `claude` -> `curl -fsSL https://claude.ai/install.sh | bash`; `codex` ->
    `npm install -g @openai/codex`.
  - Nothing here is executed by the factory.
- Check: `cargo test --locked machine` -> canned reports give the expected
  quoted command per gap and OS, `unknown` gives no fix and does not by itself
  fail the exit code, and the stand-in's log holds no login or install call.
- Risk / rollback: text only. Revert the commit.

### Slice 5: documentation and whole-suite proof
- Criteria: AC17.
- Changes: `docs/DESIGN.md` module map, home layout (`machines.json`, `ssh/`),
  a "Machines" section (commands, exit codes, agent refusal, `ssh` options,
  limits, `FACTORY_SSH_BIN`), CLI contract, tests list. Short README usage.
  Slices 1-4 update DESIGN.md as they land; this one checks it is complete.
- Check: `cargo test --locked && cargo run -- specs preview sdlc-factory &&
  cargo run -- --help | grep machine` -> all pass.
- Risk / rollback: none.

## Verification surface

The built `factory` binary with a temp `FACTORY_HOME` and `HOME`, and a
stand-in script in `FACTORY_SSH_BIN`: add, list, check (good, hanging, unknown
host key, running the real probe under a fake home), remove. No network. The
real `ssh` may be used offline only, as `ssh -G` with the logged arguments, to
confirm it parses them.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Follow-ups

- Show machines on the page.
- Remote projects, which must handle the same non-interactive `PATH` issue.
- A macOS machine may report `claude` signed out over SSH because its login
  keychain is locked there; confirm on a real machine.
