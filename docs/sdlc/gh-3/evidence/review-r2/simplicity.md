# Simplicity axis: gh-3 review rerun

Reviewed every new product/test hunk for extra layers, one-caller abstractions,
wide-lived state, unused branches/debug output, unnecessary config, redundant
tests and opportunities to delete rather than add. Read the prior axis report
for unchanged runtime/registry/parity machinery; no new minor on unchanged code.

The BigInt cases are confined to the existing Python-value adapter. They are
needed to preserve AC11's values and to keep its existing consumers working.
The writer retains one shared function for config/state, adding only exclusive
private creation and close/cleanup ordering. The stricter pause assertion and
three focused CLI regressions add no framework, dependency, module or config.
No unnecessary new abstraction or runtime state was found.

The fix-size figures in build.md's attempt 4 match git:

```
git diff --shortstat main...84b46e3 -- . ':!docs'
29 files changed, 2720 insertions(+), 2 deletions(-)
git diff --shortstat main...7c50718 -- . ':!docs'
29 files changed, 2768 insertions(+), 2 deletions(-)
git diff --numstat 84b46e3..7c50718 -- src tests/node
15  3  src/config.js
8   3  src/pyjson.js
32  1  tests/node/cli-state.test.js
```

Net growth is 17 runtime and 31 test lines. It repairs r1/r3/r8/r9 and also
cleans r13 through the required writer cleanup. No product growth beyond those
findings is supported. Historical size-reporting gaps were already reviewed;
new evidence growth is kept separate from product growth.

Existing r11 remains a minor at tests/node/cli-ledger.test.js:24: the empty-ledger
assertion runs the identical CLI twice, with the second result contributing to
the expected object. Fix: one call and independent code/stdout/stderr literals.
The file is unchanged in this round.

Simplicity result: no blocker or major; existing minor r11 retained.
