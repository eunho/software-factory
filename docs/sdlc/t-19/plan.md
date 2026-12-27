# Plan: T-19

## Approach

The change is in `src/service.rs`, `src/hub.rs`, `src/actions.rs`, `src/cli.rs`,
`src/supervise.rs`, the tests, and `docs/DESIGN.md`. No new dependency. The spec
can be built as written; two readings are below.

**A hub keeps a locked record of its address.** After it has bound its socket,
each hub, daemon or run by hand, writes `state/hubs/<pid>.json` with
`{"address": "[::1]:4790"}`, taken from `local_addr()`. It holds an exclusive OS
lock on that file until it ends. A reader trusts a record only while that lock is
held:

- The system drops the lock however the hub ends, so a record from an earlier hub
  is never used, also when its process number is in use again (AC4).
- One file per process, so a hub run by hand cannot hide the daemon's (AC11).
- The daemon's record is the one named by the number in `state/hub.pid`.

This was tried with a throwaway program on macOS (Rust 1.100, APFS): the record
is trusted at first sight and while the hub lives, and not after a kill, also
when a child process the hub had started was still running. Linux was not tried.

**Four details that are easy to get wrong:**

1. Write a temporary file next to the record, lock it, then rename it into place.
   The lock stays with the file, so nobody sees a record that is not locked yet
   or an old address under a new lock.
2. Readers probe with `try_lock_shared`, never with `try_lock` or `FileLock`. Two
   readers that probe exclusively at the same moment would each take the other
   for a living hub and trust an old record.
3. JSON, not plain text: `127.0.0.1:479`, cut off from `:4790`, is a valid
   address. Cut JSON is not valid. Port 0 is not a valid record either.
4. Keep the locked file in a named variable in `serve`. `let _ =` drops the lock.

**The key is tied to the type.** `doorway` takes a `SocketAddr` instead of text
and leaves the key out when the address is not loopback. No caller can then pass
a name, or send the key elsewhere (AC6, AC7). The page's unlock request uses the
same function.

### Two readings of the spec

- AC7 with `--print`: the private file is written in both cases, without the key.
  It leads to the page, and the sentence about locked buttons goes to stderr, so
  that stdout stays the path alone.
- AC8, "does not report the other program's address": no `url` and no
  `hub: http://` line. The bind error itself names the configured address, which
  the person needs. `hub.log` is appended to, so its last 12 lines can hold the
  `hub: http://...` line of an earlier hub at the address that is now taken. Show
  only what was logged since this start.

## Before slice 1

Merge `origin/main` (at least `979e773`, which has T-17) into the branch, and run
the gate once. T-18 is in verify and also changes `src/hub.rs`,
`src/supervise.rs`, and `tests/machines.rs`, but not `serve`,
`ensure_dispatcher`, or the tests used here. If it is merged by then, it comes
with the same merge.

## Slices

### Slice 1: `daemon start` and `daemon status` show where the hub listens

- Criteria: AC8, AC9, AC12; the record that AC4 and AC5 rest on
- Changes:
  - `service.rs`: write a record, and read one by process number. Before it writes
    its own, a hub removes the records that nobody holds.
  - `hub.rs`, `serve`: write the record right after the bind. An error ends the
    hub with its reason. Print `hub: http://{address}/` from the socket.
  - Build the address from `ip()` and `port()` alone: an IPv6 scope is not valid
    in a URL.
  - `DaemonStatus` gets `address: Option<SocketAddr>`. `url` and `reachable` use
    it. Without it they use one text made from the settings, with brackets around
    an IPv6 address that has none.
  - `daemon_start` waits for the record of its own child, not for a port that
    answers. When the child ends or 6 s pass, it fails as today, reaps the child,
    and removes `hub.pid`. If `hub.pid` cannot be written, it ends the child:
    today that leaves a hub nobody can stop.
  - Hold a `FileLock` on `state/hub-start.lock` during a start, and look again for
    a running daemon once it is held. Two `factory up` at once would otherwise
    overwrite and then remove each other's `hub.pid`, now that the second start
    fails. A daemon that already runs is returned before the lock.
  - Where the OS is not Unix, a locked file cannot be read. There the process
    being alive decides, as `pid_is_hub` already does.
  - `cli.rs`: the text of `start` and `status` says when the shown address comes
    from the settings.
- Tests:
  - Unit, `service.rs`: not trusted are a record without a lock, cut at every
    length, empty, with a name in place of an IP address, or with port 0. Two
    readers at once do not trust an old one. The settings' text for `::1`,
    `[::1]`, a name, and IPv4.
  - `tests/machines.rs`, names starting with `daemon_`: move the stand-ins for
    `ssh`, `SHELL`, and the openers out of `Hub::serve` so that a daemon gets them
    too. Add a guard that runs `daemon stop` when a test ends, declared after the
    sandbox. Cases: default host, `::1`, port 0, settings changed while it runs,
    port taken (exit 1, no `hub.pid`, no `http://` in the output, with an earlier
    hub's line in the log), `state/hubs` replaced by a file (the start fails and
    says why), two starts at once (both succeed, one hub, `daemon stop` ends it).
