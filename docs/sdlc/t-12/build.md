# Build: T-12

## Slices

1. **Refusal and correction** (`feat: refuse to complete a phase whose next step
   is not valid`). `finished_step` in `src/sdlc.rs` is the one rule; `route_status`
   and `completion_refusal` both call it. `finish_if` in `src/queue.rs` computes
   the refusal before the lock and raises it after the custody check. The two
   first cycle tests failed with "completion was accepted" before the change.
2. **Everything else as before** (`test: completion behaves as before for
   everything else`). Covers AC4, AC7, AC8. Removing the set-aside-status guard
   makes its test fail.
3. **Design** (`docs/DESIGN.md`: Queue, Router and advance, Tests).

## Differences from the plan

- The plan gated the check on `routed_phase`, which leaves out triage items.
  The spec names `triage fail` (AC3) and counts triage as a phase, so
  router-created triage items and the triage item intake files (source
  `local`, now `INTAKE_SOURCE`) are checked too.
- Two more cases pass through: a status the router set aside (`void_status`),
  and a ticket that is closed or not approved. The router reads no result there.

## Commands

- `factory gate t-12`: lint pass, test pass, `gate: pass`.

## Note

- `tests/machines.rs` `machine_actions_add_check_and_remove_under_the_page_key`
  failed in 2 of the runs made during this build and passed on rerun. This
  ticket does not touch that area.

## Findings fixed

### r1 · Fresh triage errors can close the run (round 2)

- Reproduced with
  `a_fresh_triage_result_is_checked_where_the_router_would_set_it_aside`
  (`tests/cycle.rs`): before the fix it failed with "completion was accepted".
- Cause: `completion_refusal` exempted everything `void_status` sets aside.
  That rule reads ticket history and state, not who wrote the text, so a result
  the run pushed on an approved proposal, or one asking a person once the
  ticket was ready, was taken as old text.
- Fix (`fix: check a fresh triage result the router would set aside`): the
  exemption also needs the run to have started from that text. The test that
  `settle_acknowledged` already used is now `held_at_start`, shared by both.
  The router is unchanged.
- The regression covers both cases: refusal, records unchanged, heartbeat,
  correction and completion in the same run. The existing stale-text test
  passes unchanged.

## Round 2 commands

- `factory gate t-12`: lint pass, test pass, `gate: pass`.
- `cargo test --locked`: 243 passed (126 + 12 + 91 + 14), 0 failed.

## Known limits and follow-ups

- The router, unchanged here, still sets aside those two fresh triage results
  when it reads them: an accepted `human` next on such a ticket goes to define
  instead of a person. Follow-up, outside this ticket.
- A triage run starts from the head its packet was written for. Text pushed
  between then and the claim counts as the run's own and is checked; the run
  can correct it.
