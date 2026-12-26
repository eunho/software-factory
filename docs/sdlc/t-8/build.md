# T-8 build

## Built

- `src/machines.rs`: the list, the `ssh` runner, the probe, the report.
- `factory machine add|list|remove|check` (`src/cli.rs`), outside the first-run
  skill install.
- `tests/machines.rs` (through the binary) and `tests/support/machines.rs`
  (module tests). `ssh` and every probed tool are stand-ins.
- `docs/DESIGN.md` ("Machines", module map, home layout, CLI contract, tests)
  and `README.md`.

## Slices

Slice 1 is its own commit. Slices 2 to 4 landed together in one commit, and
slice 5's documentation with it: the report and fix commands are what `check`
returns, so splitting them added no checkable state. Tests were written with
the code; a failing run before the code was not recorded.

## Commands

Run on the final product code:

- `factory gate t-8`: lint pass, test pass.
- `cargo test --locked`: all suites pass (117 library, 68 cycle, 12 CLI flow,
  8 machine flow, 0 failed).
- `cargo run -- specs preview sdlc-factory`: `Validation: ok`.
- `cargo run -- --help`: lists `machine`.
- `ssh -G` (offline, the real client) with the factory's options: parses them,
  accepts an `ssh://` destination, and reads `%%` in the socket path as `%`
  with spaces kept.

## For verify and review

- A `ProxyJump` host is reached by a second `ssh` that does not inherit
  `BatchMode` or the host key setting. Written as a known limit in
  `docs/DESIGN.md`.
- No check was run against a real SSH server.
- The ticket worktree held uncommitted edits to `docs/sdlc/t-1/` before this
  run. They are not part of this branch and were left as found.

## Findings fixed

Round 2. The new tests ran red before the code changed.

- **v1** (AC8). Cause: fix commands assumed an installer the probe had not
  found. The probe now also looks for `yum`, `apk`, `pacman`, `zypper`, `pkg`,
  `sudo`, and `doas`. `tmux`, `git`, and `gh` get that manager's command (`su -c`
  without `sudo` or `doas`), and with no known manager a command that installs
  Homebrew first. `/home/linuxbrew/.linuxbrew/bin` joined the probed folders so
  the next check finds what that installs.
- **v1, same cause.** `factory` without `cargo` installs it with rustup first;
  `codex` without `npm` uses its own installer.
- **v2** (AC3). `check` and `remove` take a name starting with `-`, so it is an
  unknown name: exit 1, one line, list unchanged. With `--json` the answer is
  the usual `{"error": ...}` object. `--help` and `--json` still work.

Tests changed: the assertion that accepted "package manager" prose and the
expected `factory` command for a machine without `cargo` now assert the new
commands. The stand-in `linux` machine reports `sudo`, so its `apt-get`
expectation is unchanged.

Proof: `evidence/build2-v1-v2.log` (built binary, stand-in `ssh`); all 18
printed commands pass through a shell and `sh -n`. No install command was run
on a real system. Package names for `gh` and the `codex` and Homebrew commands
were read from their repositories' install instructions. The install scripts
need `curl` on the machine.

Round 3. The new test ran red before the code changed.

- **v3** (AC3). Cause: `remove` and named `check` searched the list before they
  looked at the name, so a key typed into the file by hand was accepted. Both
  now refuse an unsafe name first, stored or not: exit 1, one line naming the
  file, bytes unchanged, no `ssh` call. `check` of every machine still lists
  such an entry as refused, and its fix is now to correct the name in the file,
  since `remove` no longer takes it. `docs/DESIGN.md` says so.

Test: `machine_unsafe_stored_names_are_refused_and_left_for_the_file` covers
`-bad`, `Bad`, and a name with a line break. No existing test changed.

Proof: `evidence/build3-v3.log` (built binary, stand-in `ssh`). On the final
product code, `factory gate t-8` passed lint and test, and
`cargo run -- specs preview sdlc-factory` said `Validation: ok`.

Round 4, the one extra round the human answer allowed (`answers.md`). The new
and changed tests ran red (4 failed) before the code changed.

- **r1** (tests use stand-ins). Cause: `remove` built its own `ssh` client.
  `remove_with` now takes it, and the test asserts that the stand-in got the
  `-O exit` call. The whole suite, with a recording `ssh` first on `PATH`, made
  no call to it.
- **r2** (AC11). As the answer says, jump hosts are not supported. Before
  connecting, `check` runs `ssh -G` with the same options and destination and
  refuses a `proxyjump` line with state `jump-host`. A failing `ssh -G` stops
  there too. The jump's settings are not touched. Both calls share the one time
  limit. A custom `ProxyCommand` is a known limit in `docs/DESIGN.md`, which
  replaces the earlier `ProxyJump` limit.
- **r3** (AC8). Cause: a folder holding `"`, `$`, a backslash, or a backtick
  was dropped from the fix. It is now single-quoted into `PATH`. The new test
  runs the printed command against a harmless fixture in such folders, with
  none of them on the far `PATH`.

