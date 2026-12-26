# T-9 independent review, round 2

Reviewed 860936e...eb21f6c for q-0105-r1. Verify tested 9f80ae5. Running
`git diff --exit-code 9f80ae5 eb21f6c -- . ':(exclude)docs/sdlc/t-9'`
returned 0. Both recorded answers apply.

## Findings

**r1 · major · closed.** The update scope drops inherited repository selectors
before starting Git (src/branch.rs, REPOSITORY_ENV and git_run). I reran
`python3 docs/sdlc/t-9/evidence/fifth-isolation.py`. Control and GIT_DIR cases
exited 0. Both clones kept their HEAD, index entries and working bytes.
Untracked OLD survived, the note identified local commits, and git show read
new at the advertised commit. The previous failure is recorded in review.md
at commit ce746a2.

**r2 · minor · open.** A concurrent branch switch between the branch check
and merge can advance the newly selected branch. In evidence/fifth-switch.log
other advanced to 962c16b and main stayed at 48168f8. This requires a timed
switch and preserves history. Recheck branch and HEAD just before merging.

**v5 · minor · open.** In evidence/fifth-budget.log three unusually slow
local lookups and a stalled fetch left no time to name the cached commit.
Claim completed in 55.38 seconds. Read the cached ref without another origin
lookup.

**r3 · minor · open.** An unrelated claim can print a spurious packet path.
src/cli.rs:1508 calls src/checkout.rs:66–70 for every text claim. It reads
the entire body and treats a matching heading anywhere as a generated note.
In a disposable demo instance using evidence/recheck.py's seat setup, I
created an ordinary item without a ticket or phase using queue create with
--body-file body.md (absolute path). The body contained two lines, Example
and `## Checkout may be behind`, each newline terminated. Claim printed
`packet: <fixture>/body.md` despite no checkout update. This unusual content
changes only the displayed hint. Restrict detection to generated triage
packets and test that an unrelated body with the heading produces no hint.

## Review axes

- Correctness passes with r2 and v5. Claim and dispatch cover the intended
  starts. The checks precede Git's fast-forward. Answers 1 and 2 leave
  v1, v3 and v4 closed. A failed merge can require manual cleanup.
- Scope passes with r3. The shared git_root change bounds base resolution.
  No new dependency, policy, skill or gate change.
- Security passes. The two-clone check confirms r1. Hook suppression,
  terminal separation and the SSH stand-in support keeping v2 closed.
  Live credentials and other platforms were outside this offline review.
- Simplicity passes. Nested deadlines restore on drop and Git owns checkout
  writes. The CLI can avoid rereading unrelated bodies as described in r3.
- Tests pass. Fresh `cargo test --quiet` with FACTORY_ and GIT_ overrides
  removed exited 0 with 123 + 12 + 85 + 9 passed, zero failed or ignored.
  Tests compare actual bytes, refs, packet contents and the dispatch prompt.
  The failed-merge test follows the operator's narrowed AC3 and AC4.

**Pass to Ship.** No open major or blocker. Three minor findings remain.
