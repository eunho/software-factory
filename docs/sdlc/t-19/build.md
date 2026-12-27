# Build: T-19

All four slices of `plan.md` are built, in its order, on a branch that has
`origin/main` at `979e773` (T-17). No new dependency. No open findings.

## Slices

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
- A unit test that let go of a record failed once in a full run: a program that
  another test was just starting still had the lock. The tests wait for the
  release now. In use, a killed hub that was starting a program at that moment
  has its record trusted until that program is loaded.

## Not checked

A real browser; Linux.

## Gate

`factory gate T-19` on the final code: `lint` pass (exit 0), `test` pass
(exit 0).
