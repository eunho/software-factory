# T-34 independent review

**Pass with two open minor findings. Ship next.** The earlier approval failure
r1 is closed. Risk remains **high** because the change determines who may
merge and governs how agents handle potentially private samples.

Reviewed the pushed head `8fad644b1ccc8a0ed9cd148bc46dd85d319a01f0` against
`5fc9d07`. Verify judged Build's `16f451d1636db82590b7d6ad7a7329f8357c02d8`.
`git diff --exit-code 16f451d 8fad644 -- . ':(exclude)docs/sdlc/t-34'`
returned 0 with no output. Since the first review the only changes outside
the ticket are the receipt fix, its cycle test and DESIGN. No answer was pending.

## Findings

### r1 · major · closed — Recovery preserves Review's downgrade

The original reproduction and results are in `f09d2e2:docs/sdlc/t-34/review.md`.
Previously one read error left Review's pass on disk without the identity of
the Verify pass it followed. The automatic merge then ran without approval.

At `src/proof.rs:416–451` a new Review pass now needs the Verify commit.
A failed read withdraws the older Review and clearance. I reran
`python3 docs/sdlc/t-34/evidence/verify-r1.py` with the candidate binary.
The control routed to Ship. A truncated or missing Verify receipt routed to
Verify and left no Review receipt. Restoring the original receipt and ticking
on the unchanged Review head recovered the link in both runs. All three
printed `linked: true, lines: true, person: true, code: 3, unchanged: true`.
The cycle at `tests/cycle.rs:8645` also covers an earlier Review and a
genuinely later Verify. No live project settings, approval or base were used.

### v1 · major · closed — The JSON route omits both fields

`src/cli.rs:1032–1040` removes the fields from the route's copy.
`tests/cycle.rs:8506` checks the whole JSON route with both fields carried
through Ship and checks the ticket API against the original. In
`evidence/verify-r1.log` the original two criterion occurrences and one
reason occurrence are now zero, and all 49 pairs of field forms retained
the other status fields.

### r2 · minor · open — An unreadable list hides a known reason

AC11 and AC13–AC15. In an isolated local cycle using the helpers in
`evidence/verify-r1.py`, use automatic merge, low risk, a named AC1 dependency,
Verify real and Review stand-in with reason `review comparison`. Start Ship.
The ticket API and JSON ship-check both showed `AC1: review comparison`.
Replace the fixture's `merges/t-1/outside.json` with a lone opening brace,
leaving the verdicts intact. Both arrays became empty. Merge returned 3.
After blocking Ship for the merge, the question listed only `cannot-tell`.
Restoring the bytes and ticking again restored the reason on both cards.

`src/outside.rs:211–215` returns before combining the readable verdicts.
`src/merging.rs:637–641,907` then yields only the read error for the decision
and no lines for the ticket. An explicit stand-in counts under every list
form. Keep those known lines alongside the read error and test both together.
This takes a damaged local record and still requires approval.

### r3 · minor · open — The post-merge CLI promise excludes squash in practice

`docs/DESIGN.md:2217–2218` promises the lines after merge. In the same kind
of isolated cycle, approve the question and resume Ship. JSON ship-check
showed `person: false` and the AC1 reason. Use the local squash operation
from `tests/cycle.rs:7339` through the merge step. It returned `merged`.
While still holding Ship with the branch unchanged, the ticket API kept the
line but both forms of ship-check exited 1 with `main moved after … was cleared`.

`src/sdlc.rs:3163–3166` reaches the saved lines only when `prove` reports
a landing. Its existing ancestry check at `src/proof.rs:151–170,330–340`
does not recognize this squash. The new test at `tests/cycle.rs:8581–8592`
uses a merge commit. Qualify the post-merge documentation and test the
squash boundary. The required pre-merge and post-approval lines work, and
the normal Ship sequence goes directly to recording the squash result.

## Five axes

- **Correctness** passes with r2 and r3. Reviewed list validity, missing
  methods, review precedence, replacement, clean base sync, receipt recovery
  and saved merge cases. Neither minor changes who can merge.
- **Scope** passes. The implementation, tests, bundled instructions, four
  roles, README, design and ticket artifacts match the plan. No new
  dependency, phase, project policy or outside service.
- **Security and privacy** pass. The merge step checks the approved code,
  the queue brief uses fixed words, and the display uses bounded single-line
  labels and reasons. The browser app appends text nodes. The evidence
  reports sample counts and shapes. I found no secret or private sample content.
- **Tests** pass with the coverage gaps noted above. Existing merge assertions
  remain intact. The added tests exercise the public CLI, decisions, approval,
  refusal, replay, projection and closure as well as the JSON rule.
- **Simplicity** passes. One rule supplies the lines and the existing verdict
  and merge records keep their context. The new receipt check is local to
  recording a judgment.

## Proofs and limits

I compared the keys and methods in the Verify table to the pushed status,
the list to Define at `6a22982` and the record to `ad514bb`. All 23 matched,
20 real and three real-data. No missing dependency or unsupported method
was found. I left the proofs unchanged.

- AC1, AC3–AC6, AC8, AC17–AC18. Read the seven changed skills, four roles,
  project setting, README and DESIGN alongside `evidence/verify-words.log`.
  They cover safe trials, comparisons, downgrade duties and PR disclosure.
- AC2, AC7, S3. Read the replay scripts and `evidence/verify-r1-history.log`.
  All 656 historical statuses across 21 tickets matched in each comparison.
  The real record was read in both key orders. The positive fixtures use
  matching list and method shapes. No earlier real stand-in reason was available.
- AC9–AC16, AC19, S1–S2, S4. Checked the rule, CLI and browser drivers against
  `evidence/verify-r1.log` and `evidence/verify-r1-check.log`. Chrome 159
  exercised the actual hub, including markup displayed literally and a case
  with no warning. The product reads local records and Git for this decision.
  I used Verify's browser and history results. Future agent compliance and
  a hosted pull request remain outside the proof.

## Independent checks

- `cargo test` exited 0. All 468 passed, with zero ignored (198 library,
  12 CLI, 240 cycle and 18 machine tests). All five stand-in cycles passed.
  The unrelated limits failure in the earliest Verify log did not recur.
- `cargo run -- specs preview sdlc-factory` exited 0 with `Validation: ok`.
- The recovery replay and both additional checks used temporary homes,
  repositories and bare remotes. I repeated r2 and r3 in separate fixtures
  to confirm that the squash result did not depend on the list read error.
