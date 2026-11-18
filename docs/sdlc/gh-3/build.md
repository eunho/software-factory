# Build: gh-3 (attempt 1)

## Slices
| Slice | Commit | Check | Result |
|---|---|---|---|
| S1 | b4d3743 | `bash scripts/test.sh` | node: 1 passed, fail 0; Python suite skipped line; exit 0 |
| S2 | 2206657 | `bash scripts/test.sh`; `same steps ...` loops | node 33 passed, fail 0; every `same:` line identical to the Python CLI |
| S3 | 6bef380 | `node --test tests/node/config.test.js`; `same steps` on a broken split; Python/Node message diff | node 38 passed; diff empty; same: steps |
| S4 | f5d8623 | `node --test tests/node/ledger.test.js tests/node/cli-ledger.test.js`; `same ledger` loops, TZ=Asia/Seoul | node 55 passed; every `same:` identical, stderr warning identical |
| S5 | 94e5d3d | `node --test tests/node/ledger-append.test.js`; Node append then Python read prints True; refused case | node 63 passed (mixed Node+Python writers skipped on Windows: no fcntl; verify runs it in WSL) |
| S6 | 6dc8c0e | `node --test tests/node/events.test.js`; 9 event kinds emitted by Python and Node, `at` stripped, diffed | node 80 passed; diff empty (EVENTS-SAME) |
| S7 | 8227690 | `node --test tests/node/cli-events.test.js`; `same events` forms on a 216 KB file ending in a Python CRLF line; `events -n 100 \| head -1` with pipefail | node 86 passed; every `same:`; exit 0, stderr 0 bytes |
| S8 | 429128c | `node --test tests/node/cli-state.test.js`; `same_from` pause/resume/project add rows; Python is_paused() after Node pause | node 102 passed; every `same:`, config.json equal (True), is_paused True |
