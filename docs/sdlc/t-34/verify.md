# T-34 independent verification

Candidate `8665b811ef4bd186e79c986674f935b94473cf6a` against `5fc9d07`.
The packet reports a green gate. The checks below are independent. No answer was pending.
Risk **high** because this determines when a person must approve a merge and how evidence from private data is handled.

## Proofs

Paths are relative to `evidence/`. W = `verify-words.log`, C = `verify-check.log`, T = `verify-recheck.log`, P = `verify-page.log`, F = `verify-flow.log`, H = `verify-history.log`, R = `verify-route.log`.

| ID | Verdict | How | Evidence and observation |
| --- | --- | --- | --- |
| AC1 | pass | real | W. Define requires names, criteria, safe trials or why impossible, None and the template section. |
| AC2 | pass | real-data | H, T. Actual Define list retained exactly. Last accepted Define replaces it, other phases cannot. |
| AC3 | pass | real | W. Verify steps 2–4 and artifact require looking beyond the list, real trials first and versions or sample counts. |
| AC4 | pass | real | W. Step 3 forbids writes outside setup, billing, quota use, messages and exceptions. |
| AC5 | pass | real | W. Step 5 includes suite substitutes and grades differences by effect. |
| AC6 | pass | real | W. Step 3 restricts output to counts, versions and field or record names across all evidence surfaces. |
| AC7 | pass | real-data | W, H, R. Weakest proof, reason and retention rules. The API read all 23 entries from this run, also tested in reverse order. |
| AC8 | pass | real | W. Both judges allow justified substitutes. A missing proof remains a finding. |
| AC9 | pass | real | T. outside_list tests exercise named, empty, absent and malformed lists, unknown methods, missing and additional keys. |
| AC10 | pass | real | T, F. Review weakens only its preceding Verify. Reverification replaces both. Plan, Build and Ship changes do not strengthen proof. |
| AC11 | pass | real | P, F, T. Sole stand-in case returns 3 under automatic merging, approval permits the push. Cases and approval retention tested in Rust. |
| AC12 | pass | real | P, T. Empty dependencies and absent record allow merge and closure without a question. |
| AC13 | pass | real | P, T. Chrome checks exact reason, missing reason and grouped missing methods as text. Rust checks absent-list wording. |
| AC14 | pass | real | P, T. Chrome checks after Verify and after closure, including empty display. Cycle tests cover legacy closure. |
| AC15 | pass | real | W, T, F. Both output formats before and after approval, snapshot after merge and Ship instructions for the PR. |
| AC16 | fail | real | R, F. See v1. |
| AC17 | pass | real | W. Review step 4 checks omissions, evidence, comparisons, cost, downgrades, major findings and privacy blockers. |
| AC18 | pass | real | W, P. Compared seven bundled texts, read roles, README and DESIGN including retention, visibility and limits. Chrome checked Projects. |
| AC19 | fail | real | C, T, F. Contract example parsed by Rust. Coverage gap for the complete route response in v1. |
| S1 | pass | real | T, P. Existing approval, choice, merge and closure tests kept their assertions. |
| S2 | pass | real | T, P. Same phases and proof requirements through closure. |
| S3 | pass | real-data | H, T. Historical routes, both added forms and earlier verdict and merge records. |
| S4 | pass | real | P, T. The case works with no service configured. The product diff reads local verdicts, git and list records only. |

## Method and limits

Used the candidate's Verify skill. Compared its contract and roles with what the binary serves. Tests used real Git 2.54.0, Node 26.14.0 and headless Chrome 159.0.8154.112 with isolated profiles, hubs, repositories, remotes and homes. No live project choice, approval, merge, external message, model request for testing or PR was made. Skill obligations are checked by reading as specified. Future agent compliance and a hosted PR are outside this proof.

## v1 · major · open · JSON route returns criterion IDs and proof reasons

AC16 and AC19. See F and R. With the ordinary field carry-forward required by the contract, let Ship block after exit 3. While the merge question is open, run `factory --json route T-1` in the isolated project. The route label, reason, plain text, queue and board contain zero matches for the test markers. The full JSON has the criterion twice and the reason once. The isolated file probe independently confirms that the entire proof object is returned unchanged.

`src/cli.rs:1030–1042` serializes the raw status alongside the route. This puts agent-written detail into normal machine-readable route output, outside the surfaces allowed by AC16. No private sample was disclosed. The existing `tests/cycle.rs:8549` checks only the label and its Ship fixture replaces the record. A consumer retaining route output would retain the reason as well. Filter both fields from the route command's status projection, preserving the stored status and ticket API. Test the whole response with both fields carried through Ship. Keep the history check comparing route behavior and verify field retention through an allowed surface.

## Reproduction

Run from the ticket worktree. D represents a new temporary directory. Unset FACTORY_RUN, FACTORY_INSTANCE and FACTORY_SEAT for the probes. Set FACTORY_HOME, FACTORY_AGENTS_SKILLS_DIR and FACTORY_CLAUDE_SKILLS_DIR to separate directories under D. The logs record commands and output with temporary paths normalized. For the base binary use the following commands.

```sh
mkdir "$D/base"
git archive 5fc9d07 | tar -x -C "$D/base"
(cd "$D/base" && cargo build --locked --offline)
```

F extends P in a temporary file. It carries Define and Verify fields through the later phases and applies Review's downgrade in place. The first probe looked for the case in the reason code. The corrected probe checks the label and prints counts for both. R uses the unchanged proof object in local verification checkpoint `ad514bb` as input to the verdict reader. The checkpoint is a running status, not an accepted pass in the live factory.

H replayed 636 distinct status files from 21 tickets against two local builds, both as committed and as plain files, plus valid and malformed variants. All four comparisons matched for every sample. Seven files had a list and one had a proof record. Compared with the real samples, the positive Rust and Chrome fixtures use the same JSON objects, lists of strings, and string-valued how fields. There is no version field for this format. Reversing key order made no difference. Deliberately malformed inputs exercise fallback. No historical reason sample existed. The suite substitutes later phases' fields, while the contract requires them to persist. F reproduced that difference in behavior without using a live service. The dependency names and reasons in these local cases are test inputs to the real decision and display code. No outside service is needed to exercise that rule.

C includes formatter, Clippy, build, preview and the initial suite failure. The unmodified usage-limit test at `src/limits.rs:1197` unexpectedly detected a stop in the text case. The exact test passed immediately in isolation. Cause undetermined.
The full locked rerun passed 198 library, 12 CLI, 239 cycle and 18 machine tests with zero failures or ignored tests. This includes all four stand-in cycles. The independent carry-forward probe still reproduced v1. Return to Build.
