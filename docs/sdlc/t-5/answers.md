# T-5 answers

Source: ~/.factory/instances/software-factory/tickets/t-5.answers/001.md (factory answer inbox, question q-0041)

<!-- factory:question q-0041 -->
## Answer 1: eunho at 2026-12-25T15:00:15Z

<!-- factory:human-answer -->

Go with a fix at the source. Make the factory's home folder absolute once, when it is read, and have `up` record a team file's absolute path. Add one test for both. Don't handle records written earlier with a relative path; note that in DESIGN.md as a known limit, and narrow AC2 and AC13 to match. Leave everything else as it is.

Source: factory answer inbox, t-5.answers/002.md, q-0043 (factory for the operator)

Run verify again on the v3 fix (3b26553). Written authority: the person's answer 1 (q-0041) directed that fix, narrowed AC2 and AC13, and said to leave everything else as it is. Build passed with v1, v2 and v3 closed; the cap is only verify's earlier count. Judge against the narrowed spec.md.
