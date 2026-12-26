# Build: T-9

A triage run now starts on the remote base's current code, or its packet says
the checkout may be behind and which commit to read.

## Slices
1. Claimed triage run starts on the merged code: `src/checkout.rs`, the bounded
   update scope in `src/branch.rs`, the call in `queue::claim_item`.
2. A checkout that must not move stays put: the packet note,
   `queue::set_body_file`, the `packet:` line of `factory queue claim`.
3. Every start path within the time bound: the call in `runner::launch`,
   dispatcher, reply, approval, hook, and hanging-remote tests.
4. `docs/DESIGN.md`: module map, "Checkout update", queue and dispatcher text,
   known limits.

Each slice's tests were run and failed before its code, except the hook and
hanging-remote tests, which passed first time on the slice 1 update scope.

## Criteria and tests
Tests are in `tests/cycle.rs` (`checkout_*`) unless named otherwise.

| Criteria | Test |
| --- | --- |
| AC1, AC10 | `checkout_is_current_when_a_claimed_triage_run_starts` |
| AC2 | claim (above), `..._before_the_dispatcher_starts_triage` (dispatch and retry), `..._follows_a_reply_and_an_approved_proposal_but_not_a_phase` |
| AC3, AC4 a–f, AC7 | `..._left_alone`, `..._with_its_own_commits...`, `..._never_overwrites...`, `..._note_lasts_only...` (index lock) |
| AC5 | `checkout_keeps_untracked_files_it_does_not_overwrite` |
| AC6 | `checkout_without_an_origin_or_git_is_left_alone_without_a_note` |
| AC8 | `checkout_with_an_unreachable_origin_says_so` |
| AC9 | `checkout::tests::a_remote_that_hangs_costs_no_more_than_the_limit`, `checkout_update_runs_no_hook` |
| AC11, AC12 | `checkout_note_lasts_only_while_the_checkout_is_behind` |
| AC14 | `docs/DESIGN.md` |

Not tested on its own: the 55 second total (the hang test uses a 2 second
deadline) and credential or passphrase prompts.

## Beyond the plan
- `util::git_root` now goes through the bounded git helper, so base resolution
  inside an update has no unlimited git call.
- One update runs at a time per instance (`checkout.lock`), so two starts do not
  contend for the index and leave a false note.
- A git command of an update runs in its own process group, so a timeout also
  stops its helpers.

## Commands
- `factory gate T-9` -> lint pass, test pass
- `cargo run -- specs preview sdlc-factory` -> exit 0

## Findings
None were open.
