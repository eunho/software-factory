# Build: T-22

All eight slices of `plan.md` are built, one commit each. No finding is open.

| Slice | Commit | Criteria | Proof |
| --- | --- | --- | --- |
| 1 the choice | `c2bfc6b` | A1-A5 | `cargo test merging_` |
| 2 the merge step | `a7db5a7` | A14, A15, A17, A18 | `cargo test merging_step merging_choice` |
| 3 risk, paths, policy, tries | `0137253` | A6, A8, A13 | `cargo test merging_` |
| 4 check files | `b03c6f7` | A7 | `cargo test checkfiles_` |
| 5 question and approval | `54d5f0e` | A9-A13, A16 | `cargo test merging_` |
| 6 marks | `94cc02f` | A18, A19, A21, A22 | `cargo test merging_` |
| 7 the page | `94c6f87` | A1, A2, A9-A11, A15, A19-A21 | `evidence/page.mjs`, output in `evidence/build-page.txt` |
| 8 skills, roles, documents | `71d8f66` | A23, A24 | `grep -rln "factory merge" ...`: all six places |

## Commands run on `71d8f66`

- `cargo fmt --check`: exit 0. `cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`, its test programs run beside each other: library 151 passed,
  `machines` 18, `cli_flow` 12, `cycle` 128; none failed or ignored.
- `cargo run -- specs preview sdlc-factory`: exit 0.

On the working tree that became `94c6f87`:

- `node docs/sdlc/t-22/evidence/page.mjs src/web <built factory>`: 66 checks `ok`,
  none failed. Two of them take a ticket through a hub, home, repository, and bare
  remote of their own: one merged without a question (A1), one with **Merge it** on
  the page (A10). It was not run again after slice 8, which changes text only.

No choice, approval, or merge was made in the running factory.

## Decisions while building

- An unknown program in `package.json`, make, or just is reported only when a check
  command reaches its script or recipe. Files are taken from all package scripts.
- `risk: null` counts as missing. Other values must be exactly `low`, `medium`, or `high`.
- Run records that cannot be read are "cannot tell". A `step.json` that cannot be
  read keeps the ticket waiting.
- The step's record is removed when nothing was merged, so a later merge by hand is
  marked as outside the factory.
- A person who closes the question with a queue command is asked again.
- On the page the ticket's proof line "Cleared to merge" is now "Proven", since a
  clearance no longer allows a merge.

## Known limits

They are in `docs/DESIGN.md` under Known limits: scripts in other languages are not
followed, a folder or pattern in a command names no file, and a merge that lands after
the step gave up is marked as outside the factory. The plan's limit about a squash merge
by hand while the question waits no longer holds: it is noticed.

## For verify

- `docs/DESIGN.md` and the skills were written last. Compare their words with the
  behavior, above all the exit codes and what ship does after exit code 3.
- `gh pr merge` against a real forge was not tried. The tests merge in a bare remote as a
  merge commit, a squash, a rebase, and a fast-forward.
