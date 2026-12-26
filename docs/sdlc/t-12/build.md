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

None were open.
