# T-34 independent verification

Candidate `16f451d1636db82590b7d6ad7a7329f8357c02d8` against `5fc9d07`.
Compared with the previous Verify candidate (`git diff f4b3cb2 16f451d -- . ':(exclude)docs/sdlc/t-34'`),
only `src/proof.rs`, the cycle regression and DESIGN changed. I checked the
new receipt rule and retained the previous readings of unchanged skills and
roles. I reran the CLI, browser, real status and repository checks.
The packet reports a green gate. The checks below are independent. No answer was pending.
Risk **high** because this determines when a person must approve a merge and how evidence from private data is handled.

## Proofs

Paths are relative to `evidence/`. W = `verify-words.log`, T = `verify-r1-check.log`, H = `verify-r1-history.log`. P (page), F (flow), R (route and projection) are in `verify-r1.log` along with the recovery probe (I).

| ID | Verdict | How | Evidence and observation |
| --- | --- | --- | --- |
| AC1 | pass | real | W. Define requires names, criteria, safe trials or why impossible, None and the template section. |
| AC2 | pass | real-data | H, T. Actual Define list retained exactly. Last accepted Define replaces it, other phases cannot. |
| AC3 | pass | real | W. Verify steps 2–4 and artifact require looking beyond the list, real trials first and versions or sample counts. |
| AC4 | pass | real | W. Step 3 forbids writes outside setup, billing, quota use, messages and exceptions. |
| AC5 | pass | real | W. Step 5 includes suite substitutes and grades differences by effect. |
| AC6 | pass | real | W. Step 3 restricts output to counts, versions and field or record names across all evidence surfaces. |
| AC7 | pass | real-data | W, H, R. Weakest proof, reason and retention rules. The API read all 23 entries from the first Verify checkpoint, also tested in reverse order. |
| AC8 | pass | real | W. Both judges allow justified substitutes. A missing proof remains a finding. |
| AC9 | pass | real | T. outside_list tests exercise named, empty, absent and malformed lists, unknown methods, missing and additional keys. |
| AC10 | pass | real | I, T, F. Review weakens only its preceding Verify. Reverification replaces both. Plan, Build and Ship changes do not strengthen proof. |
| AC11 | pass | real | I, P, F, T. Sole stand-in case returns 3 under automatic merging, approval permits the push. Cases and approval retention tested in Rust. |
| AC12 | pass | real | P, T. Empty dependencies and absent record allow merge and closure without a question. |
| AC13 | pass | real | P, T. Chrome checks exact reason, missing reason and grouped missing methods as text. Rust checks absent-list wording. |
| AC14 | pass | real | P, T. Chrome checks after Verify and after closure, including empty display. Cycle tests cover legacy closure. |
| AC15 | pass | real | I, W, T, F. Both output formats before and after approval, snapshot after merge and Ship instructions for the PR. |
| AC16 | pass | real | R, F, T. Complete JSON and text routes, queue, board, work, events and merge brief exclude the detail. The ticket API retains it. |
| AC17 | pass | real | W. Review step 4 checks omissions, evidence, comparisons, cost, downgrades, major findings and privacy blockers. |
| AC18 | pass | real | W, P. Compared seven bundled texts, read roles, README and DESIGN including retention, visibility and limits. Chrome checked Projects. |
| AC19 | pass | real | T, F. Contract example parsed by Rust. The regression now checks the complete route and both API fields. Formatter, Clippy, preview and full suite passed. |
| S1 | pass | real | T, P. Existing approval, choice, merge and closure tests kept their assertions. |
| S2 | pass | real | T, P. Same phases and proof requirements through closure. |
| S3 | pass | real-data | H, T. Historical routes, both added forms and earlier verdict and merge records. |
| S4 | pass | real | P, T. The case works with no service configured. The product diff reads local verdicts, git and list records only. |

## Method and limits

Used the candidate's Verify skill. Compared its contract and roles with what the binary serves. Tests used real Git 2.54.0, Node 26.14.0 and headless Chrome 159.0.8154.112 with isolated profiles, hubs, repositories, remotes and homes. No live project choice, approval, merge, external message, model request for testing or PR was made. Skill obligations are checked by reading as specified. Future agent compliance and a hosted PR are outside this proof.

## r1 · major · closed after independent replay

AC10, AC11, AC13–AC15 and AC19. I used the local CLI helpers from
`page.mjs` with automatic merging, a single downgraded criterion, and
one dispatcher tick at a time. The first advance in the control recorded Review
and routed to Ship. With truncated JSON or a missing Verify receipt, that advance
routed to Verify and left no Review receipt. Restoring the exact original bytes
and ticking again on unchanged Review linked its receipt to the original Verify
commit. In all three runs the text and JSON checks named the same downgrade,
a person was required, merge returned 3, and the isolated bare main ref stayed
unchanged. The probe asserts each result in `verify-r1.py`. T additionally
tests an unreadable directory, a prior Review and a later Verify.

## v1 · major · closed after independent replay

AC16 and AC19. The first run's `verify-flow.log` and `verify-route.log` retain the
failure. With Define and Verify data carried through blocked Ship, the full JSON
route previously included two criterion markers and one reason marker. Both counts
are now zero in both reproductions. The merge question still names all four lines,
and the route still explains the case in fixed words. The amended Rust test
`merging_stand_in_asks_a_person_first` checks the whole response, including
the embedded status, and checks the ticket API against the submitted fields.

I also compared the complete parsed response against the base after removing
exactly the two fields from its status. The API status had to equal the unfiltered
base status. This passed on the pushed running status from `76db1a3` and 49 pairs
of field values including null, scalars, arrays, empty objects and real fields.
An unrelated extension survived. No open findings.

## Reproduction

Run from the ticket worktree. D is a fresh temporary directory. Unset FACTORY_RUN,
FACTORY_INSTANCE and FACTORY_SEAT. Set FACTORY_HOME, FACTORY_AGENTS_SKILLS_DIR
and FACTORY_CLAUDE_SKILLS_DIR to separate directories under D. CHROME denotes the
default executable in `page.mjs`. Build the base as follows.

```sh
mkdir "$D/base"
git archive 5fc9d07 | tar -x -C "$D/base"
(cd "$D/base" && cargo build --locked --offline)
```

I runs the isolated CLI recovery checks. F runs `page.mjs` with field carry-forward and an in-place Review downgrade.
R also checks the real record at `ad514bb` in its original and reversed key order.
That checkpoint is a running status. No live Verify verdict was fabricated.
The positive fixtures match the agent format of string arrays and objects with
string methods. The format has no version field. No historical stand-in reason
sample was available. Invented reasons exercise the real display and decision
code, and deliberately malformed fields exercise fallback. The original cycle
fixture replaced fields later in the flow. F checks persistence through Ship.

H replayed 656 distinct status files from 21 tickets. All 656 matched in each
comparison after accounting for the two omitted fields, on their branches,
as plain files and with valid and malformed variants. Eighteen had a list and
twelve had proof records. The actual Define list retained all 23 criteria.

T passed 198 library, 12 CLI, 240 cycle and 18 machine tests with zero
failures or ignored tests. All five stand-in cycles passed. Route to Review.
