# Build: T-19

All four slices of `plan.md` are built, in its order, on a branch that has
`origin/main` at `979e773` (T-17). No new dependency. The third build (run
`q-0233-r1`) fixes the findings of `review.md`: v1, r1, r2, and r3. The fourth
fixes a red factory gate, in tests only.

## Findings fixed

Each was reproduced by a failing test first, except r2, which is about the tests.

### v1: a record could count after its hub had ended

- **Cause.** The lock, a listener at the address, and a process with the recorded
  command line were three separate facts. None said that the listener was the hub
  that wrote the record. A hub of another home has the same command line.
- **Fix, `src/service.rs`, `src/hub.rs`.** Each hub puts two random words in its
  record (0600), `ask` and `answer`, new at every start. A reader sends `ask` to
  the recorded address (`GET /hub`, header `X-Factory-Hub`) and takes the address
  only when `answer` comes back within 2 seconds. The proof comes over the very
  connection that the address leads to, so process numbers and command lines no
  longer matter for it, and the field `command` is gone. A program that has the
  address now gets `ask` at most, never `answer`. Both ways to find a hub, as the
  daemon and as one run by hand, and the wait of `daemon start` use this.
- **Tests.** `open_sends_nothing_when_the_hub_of_another_home_has_the_number_of_the_ended_one`:
  the review's case, for both ways and both modes, with a silent stand-in and one
  that repeats what it hears. In `service.rs`:
  `a_locked_record_counts_only_when_its_writer_answers`,
  `a_hub_proves_itself_only_to_who_read_its_record`.
- **Document.** `docs/DESIGN.md`, Daemon, no longer makes the wrong promise.

### r1: what the opener prints could show the key

`factory open` now drops the output of the opener, as the unlock request does.
`opens` in `tests/machines.rs` checks both streams of both modes, and
`open_shows_nothing_of_what_the_opener_prints` an opener that prints the file and
fails. A failure names the stream, not the text.

### r2: the tests signalled old process numbers

The list of numbers seen is gone. After `daemon stop`, a test ends only a hub whose
record in the test's own home is locked and whose program is the binary of that
sandbox.

### r3: a space in the path of the program hid the daemon

The path is no longer cut at its first space: `/proc/<pid>/cmdline`, or else the
program name of `ps`, tells where it ends. Start, status, and stop share this.
Tests: `daemon_in_a_folder_with_a_space_is_found_and_stopped`, with a copy of the
binary, and `hub_command_line_is_recognized`.

## Fourth build: the factory gate was red (test) at 9a1386d

Run `q-0237-r1`. `machine_actions_add_check_and_remove_under_the_page_key` failed:
"Connection reset by peer" when it read an answer. The other 34 `machines` tests
and all other tests passed.

- **Cause.** The test helper, not the hub. `free_port` listens at a free port,
  closes it, and gives its number to the hub. macOS cannot make a socket in one
  step that children do not inherit, so a child that another test starts at that
  moment can keep it open. The child takes the first connection in place of the
  hub, and resets it when it ends. T-18 had the same red gate and found this.
- **Fix, tests only.** T-18's commit `cee2e07`, taken over unchanged as `f749c36`:
  `tests/support/free_port.rs` takes another address while something still
  answers. T-18 is not on the base yet. `d73e774` adds `release` in
  `tests/machines.rs`, for the four places where a test stops listening and then
  wants a hub at the same address. No assertion changed, and no product code.
- **Proof.** A program outside the repository took free ports for 22 seconds each
  way while six threads started `sleep 0.05`. No server ran, so nothing should
  answer.

  | Port from | Tries | Answered by a stray child |
  | --- | --- | --- |
  | the old way | 170,948 | 19 |
  | `tests/support/free_port.rs` | 94,934 | 0 |

  The first four of the 19 were looked at: all gave error 54, that of the gate.
- **Not reproduced in the test itself.** On the old code it passed 40 times alone
  and 50 times with four side by side, and the whole binary passed 5 times. That
  this cause made the gate red is therefore inferred.
- **Left to T-18.** Its fix of how the hub reads and closes a connection
  (`ee39b81`) is another defect of the base. `try_out` in `src/update.rs` still
  picks a port the old way.

## Slices

As first built; the section above replaces what slice 1 says about trust.