For verify and review: the answer overrides the spec's line that the person's
jump hosts still apply. It covers these two phases too.

Tests changed: the expectation that accepted a bare command for a `$` folder
now asserts the quoted folder. The `ssh` stand-in answers `-G` and logs it
apart, so the connection assertions are unchanged.

Proof: `evidence/build4-r1-r3.log`. On the final product code,
`factory gate t-8` passed lint and test, and
`cargo run -- specs preview sdlc-factory` said `Validation: ok`.

Round 5, after Verify's round 4. The new and changed tests ran red (3 failed)
before the code changed.

- **r2** (AC11). Cause: only the first 64 KiB of any call's output was read, so
  a `proxyjump` line past that was never seen. All of the `ssh -G` output is now
  read. The probe report and error text keep the bound.
- **r3** (AC8). Cause: a discovered tool path was cut to 300 characters before
  its folder was taken. It is now kept whole.
- **v4** (AC14). Cause: a time-out in `ssh -G` returned without closing the
  shared connection. Both time-outs now close it and remove the socket.

Tests: a `proxyjump` line after 900 others; a sign-in command run from a nested
folder over 400 characters, its path read from a probe report; a stalled second
settings lookup followed by `-O exit` and no socket. No expectation was relaxed.

Proof: `evidence/build5-r2-r3-v4.log` replays Verify's three fixtures against
the built binary. On the final product code, `factory gate t-8` passed lint and
test, and `cargo run -- specs preview sdlc-factory` said `Validation: ok`.

Limit after round 5: control characters were removed from a reported tool path,
so a fix command would not find a tool in a folder whose name holds one. Round 6
removes the limit.

Round 6, after Verify's round 5. The new tests ran red (2 failed, the first with
Verify's own result: the look-alike program ran) before the code changed.

- **r3** (AC8). Cause: the report's cleanup for printing also ran on the path a
  command is built from, so `tools<TAB>local` became `toolslocal`. The probe now
  sends a path that is not printable ASCII as its bytes (`od`), and `check`
  keeps the path as bytes. The fix command rebuilds such a folder with `printf`
  inside `sh -c`, so the printed line holds only printable characters whatever
  the far login shell is. Printable ASCII folders give the same commands as
  before. The bound on the probe's report is now 1 MiB, since a byte takes
  three there.

Tests: the real probe finds a tool in folders holding a tab, a line break (also
last), an escape, a carriage return, quotes and `%$\`, and a non-ASCII letter;
the printed command runs that program with the look-alike folder present. A
folder that is not UTF-8 reaches `PATH` byte for byte. Two test lines changed
only for the new path type; no expectation was relaxed.

Proof: `evidence/build6-r3.log` replays Verify's fixture against the built
binary with `sh`, `dash`, and `tcsh` as the far shell. On the final product
code, `factory gate t-8` passed lint and test (211 tests, 0 failed), and
`cargo run -- specs preview sdlc-factory` said `Validation: ok`. No real SSH
server and no Linux machine was used.

Round 7, the one more round answer 5 allowed (`answers.md`): simplify the
suggested commands. The new tests ran red (2 failed) before the code changed;
with a line break in the folder, the old probe report led to a command naming
a different folder.

- A tool's folder goes into a fix command only when its path is made of ASCII
  letters, digits, `/`, `.`, `_`, `-`, `+`, or `@`. Otherwise the command is the
  plain one. A path holding a line break is reported as unknown (`?`), so its
  start cannot pass for the folder.
- The byte-by-byte path handling (`od`, `printf`, the larger report bound) and
  the single-quoted folder form are removed, with their tests.
- **r3** closed on this basis: a tool in any other folder is a known limit.
- **r4** closed on this basis, not fixed, as the answer says: a package command
  names its programs without folders. Also a known limit.
- Both limits are in `docs/DESIGN.md`; AC8 in `spec.md` is narrowed to match.
  Per the answer, a further finding that only affects suggested commands on an
  unusual setup is a known limit, not a failure, in Verify and Review too.

Tests changed: the two expectations that quoted the folders `/x y` and `/a$b`
now assert the plain command. The round 4 test of quoted folders is replaced by
tests of the new rule. "Letters" is read as ASCII letters.

Proof: `evidence/build7-answer5.log`. On the final product code,
`factory gate t-8` passed lint and test, and
`cargo run -- specs preview sdlc-factory` said `Validation: ok`.

Round 8, after Review's r5. Test code only; no product code changed.

- **r5** closed. Cause: the newline test cleared the environment but left
  `/usr/bin` and `/bin` on `PATH`, so the whole probe could find and run this
  computer's tools, sign-in checks among them. `PATH` is now the fixture folder
  and the isolated utility folder (`sh`, `cat`, `uname`, `head`, `grep`), which
  the probe test already used and both tests now share. `HOME` is a temporary
  folder. The plain-command assertion stays, and the test now also asserts that
  `codex`, the fixture, is the only thing the probe finds. That assertion ran
  red first: it found the host's `git` and `sudo`.

Proof: `evidence/build8-r5.log`.