- Check: `cargo test --locked daemon_ && cargo test --locked --lib service::`
  -> all pass, and more than 0 were run in each; then
  `cargo test --locked --test cycle the_factory_updates_itself` -> 1 passed (stop, start, and put back)
- Risk / rollback: the riskiest seam, so it comes first. A start that is too
  strict leaves a factory without a dispatcher. Revert the commit.

### Slice 2: a hub run by hand on the configured address counts

- Criteria: AC10, AC11
- Changes:
  - `service.rs`: when no daemon runs, look for a held record whose port is the
    configured one and whose IP address is one the configured host resolves to,
    in that order. Compare `ip()` and `port()` only.
  - `daemon_status` puts it in `address`, while `running` stays false and `pid`
    null. `daemon_start` returns it instead of starting a hub. It looks once more
    when its own child has ended, for a hub run by hand that was faster.
  - `supervise.rs`, `ensure_dispatcher`: a known `address` is `running` too, not
    `started`.
  - `cli.rs`: `daemon start` says that a hub already runs, not `hub started` with
    `pid ?`.
- Tests: `daemon_` cases with `Hub::serve` on the configured address and on
  `localhost` (start succeeds, no `hub.pid`, one record, `daemon status` exits 1
  with `address` set, `daemon stop` leaves the hub alone), and on another port
  beside a daemon. For `factory up`, a unit test of `ensure_dispatcher` with a
  record held by the test itself. It must not get as far as starting a hub: the
  program would be the test binary.
- Check: `cargo test --locked daemon_ && cargo test --locked --lib dispatcher`
  -> all pass, and more than 0 were run in each
- Risk / rollback: a hub that wrongly counts leaves no dispatcher. The lock and
  the address must both match. Revert the commit; slice 1 stands without it.

### Slice 3: `factory open` sends the key only to that address

- Criteria: AC1, AC2, AC3, AC4, AC5, AC6, AC7
- Changes:
  - `actions.rs`: `doorway` as described under Approach. `unlock` passes its
    `SocketAddr`.
  - `cli.rs`, `open`: take `address` from `daemon_start`. When the daemon runs
    without a known one, ask again for up to 6 s. Then fail with one line that
    says the hub must be restarted and names `factory daemon stop`, then
    `factory open`. If the daemon ends during the wait, fail and name the log.
    Never fall back to `url`.
  - `dashboard:` shows the same address.
- Tests, `tests/machines.rs`, names starting with `open_`, each reading the
  private file and the stand-in opener's calls:
  - AC1: one run for each address of `localhost`, with a real listener at the
    other, as in `unlock_leads_to_the_listening_address_of_localhost`. Without
    `--host`, the system picks the address, so put the second listener on the one
    that is not wanted before the hub starts.
  - AC2: default host, `::1`, port 0, and settings changed after the start.
  - AC3 and AC4: port taken; hub killed with `kill -9` and its address taken;
    `hub.pid` naming a live process that is not the hub. Nothing is sent: exit 1,
    no opener call, no private file.
  - AC5: record missing, and cut off in place: nothing is sent. Record moved away
    and back within the wait: it opens. Run these at the same time, since each
    waits 6 s.
  - AC7: `0.0.0.0` with a token, with and without `--print`: no key in the file,
    and the sentence is said.
  - The key is in `page.key` and `open.html` only, as `unlock_over_a_connection`
    checks. Share that search.
- Check: `cargo test --locked open_ && cargo test --locked unlock` -> all pass,
  and more than 0 were run in each
- Risk / rollback: the key goes to the wrong place, or `factory open` refuses in
  normal use. Revert the commit; slices 1 and 2 stand without it.

### Slice 4: the design document

- Criteria: AC14, AC15
- Changes, `docs/DESIGN.md`: the files list (`state/hubs/<pid>.json`,
  `state/hub-start.lock`), Daemon (the record, when it is trusted, what `start`
  waits for, `address`, a hub run by hand), Actions and the `open` command (no
  address, beyond loopback), `up` step 11, and the spec's known limit. In
  `README.md`, the entry about a port in use: `daemon start` now fails there.
- Check: `grep -n 'state/hubs\|hub-start.lock' docs/DESIGN.md` -> both are found;
  then the gate commands -> exit 0
- Risk / rollback: text only. Revert the commit.

## Gate commands

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## How verify drives it

- The built `factory`, a temporary `FACTORY_HOME`, free ports, stand-ins for
  `open` and `xdg-open` first on `PATH`, and `FACTORY_SEAT` and `FACTORY_RUN`
  unset for `factory open` only. Never the operator's hub or home. Stop each
  daemon at the end.
- The table "Observed on the base" in the spec is the list to repeat. Check the
  hub's socket with `lsof -nP -iTCP -sTCP:LISTEN`, not with the record.
- AC5 with a real earlier version: build `979e773` in a worktree of its own, start
  its daemon, then run the new `factory open` on the same home. Also run that
  hub by hand, then `daemon start`: "Address already in use".
- AC10 with `factory up` needs `tmux` and a stand-in agent, as in
  `tests/cycle.rs`.
- Linux stays unchecked unless verify has one. Say so in `verify.md`.

## Follow-ups

None.
