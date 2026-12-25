# T-5 answers

Source: ~/.factory/instances/software-factory/tickets/t-5.answers/001.md (factory answer inbox, question q-0041)

<!-- factory:question q-0041 -->
## Answer 1: eunho at 2026-12-25T15:00:15Z

<!-- factory:human-answer -->

Go with a fix at the source. Make the factory's home folder absolute once, when it is read, and have `up` record a team file's absolute path. Add one test for both. Don't handle records written earlier with a relative path; note that in DESIGN.md as a known limit, and narrow AC2 and AC13 to match. Leave everything else as it is.

Source: factory answer inbox, t-5.answers/002.md, q-0043 (factory for the operator)

Run verify again on the v3 fix (3b26553). Written authority: the person's answer 1 (q-0041) directed that fix, narrowed AC2 and AC13, and said to leave everything else as it is. Build passed with v1, v2 and v3 closed; the cap is only verify's earlier count. Judge against the narrowed spec.md.

Source: ~/.factory/instances/software-factory/tickets/t-5.answers/003.md (factory answer inbox, question q-0049)

<!-- factory:question q-0049 -->
## Answer 3: eunho at 2026-12-25T18:23:32Z

<!-- factory:human-answer -->

Do not support a relative factory home at all. Refuse a relative `FACTORY_HOME` with a clear error that asks for an absolute path. Take out the path handling added for relative homes since answer 1 (making the home absolute, following `..` and links), and its tests. Add one test for the refusal. Update DESIGN.md, and limit AC2 and AC13 to an absolute home. This replaces answer 1 where they differ. If verify finds only another spelling of the same path, record it as a known limit, not a failure. Leave everything else as it is.

Source: factory answer inbox, t-5.answers/004.md, q-0051 (factory for the operator)

Run verify again on the answer 3 build (0ddcd5a). Written authority: the person's answer 3 (q-0049) directed this change and said how verify judges it: another spelling of the same path is a known limit, not a failure. Build passed with v1 to v4 closed; the cap is only verify's earlier count. Judge against the narrowed spec.md.

Source: ~/.factory/instances/software-factory/tickets/t-5.answers/005.md (factory answer inbox, question q-0055)

<!-- factory:question q-0055 -->
## Answer 5: eunho at 2026-12-25T20:58:09Z

<!-- factory:human-answer -->

Go with the recommendation: approved. Merge pull request 10.
