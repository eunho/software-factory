# T-8 answers

Source: factory answer inbox, t-8.answers/001.md (question q-0067).

## Answer 1: eunho at 2026-12-25T23:21:51Z


One more build round. Fix r1 and r3 as review.md describes. For r2, do not support jump hosts: before connecting, ask `ssh -G` for the destination's settings, and refuse one that uses ProxyJump with a clear message. Do not try to control the jump's settings. Record a custom ProxyCommand as a known limit in DESIGN.md. This also covers the verify and review that follow.

Source: factory answer inbox, t-8.answers/002.md

<!-- factory:question q-0069 -->
## Answer 2: The factory, for the operator at 2026-12-25T23:27:59Z

<!-- factory:answered -->

Run verify again on the build (3b10118), then review as usual. Written authority: the person's answer 1 (q-0067) directed this round and said it also covers the verify and review that follow. Build passed with v1 to v3 and r1 to r3 closed; the cap is only verify's earlier count. Judge r2 as answer 1 says: ProxyJump is refused, and a custom ProxyCommand is a known limit.

Source: factory answer inbox, t-8.answers/003.md

<!-- factory:question q-0070 -->
## Answer 3: The factory, for the operator at 2026-12-25T23:28:37Z

<!-- factory:answered -->

Restore the four files outside this ticket to their origin/main content and push: docs/sdlc/t-1/answers.md, docs/sdlc/t-1/evidence/ac1.log, docs/sdlc/t-1/evidence/detection.log, docs/sdlc/t-1/status.json. Use 'git checkout origin/main -- <those paths>' and commit that; do not re-add or renormalize them, since the scrub clean filter rewrites them (commit 786f146 picked that up). Stage later commits by explicit docs/sdlc/t-8, src, tests and docs paths, never git add -A. Change nothing else. Written authority: no phase may change another ticket's artifact directory (src/proof.rs scope check).

Source: factory answer inbox, t-8.answers/004.md

<!-- factory:question q-0071 -->
## Answer 4: operator at 2026-12-26T05:12:51Z

<!-- factory:human-answer -->

The four T-1 files are settled: main now holds the same cleaned copies, and main is merged into this branch. Go on: verify the fixes for r1, r2 and r3, then review and ship as usual. The earlier answers still hold.

Source: factory answer inbox, t-8.answers/005.md

<!-- factory:question q-0078 -->
## Answer 5: eunho at 2026-12-26T05:57:58Z

<!-- factory:human-answer -->

One more build round, to simplify. Suggested commands are help for a usual setup. Put a tool's folder in the command only when its path is made of letters, digits, `/`, `.`, `_`, `-`, `+` or `@`; otherwise print the plain command. Take out the byte-by-byte path handling and its tests. Do not fix r4. Record both as known limits in DESIGN.md, narrow AC8 to match, and close r3 and r4 on that basis. Leave everything else as it is. A further finding that only affects suggested commands on an unusual setup is a known limit, not a failure. This also covers the verify and review that follow.

Source: factory answer inbox, t-8.answers/006.md

<!-- factory:question q-0080 -->
## Answer 6: The factory, for the operator at 2026-12-26T06:04:02Z

<!-- factory:answered -->

Run verify again on the build (17ac03a), then review as usual. Written authority: the person's answer 5 (q-0078) directed this round and said it also covers the verify and review that follow. Build passed with all findings closed; the cap is only verify's earlier count. Judge as answer 5 says: r3 and r4 are known limits, AC8 is narrowed, and a further finding that only affects suggested commands on an unusual setup is a known limit, not a failure.

Source: factory answer inbox, t-8.answers/007.md

<!-- factory:question q-0087 -->
## Answer 7: eunho at 2026-12-26T07:44:59Z

<!-- factory:human-answer -->

Go with the recommendation: approved. Merge pull request 12.
