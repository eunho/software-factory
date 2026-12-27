# T-19: Use the bound hub address for `factory open`

## Problem

`factory open` hands the page key to the browser at an address built from the
settings (`daemon.host`, `daemon.port`), not at the one the hub listens on. When
these differ, another program, possibly of another account, can receive the key,
and with it every action of the page. T-17 fixed this for the page's "Unlock"
button only.

## Outcome

The key only ever goes to the loopback address and port that the running hub's
own socket has. When that is not known, `factory open` says what to do and
sends nothing. The commands that show the hub's address show the same one, in a
form a browser accepts.

## Observed on the base

`main` at `979e773` (T-17 merged), macOS, disposable homes, `localhost`
resolving to `::1` and then `127.0.0.1`. `factory open` was not run, because it
refuses a seat. By code it writes the `url` of `daemon start` and the key into
the private file.

| Settings | Situation | Result of `daemon start` |
| --- | --- | --- |
| `127.0.0.1` (default) | another program has the port | **success**, `reachable: true`, with that program's address. The hub ends with "Address already in use" |
| `localhost` | others have the port on both addresses | the same |
| `localhost` | another program has it on `::1` | hub on `127.0.0.1`, `http://localhost:PORT/`, which leads to the other program first |
| `::1` | nothing else | `http://::1:PORT/`, not a valid address |
| port 0 | nothing else | fails after 6 seconds, although the hub listens |
| `127.0.0.1` | port changed in the settings while the hub runs | success, with the new port, where the hub does not listen |
| `127.0.0.1` | `factory serve` runs by hand on that address | success, by the same mistake as in the first row. The second hub ends, the address is right |

The first row is new: the fault does not need `localhost` or IPv6. The last row
is a trap: it is normal use that works only through the fault. If start merely
became strict, `factory open` would fail there and `factory up` would mark the
instance `degraded`.

## Terms

- **Bound address**: the IP address and port the hub's listening socket has.
- **Daemon**: the hub that `factory daemon start` started (`state/hub.pid`).
- **Hub run by hand**: `factory serve` for the same `FACTORY_HOME`.
- **Private file**: `state/open.html`, which carries the key to the browser.
- **Sends nothing**: exit 1, no opener started, private file not written.

## Acceptance criteria

`factory open`, with and without `--print`:

- AC1 (repro): `daemon.host` is `localhost`, which has two loopback addresses,
  and another program listens on the same port at one of them. The private file
  leads to the hub's bound address. This holds whichever of the two the other
  program has.
- AC2: the private file leads to the bound address, as an IP address and port,
  also for: the default host; `::1`, written `http://[::1]:PORT/`; port 0; and a
  host or port changed in the settings after the hub started.
- AC3: when the hub cannot listen because its port is taken, `factory open`
  sends nothing. It fails as `daemon start` does (AC8).
- AC4: an address from an earlier hub is never used. After the hub was killed
  and another program took its address, `factory open` leads to a new hub or
  sends nothing. The same holds when `state/hub.pid` names a live process that
  is not that hub.
- AC5: when the daemon runs and its bound address cannot be learned (a hub of an
  earlier version; a missing or unreadable record), `factory open` sends
  nothing. One line says that the hub must be restarted and names
  `factory daemon stop`, then `factory open`. A hub that is only just starting
  is waited for, up to the 6 seconds of a start.
- AC6: only a parsed IP address and port reach the private file, never text
  copied from a record or from the settings.
- AC7: when the bound address is not loopback, `factory open` opens the page
  without the key and says that its buttons stay locked, because the hub listens
  beyond this machine.

`factory daemon` and `factory serve`:

- AC8: `daemon start` succeeds only when the hub it started, or one that AC10
  names, listens. When the port is taken by anything else, it exits 1 with the
  end of the log, does not report the other program's address, and leaves no
  `state/hub.pid`.
- AC9: `daemon start` and `daemon status` show the bound address in `url` and
  test that address for `reachable`. JSON has one new field, `address`: the
  bound address of the daemon or, when none runs, of a hub that AC10 names, such
  as `"127.0.0.1:4790"` or `"[::1]:4790"`; otherwise `null`. Without a known address, `url` and `reachable` use the settings
  as today, with IPv6 in brackets. When the daemon runs and its address is not
  known, the text output says that the shown one comes from the settings.
