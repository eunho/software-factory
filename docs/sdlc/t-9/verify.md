# T-9 independent verification

**Fail. Return to Build.** Candidate `ee5c3b0af3f67f116733059c2bf18f77a952a5fa`, run `q-0093-r1`. The claim changed only ticket status.

## Findings

- **v1 · major · open — Failed branch update leaves incoming changes staged.** In [merged.log](evidence/merged.log), case `lock`, the local base ref lock exists before claim. The fast-forward in `src/checkout.rs:196–211` updates both the index and working file from `old` to `new` before Git fails to update main. HEAD remains at d24ff8d. Triage starts with a note, but the next commit could include the incoming changes and later updates see a dirty checkout. This needs neither a slow filter nor a timeout. Reject a held ref lock before mutation and protect against late failures. Add a regression comparing HEAD, branch, index and files. Avoid a destructive reset.
- **v2 · major · open — Inherited SSH command permits interactive prompts.** At `src/branch.rs:126–128` the batch setting applies only when GIT_SSH_COMMAND is absent. The SSH recording in [merged.log](evidence/merged.log) shows what Git invoked with an identity option. [ac9.log](evidence/ac9.log) checks the corresponding OpenSSH defaults. With a controlling terminal, SSH can ask for host confirmation or a passphrase through the terminal despite disabled askpass and null stdin. A timeout still allows waiting for input. Enforce noninteractive transport for updates or decline unsafe overrides with a note. Cover an inherited command in a regression. The transport was a recorder, with no live login or real prompt attempted.

## Proof plan and results

Run the CLI suite against bare repositories and a private tmux dispatcher. Independently exercise claim with two clones, compare checkout contents and packet output, measure a stalled fetch, and inspect the design text. All logs below are under `docs/sdlc/t-9/evidence/`. Each starts with its command. [probe.py](evidence/probe.py) runs the built binary and prints HEAD, branch, indexed content and working content in that order. Probe exit zero means the claim ran. Verdicts compare actual values.

| Criterion | Verdict | Evidence and observation |
| --- | --- | --- |
| AC1 | Pass | merged.log, merged before add, target HEAD and new file, no warning |
| AC2 | Pass | ac13.log, checkout tests for post-queue merge, dispatch, retry, reply, approval and claim. Define stayed behind |
| AC3 | Fail | merged.log, lock changed files without advancing the branch (v1) |
| AC4 | Fail | ac13.log, a–e and index lock passed. merged.log adds operation markers and the failing ref lock in f (v1) |
| AC5 | Pass | ac13.log, checkout_keeps_untracked_files_it_does_not_overwrite checks contents and target |
| AC6 | Pass | ac13.log, checkout_without_an_origin_or_git_is_left_alone_without_a_note |
| AC7 | Pass | ac13.log, left_alone assertions check readable object, reason, ref and absence of title and errors. merged.log shows actual notes |
| AC8 | Pass | ac13.log, unreachable with and without cached ref. ac8.log, unpinned ticket with unresolved base. hang.log, stale ref |
| AC9 | Fail | hang.log, 75 s sleep bounded to 20.38 s. ac13.log, hook suppressed. merged.log and ac9.log, prompt policy fails (v2) |
| AC10 | Pass | merged.log, dirty at target and ahead. ac13.log, other branch and current |
| AC11 | Pass | ac13.log, checkout_note_lasts_only_while_the_checkout_is_behind and dispatcher retry |
| AC12 | Pass | ac13.log, dispatcher prompt, claim packet path, ticket reference and unchanged ticket bytes across retries. Reply and approval use the same claim path |
| AC13 | Pass | ac13.log, cargo test including tests/cycle.rs checkout cases. The suite uses MERGE_HEAD for the operation category. Additional markers in merged.log |
| AC14 | Pass | ac14.log, timing, conditions, note, bound and main checkout wording. The stated failure guarantee exceeds observed behavior (v1) |
