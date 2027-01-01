# Build: T-34

All five slices of `plan.md` are built, on base `5fc9d07`. The second build fixed v1,
the third r1.

## Findings fixed

- **r1** (major, AC10, AC11, AC13 to AC15, AC19): when the verify receipt could not be read while a review pass
  was taken in, the review was recorded without `after`, and what it weakened was lost for good.
  `proof::record_verdict` now records a review pass only when it can name the verify pass it followed.
  - Otherwise it records nothing, and removes the earlier review receipt and the clearance, as a fail does.
    An earlier review could still cover the code and would hide the new one.
  - The next `advance` that can read the receipt takes the review in with its `after`, as long as its status is
    still the head. If the branch has moved on, no review pass is on record and the ticket is judged again.
    An old review is never tied to a later verify.
  - Receipts written before this field existed still load as they did; the reading side is unchanged.
  - Test: `merging_stand_in_outlasts_a_verify_receipt_that_could_not_be_read` runs review's sequence, once with
    an unreadable and once with a missing receipt, after an earlier round that proved all for real. It checks
    the line on the page and in `ship-check`, exit code 3, the unchanged base, and that a later verify
    replaces the downgrade. It failed before the fix.
  - `docs/DESIGN.md` says so beside the verdicts.
- **v1** (major, AC16 and AC19): `factory --json route` printed the whole pushed status, so the ids
  of criteria and the reasons in it. Later steps carry both fields on, so they were there while the merge
  question was open. The command now leaves `outside` and `proofs` out of the status it prints
  (`src/cli.rs`). The pushed file, what the factory keeps, and the status in `/api/ticket` are unchanged.
  - Test: `merging_stand_in_asks_a_person_first` now pushes a blocked ship status that carries define's
    list and verify's record, and checks the whole JSON route, not only its label. It failed before the
    fix. It also checks that `/api/ticket` still has both fields.
  - `evidence/statuses.py` expected both builds to print the two fields alike. It now expects this build to
    leave them out of the route, and its ticket API to have them as the base build read them.
  - `docs/DESIGN.md` says so beside `route_for_ticket`.

| Slice | What is there now |
| --- | --- |
| 1 | `src/outside.rs`: the forms of `outside` and `proofs`, the rule (AC9), the lines a person reads, and `merges/<ticket>/outside.json`. The verdicts keep `proofs`, and review's keeps `after`. The case `stand-in` in `merging.rs`. The brief of the merge question has its fixed words only |
| 2 | `ship-check` prints the lines "for the pull request" and gives `stand_ins` with `--json`, also after an approval and after the merge; `merge` lists them under the case |
| 3 | `stand_ins` in `/api/ticket`, the nested list on the merge card, the card "Not tried for real" on the ticket's page, and the text of the setting on Projects |
| 4 | The skills contract, define, verify, review, ship, `factory-sdlc`, `review-team`, four roles, `README.md`, the known limits, and a test that reads the contract's example with the factory's own reader |
| 5 | `evidence/statuses.py`, run on every status file in this repository's history |

`docs/DESIGN.md` changed with each slice.

## Found while building

- A review verdict without `after` counted when no verify pass covered the commit, because both
  were "none". A unit test found it; review now counts only for a verify pass that is there.
- T-22's page script, in its part with a real hub, merges through `sh -c`, which the merge step has
  refused since T-22's last fix. `evidence/page.mjs` of this ticket uses a plain `git push`. T-22's
  script was left alone; its part with made-up data passes.

## Choices

- When the code is on the base already and no `merged.json` is there yet (merged by hand),
  `ship-check` judges the commit as it is now instead of showing nothing.
- The ticket's page goes by the verify pass accepted last, also while newer code waits for
  its verify. The card and `ship-check` are about one commit: a verify pass that does not cover it
  counts as silent.
- In `statuses.py` the added fields are tried from a plain folder, since they can only change how
  the text is read; each file as it is, is tried on its branch too. Before that, one run
  took all three forms through the branch: the same result for 629 of 629 files each.

Existing tests: only the define statuses of `at_ship` and of
`merging_asks_again_when_the_code_changed_after_an_approval` got `"outside": {}`, and the unit
tests' `Desk` an empty list. No assertion changed.

## Commands run

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo run -- specs preview sdlc-factory`: exit 0 on the final tree.
- All tests of `cargo test --locked`, the test programs side by side: library 198, `cli_flow` 12, `cycle` 239,
  `machines` 18; none failed or ignored. Afterwards one sentence of the contract skill was reworded; all
  but `cycle` were then run again on the final tree and passed. The factory's own gate runs everything again.

- `node docs/sdlc/t-34/evidence/page.mjs src/web target/debug/factory`: 3 checks ok, exit 0
  (`evidence/build-page.log`). Headless Chrome, a hub and a remote of its own: the lines after verify, on
  the card, and after the merge; a reason with HTML in it is text; nothing when nothing counts.
- `node docs/sdlc/t-22/evidence/page.mjs src/web`: all passed, exit 0.
- `python3 docs/sdlc/t-34/evidence/statuses.py <base build> target/debug/factory`: all passed, about
  two minutes (`evidence/build-statuses.log`). 629 different status files of 21 tickets read and route the
  same with both builds, as they are and with the fields in a good and in a wrong form. This
  ticket's own list of 23 criteria is kept and read. There is no real `proofs` yet: verify of this
  ticket writes the first.

Second build (v1), on the final code:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo run --locked -- specs preview sdlc-factory`: exit 0.
- All tests of `cargo test --locked`, the test programs side by side: library 198, `cli_flow` 12, `cycle`
  239, `machines` 18; none failed or ignored.
- `python3 docs/sdlc/t-34/evidence/verify-flow.py`: all passed. The ids and the reason are now 0 times in the
  status and in the full JSON route, where verify counted 2 and 1.
- `python3 docs/sdlc/t-34/evidence/statuses.py <base build> target/debug/factory`: all passed, 641 of 641
  files in every form (`evidence/build-statuses.log`, which replaces the log of the first build). It took five
  minutes on a busy computer.
- `node docs/sdlc/t-22/evidence/page.mjs src/web`: all passed.

Third build (r1), on the final code:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo run --locked -- specs preview sdlc-factory`: exit 0.
- All tests of `cargo test --locked`, the test programs side by side: library 198, `cli_flow` 12, `cycle`
  240, `machines` 18; none failed or ignored.
- `statuses.py` and the page scripts were not run again: how a status is read, and the page, did not change.

## For verify

- Follow `skills/factory-verify/SKILL.md` on this branch, and write `proofs` for AC1 to AC19 and S1 to
  S4. Then run `statuses.py` again: its last line names the words of that record.
- The base build for `statuses.py`: `git worktree add --detach <dir> 5fc9d07`, then `cargo build`
  there.
- `page.mjs` takes one to two minutes, `statuses.py` up to five.
- The last lines of `verify-route.py` print whether the route's status has `proofs` as pushed. Since the fix
  of v1 that is 0, as it should be.
