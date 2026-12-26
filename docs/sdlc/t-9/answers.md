# Answers: T-9

## Answer 1: eunho at 2026-12-26T08:51:26Z

Source: factory answer inbox, `t-9.answers/001.md`, question q-0098 (human answer).

> One more build round, to simplify. Remove the recovery after a failed fast-forward: no record of file contents, no putting back the index or files, and no deleting. Let `git merge --ff-only` do its work; when it fails, leave everything as git left it, and let triage run with the note that names the commit to read. Keep the checks made before the merge. Remove the tests for the recovery, record in DESIGN.md that a failed update can leave files that a person must tidy, and narrow AC3 and AC4 to match. Close v1, v3 and v4 on that basis. Leave everything else as it is. This also covers the verify and review that follow.

## Answer 2 (factory for the operator, 2026-12-26T08:55:26Z)

Source: factory answer inbox, `t-9.answers/002.md`, question q-0100.

> Run verify again on the build (a6f7a0c), then review as usual. Written authority: the person's answer 1 (q-0098) directed this round and said it also covers the verify and review that follow. Build passed with v1 to v4 closed; the cap is only verify's earlier count. Judge against spec.md as narrowed by answer 1: no recovery after a failed fast-forward, and files a failed update leaves behind are a documented limit.

## Answer 3: eunho at 2026-12-26T10:43:42Z

Source: factory answer inbox, `t-9.answers/003.md`, question q-0107 (human answer).

> Go with the recommendation: approved. Merge pull request 13.