- AC10: a hub run by hand listens at the configured port on the configured
  address, or on one of the addresses of a configured name. `factory open` leads
  to it, `daemon start` succeeds and shows its address, `factory up` is not
  `degraded` because of it, and no second hub is left running.
- AC11: a hub run by hand on another port neither changes nor hides the
  daemon's address. `factory open` leads to the daemon, as today.
- AC12: the `hub: http://.../` line that `factory serve` prints shows the bound
  address.

Tests and documents:

- AC13: Rust tests cover AC1 to AC12. Those for AC1 use a real second listener
  on the other loopback address, one run for each address the hub can have.
  Where `localhost` has only one address, the test still checks the one.
- AC14: `docs/DESIGN.md` says how the bound address is learned and when it is
  not trusted, what `factory open` does without it and beyond loopback, what
  `daemon start` waits for, the new `address` field, any new file under
  `state/`, and the known limit below.
- AC15: the repository's lint and test commands pass.

## Edge cases

- The hub cannot make its address known, for example because the disk is full:
  the start fails and says why.
- A record cut off by a crash counts as not known, never as another address.
- `0.0.0.0` and `::`: `url` shows the bound address, `http://0.0.0.0:PORT/` or
  `http://[::]:PORT/`. AC7 applies.
- A host written in brackets in the settings is not put in brackets twice.
- A hub of an earlier version run by hand cannot be recognised. `factory open`
  and `daemon start` then fail with "Address already in use" until it is
  restarted.
- Two factory homes with the same port: the second `daemon start` now fails, and
  its `factory up` is `degraded`, as `docs/DESIGN.md` already asks for a
  dispatcher that did not start.

## Must stay the same

- `factory open` starts the daemon if needed, opens Home, prints the private
  file with `--print`, names the file when no browser opens, and is refused for
  a seat.
- The private file stays readable by its owner only. The key is on no command
  line and in no log, event, or output.
- What the hub binds to, the token rule beyond loopback, the `Host` and `Origin`
  checks, `/healthz`, and the unlock request.
- The names, types, and meaning of the other JSON fields. `host` and `port` are
  the settings; `running` and `pid` are the daemon. `daemon status` exits 1 when
  the daemon does not run.
- `daemon stop` stops the daemon only, never a hub run by hand.
- `daemon start` returns at once when the daemon already runs, and a start takes
  at most 6 seconds to be judged.
- `factory update` can still stop, start, and put back a hub.

## Non-goals

- Listening on both loopback addresses, or choosing which one `localhost` gets.
- Accepting a host in brackets in the settings.
- Stopping or preventing a second hub on another port (AC11).
- Changing how the page stores the key, or the bundled skills.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Without a known address, send nothing, also when the settings hold an IP address | Settings can change after the start, and one rule is easier to trust. It costs one restart after an upgrade by hand; `factory update` restarts the hub itself | `ticket.md`, factory default |
| Do not restart the hub by itself in that case | A restart stops the dispatcher; the person should decide when | factory default |
| The false success of `daemon start` is part of this ticket | It sends the key to another program with the default settings | observed |
| A hub run by hand on the configured address counts | `README.md` offers `factory serve`, and this works today | observed, `README.md` |
| No key beyond loopback | The hub refuses every page action there, so the key is of no use, and `0.0.0.0` is no single address | `docs/DESIGN.md`, factory default |
| One new JSON field, all others keep their type | Scripts can tell a bound address from a configured one, and nothing breaks | factory default |
| The way a hub makes its address known is left to plan | The command and the hub are separate processes. A record tied to the hub's process fits AC4, AC10, and AC11 | factory default |
| A page kept unlocked as `localhost` is locked at the numeric address until the next `factory open` | Browsers keep the key per address, as already documented | `ticket.md`, `docs/DESIGN.md` |

## Known limit

When the hub ends after `factory open` checked it and before the browser loads
the page, another program could take the address in between. Needs exact timing.

## Notes for plan, build, and verify

- T-17 is merged. This branch still starts at `2ca069f`: build first merges
  `origin/main`.
- `tests/machines.rs` has a sandbox with stand-in openers and a listener on the
  other loopback address. `factory open` starts a daemon that outlives a test,
  so each test must stop it.
- Never run these checks against the operator's hub or home. Use a temporary
  `FACTORY_HOME`, free ports, and a stand-in `open` or `xdg-open`.
- For AC5, a hub built from `979e773` is a real earlier version.
- Keep the key, home folders, and the computer's name out of saved evidence.

## Open questions

None.

## Follow-ups

None.