1. **`daemon start` and `daemon status` show where the hub listens** (AC8, AC9,
   AC12). `service::announce` writes `state/hubs/<pid>.json` under an OS lock
   that the hub holds until it ends; `hub_address` trusts a record only while the
   lock is held. `daemon_start` waits for the record of its own child, takes
   turns through `state/hub-start.lock`, and shows only what was logged since the
   start.
2. **A hub run by hand on the configured address counts** (AC10, AC11):
   `hub_by_hand`, and `ensure_dispatcher` takes a known address for `running`.
3. **`factory open` sends the key only to that address** (AC1 to AC7).
   `doorway` takes a `SocketAddr` and leaves the key out beyond loopback;
   `listening_address` waits up to 6 s for a daemon without a known address,
   then fails with one line. Unlock uses the same `doorway`.
4. **`docs/DESIGN.md`** (AC14), and the `README.md` entry about a port in use.

## Where the tests are

| Criteria | Test |
| --- | --- |
| AC1 | `open_leads_to_the_listening_address_of_localhost`, once for each address |
| AC2 | `open_leads_to_the_listening_address_of_an_ip_host` (default, `::1`, port 0, changed settings) |
| AC3, AC4 | `open_sends_nothing_to_a_program_that_has_the_port` (taken, killed hub, `hub.pid` of a stranger) |
| AC5 | `open_sends_nothing_while_the_address_of_the_hub_is_not_known` (gone, cut, late) |
| AC6 | `a_record_that_is_not_whole_is_no_address`, and the type of `doorway` |
| AC7 | `open_gives_no_key_to_a_hub_beyond_this_machine`, `only_a_loopback_address_gets_the_key` |
| AC8 | `daemon_start_fails_when_another_program_has_the_port`, `daemon_start_fails_when_the_hub_cannot_say_where_it_listens`, `daemon_started_twice_at_once_is_one_hub` |
| AC9, AC12 | `daemon_start_and_status_show_where_the_hub_listens`, `daemon_without_a_known_address_shows_the_settings_and_says_so` |
| AC10 | `daemon_start_leaves_a_hub_run_by_hand_at_that_address_alone`, `open_leads_to_a_hub_run_by_hand_at_that_address`, `a_hub_run_by_hand_is_the_dispatcher` |
| AC11 | `daemon_is_not_hidden_by_a_hub_run_by_hand_on_another_port` |

The 13 tests named `daemon_` and `open_` in `tests/machines.rs` were also run on
the source of `979e773`: all 13 fail there.

## A real earlier version

A hub built from `979e773`, with a temporary home and stand-in openers:

- As the daemon: the new `factory open` exits 1, starts no opener, writes no
  private file, and names `factory daemon stop`, then `factory open`. Doing that
  opens the page. `daemon status` says that its address is from the settings.
- Run by hand: the new `daemon start` exits 1 with "Address already in use" and
  leaves no `hub.pid`.

## `factory up`

With a temporary home, stand-in agents, and a `tmux` server of its own: beside a
hub run by hand on the configured address it ends `running`, dispatcher
`running`, with one record and no `hub.pid`. With another program on the port it
ends `degraded` and names "Address already in use".

## Different from the plan

- `daemon start` returns before the start lock only when the address is known,
  not whenever a daemon runs. A second start would otherwise report success for a
  hub that is still starting and may yet fail (AC8). Nothing holds the lock when a
  hub of an earlier version runs, so that case returns at once too.
- A lock is not proof enough that a hub runs (v1), so the hub answers for itself.

## Not checked

A real browser; Linux, so the `/proc` way of r3 has not run; Windows. The moment
between the start and the loading of a program is not hit live: the tests keep the
lock themselves. The sections on an earlier version and on `factory up` are from
the first build and were not repeated.

Known, and as before this ticket: `hub.pid` that names a hub of another home, by a
reused number, counts as running. `factory open` then sends nothing, but
`factory daemon stop` would stop that hub.

## Gate

On `d73e774`. The final code, `670040a`, only moves `release` within
`tests/machines.rs`, so that this branch merges with T-18 without a conflict; there
the lint command and the 35 `machines` tests were run again and pass.

| Command | Result |
| --- | --- |
| `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` | exit 0 |
| all test binaries of `cargo test --locked`, in five parts side by side | exit 0: 144 unit, 108 `cycle`, 35 `machines`, 12 `cli_flow` |

`cargo test --locked` as one command is left to the factory gate.
