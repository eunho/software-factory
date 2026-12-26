# T-9 independent verification, attempt 3

**Fail. Return to Build for v4.** Run `q-0097-r1` tested `57fe373e4ed3031da205ac8135dbae1c9d11c3fe` in a fresh worktree. The claim changed only status. No answers were supplied.

## v4 · major · open — Recovery deletes an independently created untracked file

Run `python3 docs/sdlc/t-9/evidence/late.py raw control prefix` after building the debug CLI. [Transcript](evidence/third-late.log) and [fixture](evidence/late.py).

The incoming commit adds y and zz. A required smudge filter on y models a concurrent writer by creating zz only if absent, copying its bytes outside the checkout as a witness, then failing before Git reaches zz. Plain Git exits 128 and leaves zz untracked. Factory preserves the control content `local`. With `notes`, a prefix of `notes from upstream`, the witness confirms the write but zz disappears. Claim succeeds with the warning and a clean Git status. HEAD and the index remain old.

At `src/checkout.rs:411–415`, a byte prefix is enough to classify the file as a partial Git write. Recovery deletes it at line 365. The file had no indexed copy. This can lose local data even though the reproducer requires specific timing. Preserve files whose ownership is uncertain. Consider preparing writes in isolation and recording which paths the update actually created. Cover late untracked creation and independent tracked edits with prefix content alongside the existing different-content test.

## Prior findings

- v1 stays closed. Ref locks and late reflog failure preserve the original index and files.
- v2 stays closed. Under a pseudo-terminal the inherited SSH recorder reports tty=no, terminal=0 and ask=never. No live SSH service was used.
- v3 stays closed for the reported tracked-file failures. The required filter, unwritable destination and stopped write leave the original file and index intact. v4 concerns a separate untracked file created during recovery's observation window.

## Proof plan and results

Exercise the debug CLI against isolated local bare remotes and two clones, compare HEAD, branch, indexed and working content, then inspect the packet. Run the full Rust suite including private tmux dispatch. Compare the design diff with the spec. Commands and output are in [evidence](evidence/). Below, each short name denotes `third-<name>.log`.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | claims merged reaches the exact merge and new bytes without a note |
| AC2 | Pass | suite tests post-queue remote advance, claim, dispatch before harness, retry, reply, proposal approval and define exclusion |
| AC3 | Fail | late shows removal outside a successful fast-forward |
| AC4 | Fail | suite covers a–e and locks, claims covers operation markers and ignored directory. The failed update removes a late untracked file in late, violating f and untracked protection |
| AC5 | Pass | suite retains unrelated untracked bytes on success |
| AC6 | Pass | suite checks no origin and plain directory |
| AC7 | Pass | claims shows fixed reasons and full IDs. suite reads content by ID and excludes raw errors and title |
| AC8 | Pass | claims unresolved base, time stale ref, suite unreachable with and without cached ref |
| AC9 | Pass | time bounds 75 s stalls to 20.37 s fetch and 20.93 s write. claims SSH recorder and suite session, deadline and hook tests |
| AC10 | Pass | claims dirty at target, merged and ahead, suite other branch |
| AC11 | Pass | suite checks a single warning across retries and removal after recovery |
| AC12 | Pass | suite checks dispatcher prompt, packet path, ticket reference and unchanged ticket bytes |
| AC13 | Pass | suite runs cargo test including offline checkout fixtures |
| AC14 | Pass | design covers start, exclusions, note, bound and amended main checkout wording. The documented prefix rule causes v4 |
