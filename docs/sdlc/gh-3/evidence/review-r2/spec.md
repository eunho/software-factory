# Spec axis: gh-3 review rerun

Pinned base: 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6 (main and origin/main).
Pinned incoming head: 7c507188d5b97c0c99add93c5c2615dd881001aa.
Product head: 93ca941ca71214825413d9171694ff30430d6aa3.

Captured the full three-dot diff and commit list once in the worktree's git
directory (`review-gh3-t6s/full.diff`, `commits.txt`). The commit list is copied
beside this report. Full diff: reproducible from the pinned immutable refs.

```
git diff --stat main...7c50718 -- . ':!docs/sdlc'
33 files changed, 2932 insertions(+), 6 deletions(-)
git diff --stat 84b46e3..7c50718 -- . ':!docs/sdlc'
3 files changed, 55 insertions(+), 7 deletions(-)
git diff 93ca941..7c50718 -- . ':!docs/sdlc'
(empty)
```

Read spec, plan, build, verify, answers, decisions, DESIGN, AGENTS, CLAUDE and
ADRs 0001-0003. Reviewed the complete new product diff against the prior review;
the prior report covers the unchanged portions of the cumulative diff.

- r1 is resolved in 93ca941: loads retains unsafe JSON integers as BigInt,
  including nested values; dumps/pyRepr/truthy/toFloat accept the representation.
  This meets AC11: "Every other key of the file and of an existing app entry
  is kept." Verify's independent signed/boundary/81-digit Python readback and
  ledger/event consumers are recorded in evidence/r4/regressions-{win32,linux}.json.
- r2 remains a minor follow-up at src/out.js:27: ACP 932/949 has no new execution
  evidence or fix. It is unchanged by this round.
- r10 remains a minor follow-up at decisions.tsv:21: the old scratchpad pointer
  still does not resolve. No new decision replaces it.
- r3's stricter test and r8/r9's private writes/source-free errors stay inside
  the required repairs. The malformed JSON detail is explicitly excepted by AC2.
  No new feature, dependency, Python product change, or unapproved scope found.

Verify's headline SHA is 81cb56b, older than the incoming head. Its product SHA
is 93ca941, and the empty product diff above proves that recorded VERIFIED
criteria still cover the incoming product. Those behavioral probes were not
repeated for this axis. New decision evidence and builder replies resolve to
committed artifacts; r10 is the already reported exception.

Spec result: no open blocker or major; existing minors r2 and r10 retained.
