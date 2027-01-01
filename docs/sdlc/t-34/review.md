# T-34 independent review

**Fail · Build next · High risk.** One transient read error can cause an automatic
merge despite a Review downgrade. This changes who may authorize a merge.
After the fix, run Verify and Review again.

Reviewed `8720c3a` against `5fc9d07`. The Verify candidate was
`f4b3cb29be403bca306a24ddacfb3c7bd90d3727`. Comparing it to the routed head
with `git diff --exit-code f4b3cb2 8720c3a -- . ':(exclude)docs/sdlc/t-34'`
returned 0 with no output. The factory gate for that candidate recorded
`passed: true` for lint and test. No answer was pending.

## r1 · major · open — A temporary Verify read error loses Review's downgrade

AC10, AC11, AC13–AC15 and AC19. Review can pass while weakening a proof.
If the factory cannot read the Verify receipt when it records that pass, the
downgrade can disappear from the decision, ticket and pull request lines
even after the original receipt is readable again. No new Verify pass or
approval is needed for this failure.

**Reproduction.** I built with `cargo build --locked --offline` and used the
CLI helpers from `evidence/page.mjs` with separate temporary homes, clones
and bare remotes. I used `serve --once --port 0` for individual ticks so the
dispatcher could not race the fixture. Both runs used automatic merge,
low risk, a green test command and no other case.

1. Run through Review with Define's `{"AC1":["test service"]}` list. Verify
   records AC1 as `real`. Review passes with AC1 set to `stand-in` and a
   nonempty reason. Complete Review before the next advance.
2. In the retry run only, make the fixture's `verdicts/t-1/verify.json`
   unreadable for the first `factory advance T-1`. Restore read access to
   the identical file before the next tick. Leave the branch unchanged.
3. Tick again, claim the queued Ship item and push running Ship with both
   fields carried forward. Run `factory --json ship-check T-1` and
   `factory merge T-1 -- git -C <work> push -q origin <head>:refs/heads/main`
   in that isolated run. Compare the bare base ref before and after.

| Observation | Control | One read outage |
| --- | --- | --- |
| First route | ship | verify |
| Review AC1 on replay | stand-in | stand-in |
| Review `after` present | yes | no |
| Ship check `person`, number of lines | true, 1 | false, 0 |
| Merge exit | 3 | 0 |
| Local base | unchanged | advanced to checked head |

I reproduced the difference twice through Ship check and once through the
merge itself. No live project settings, approvals or base branch changed.

**Cause.** `src/sdlc.rs:1908–1911` records the judge's pass even when
`src/proof.rs:464–465,980–994` initially routes back to Verify for missing
evidence. `src/proof.rs:428–441` turns the read error into an absent
`after`. On recovery the same-head return at lines 425–427 preserves that
incomplete receipt. Both verdicts now cover the code, so Ship runs.
`src/outside.rs:215–224` discards the unlinked Review record. The empty
result adds no case at `src/merging.rs:637–641`, so the merge step proceeds
at lines 1109–1123. The initial read outage is the only fault.

**Requested fix.** Preserve the identity of the Verify pass Review followed.
When that cannot be established, keep the Review result pending or require
a fresh judgment before relying on it. Distinguish read failures from
legitimate legacy records. Avoid attaching an old Review to a later Verify.
Add this recovery sequence to `tests/cycle.rs` beside line 8624. Assert the
downgrade is honored after recovery, including the displayed line, exit 3
and unchanged base, and that a genuinely later Verify still replaces it.

## Five axes

- **Correctness — fail.** r1. The ordinary three list cases, missing method
  handling, ordering, review precedence and merge snapshots match the plan.
- **Scope — pass.** The diff covers the new rule, accepted records, views,
  instructions, documentation, tests and this ticket's artifacts. No unrelated
  product change, policy edit, dependency or additional phase.
- **Security — fail.** r1 removes a required approval. On the ordinary path,
  reasons use text nodes on the page and bounded single lines in terminal
  output. The queue brief uses fixed wording. I found no secret or private
  sample content in the evidence. The JSON route regression v1 stays closed.
- **Tests — fail on recovery coverage.** Existing assertions remain intact.
  The test at `src/merging.rs:1587` treats an absent link as an earlier
  review. The cycle at `tests/cycle.rs:8624` runs Verify again. Neither
  covers recovery of the same receipt before that rerun.
- **Simplicity — pass.** One rule computes display lines. The CLI, card and
  ticket share the decision data. Keep the fix at the receipt boundary.

## Evidence and outside dependencies

Checked all 23 methods against the Verify table. The list matches Define's
pass at `6a22982`, and the proofs match the real checkpoint at `ad514bb`.
No missing outside dependency or unsupported method found. The new failure
was observed on the real factory and Git. The proof methods therefore stay
unchanged while the verdict returns to Build.

- AC1, AC3–AC6, AC8, AC17–AC18. Read the changed bundled instructions, four
  roles, handbook, README and DESIGN alongside `evidence/verify-words.log`.
  They set the trial limits, comparison, reporting and downgrade duties.
- AC2, AC7, S3. Reviewed the replay scripts and `verify-v1-history.log`
  and `verify-v1.log` under `evidence/`. All 645 distinct statuses across
  21 tickets matched in each comparison. The actual 23 entries were read
  in both orders. The valid fixtures use the same array and method types.
  There was no historical stand-in reason to compare.
- AC9–AC16, AC19, S1–S2, S4. Reviewed the CLI cycles, unit tests, projection
  comparison, browser driver and outputs. Chrome 159 exercised the actual
  hub before and after merge, including literal markup and an empty case.
  The corrected full JSON route has zero occurrences of both markers.
  The factory reads its own records for the rule. The retained final
  `verify-v1-check.log` reports 198 library, 12 CLI, 239 cycle and 18
  machine tests passed, none failed or ignored.

All independent reruns in the ticket worktree exited 0.

- `cargo test --locked --offline --lib outside_` — 9 passed.
- `cargo test --locked --offline --test cycle merging_stand_in_asks_a_person_first -- --exact` — 1 passed, including v1.
- `cargo test --locked --offline --lib limits::tests::what_is_no_usage_limit_is_no_stop -- --exact` — 1 passed. The earlier `verify-check.log` failure did not recur. Its cause is unknown and that module is unchanged.
- `cargo run -- specs preview sdlc-factory` — `Validation: ok`.

I used the covering full gate and Verify logs for the rest of the suite.
Future agent compliance and a hosted pull request remain outside this test.
