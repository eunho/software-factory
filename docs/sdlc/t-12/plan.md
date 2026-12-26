# Plan: T-12

## Approach

Refuse inside the one close path, `finish_if` (`src/queue.rs`), with a rule
that lives next to the router (`src/sdlc.rs`).

- **One rule.** Add a pure function in `src/sdlc.rs` that takes the normalized
  `phase`, `status`, and `next` of a finished result and returns the next step
  or what is wrong: the status is not in the routable list (`pass`, `fail`), or
  `next` (after `default_next`) is neither `human` nor in `allowed_next`.
  `route_status` calls it in place of its own status and table tests, keeping
  its reasons and text. The message's allowed values come from the same list
  and `allowed_next`; `blocked` is added to the status list for the message.
  Lowercasing and trimming stay one shared step.
- **The check.** A second function in `src/sdlc.rs` takes the queue item and
  returns `Option<String>`, the refusal. It applies only when the item is
  `claimed` and `routed_phase`, and `FACTORY_SEAT` or `FACTORY_RUN` is set and
  not blank. It reads the pushed status with `read_ticket_status(.., true)`, as
  `judged_result` does. Every failure to load or read returns `None`, as do a
  status that is absent, does not parse, names another phase or another ticket
  (an empty `ticket` counts as this one), or says `running` or `blocked`.
- **Where it runs.** In `finish_if`, only for `QueueStatus::Done` with
  `Authority::Caller`. Compute it before the queue lock (it fetches), and before
  `judged_result`. Raise it inside the lock **after** `check_custody` and before
  `item.run.take()`. So custody errors win, and a refusal writes nothing: no
  queue change, run end, verdict, or event. `judged_result` keeps its errors.
- **Message.** One line naming the item's ticket, the field, the value, and the
  allowed values, and saying to correct `status.json`, push, and complete
  again. The value is cut with `util::truncate_chars` and printed with `{:?}`
  so control characters are escaped. It goes only to the returned error.

## Slices

### Slice 1: a bad result is refused, then corrected in the same run
- Criteria: AC1, AC2, AC3, AC5, AC6, AC9
- Changes: `src/sdlc.rs` (shared rule, check, `route_status` uses the rule);
  `src/queue.rs` (`finish_if`); `tests/cycle.rs`.
- Tests first:
  - cycle test (AC1, AC5, AC6): build run pushes `next` holding a sentence;
    `queue complete` fails naming `next`, the value, `verify`, `human`; the item
    is still `claimed` with the same run, its history and the event log are
    unchanged, and `queue heartbeat`/`heartbeat` for the run works; push the
    fix, complete, advance: verify is queued and no human item exists. `seat_run`
    asserts success, so drive claim, push, and complete by hand or split a
    helper out of it.
  - the same for a verify item: nothing recorded at the refusal, and the router
    accepts the corrected result (review is queued);
  - unit table for the shared rule: unknown status (also with `next: human`),
    empty status, skipped phase, `done` from `fail`, unknown word, `triage fail`
    naming only `human`.
- Check: `cargo test --locked` -> the new tests pass; existing router tests
  pass unchanged.
- Risk / rollback: an existing test may complete as a seat with a result it
  means to send to a person. Such a test should push the bad result by another
  route (operator completion); do not weaken its assertion. Rollback: revert
  the slice commit.

### Slice 2: everything else completes as before
- Criteria: AC4, AC7, AC8
- Changes: tests, plus fixes in the check if they fail.
  - unit table: every `allowed_next` entry, `next: human` with `pass`/`fail`,
    empty `next` with a default, mixed case and spaces;
  - cycle tests: `blocked` with any `next`, `running`, absent, not JSON, other
    phase, other ticket, unreadable remote (a non-judge item completes; a verify
    item still gets the `could not read the pushed` message);
  - a person completes a bad result with neither variable (also with
    `--actor`); `queue fail`, `block`, `handoff` from a seat are not refused; a
    hand-made item is not refused; a taken-back run gets the custody message,
    not the content one.
- Check: `cargo test --locked` -> pass.
- Risk / rollback: none beyond slice 1; revert.

### Slice 3: the design says so
- Criteria: AC10
- Changes: `docs/DESIGN.md`: under Queue (beside custody) the refusal, who and
  what it applies to, when it stays out of the way; under Router and advance
  that completion and `route_status` share the rule; add the case to §14 Tests.
- Check: `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked` -> clean.
- Risk / rollback: docs only.

## Verification surface

Verify drives the built `factory` binary against a temporary `FACTORY_HOME` and
a repository with a bare `origin`, as `tests/cycle.rs` does: claim a phase item,
push a bad `status.json`, complete (refused, item still claimed), push the fix,
complete, `factory serve --once`, and read the queue.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Notes and known limits

- A verify or review completion now fetches the branch twice. A push that lands
  between the two reads of the same completion is not handled; the router's own
  check still applies.
- T-11 is open on its own branch; if it merges first and touches these files,
  merge the base and keep both.

## Follow-ups

- Other content checks of `status.json` at completion (ticket: "Not now").
