# T-20 independent review

**Fail.** Return to Build for r1 and r2, then repeat Verify and Review. Both
major findings affect ordinary use. The two minor findings are known limits.

## Coverage

Reviewed the full change from `origin/main` at
`979e77388a87b084df16f4a14e604d2e780f6416` to the routed head
`1079efd47effdb603bbcee4c1136dd0b4c88f8c4`, including the spec, plan,
decisions, build and verification evidence. Verify run `q-0214-r1` passed at
that head. The live lint and test receipt matched
[evidence/r2-receipt.log](evidence/r2-receipt.log) for
`db2e9ca968a86f2c80a583c6bba8e328eb55f95e` under that main policy.
`git diff --exit-code db2e9ca 78cbb1d -- . ':(exclude)docs/sdlc/t-20'`
returned 0. The gate, Verify and this review claim cover the same code.

| Axis | Result | Evidence |
| --- | --- | --- |
| Correctness | Fail | r2 lets advice for a replaced decision reach Define. The queue lock orders writes against closure, but the old question can still be open during a failed refresh. See also r3 and r4. |
| Scope | Pass | Changes follow the seven planned slices. The artifact page shares the fix for local directory lookup. No new dependencies, gate changes, protected paths or other ticket edits. |
| Security | Fail | r1 exposes offline tests to host sign-in tools. The command checks the instance's lead, the APIs retain the page key boundary, the page inserts text nodes, and the marker checks cover the event and queue surfaces. |
| Tests | Fail | Both new hub fixtures need isolation (r1). The new public API, CLI and browser assertions are useful. No weakened assertions found. They miss the failed refresh in r2 and the edge cases in r3 and r4. |
| Simplicity | Pass | Shared question reasons, basis comparison, card data and the page's `questionCard` keep both views aligned. Both fixtures can reuse existing quiet shells. |

## Findings

### r1 — Major — Offline hub tests can run host sign-in commands

**Open.** `tests/cycle.rs:6867-6873` starts `serve` without the quiet shell
provided at `tests/cycle.rs:4707-4725`. The temporary home and fake GitHub
command at `tests/cycle.rs:187-206` do not isolate the machine check.
`docs/sdlc/t-20/evidence/page.mjs:328,346` also passes the host PATH and
omits the shell for `usedUpTries()`. Even when paused with no other machines,
the hub checks this computer (`src/hub.rs:528-534`,
`src/machines.rs:1220-1234,1115-1120`). The login shell looks up tool names,
adds installation directories and runs sign-in checks
(`src/machines.rs:558-617`). This lets routine tests invoke installed clients
that may consult credentials or contact services.

**Reproduction.** In a disposable environment, point `SHELL` at a script that
runs the probe with `/bin/sh -c "$2"` and puts recording stand-ins for the
three clients first on PATH. Each stand-in logs only its name and arguments,
prints its first two arguments on `--help` and exits 0. For the browser run,
put a wrapper for `sh -s` on PATH to select that shell when the fixture leaves
the system default in effect. Pass through a fixture's own quiet shell.

- `cargo test --locked --test cycle card_text_of_agents_is_on_the_card_alone -- --exact` passed 1 test.
- `PART=new node docs/sdlc/t-20/evidence/page.mjs src/web target/debug/factory` passed 10 checks.
- Both recorded the following calls. The same browser instrumentation with `PART=kept` passed 48 checks and recorded zero calls.

```text
claude auth status --help
claude auth status
codex login status --help
codex login status
gh auth status --help
gh auth status
```

Set `SHELL` to `quiet_shell(&cycle.root)` for the Rust hub and reuse the quiet
program at `docs/sdlc/t-20/evidence/page.mjs:142-146` for the second hub.
Keep the existing assertions and check that the recording clients stay idle.

### r2 — Major — The lead can leave actionable advice for a superseded question

**Open.** AC8 requires refusal once the branch asks something else.
`src/questions.rs:430-436` discards the result of advancing the ticket,
including the waiting result at `src/sdlc.rs:1711-1739`. Under the lock,
`src/questions.rs:378-388` checks only that the id is still an open human
item. The card compares the basis for the step's questions but unconditionally
returns the lead's note alongside the latest summary
(`src/questions.rs:530-535,554-567`). The page can send that recommendation
even with an empty question list (`src/web/app.js:256-279`).

**Reproduction.** Use a paused disposable instance with lead and Define seats,
a local bare origin, base pinned to main and an in-progress T-1.

1. Push a blocked Define status with `next=human`, summary `current-A` and
   question `A?`. Run `factory advance T-1` and leave a lead recommendation
   of `prior A` on the resulting `q-0001`.
2. Change the summary to `current-B` and the question to `B?`. Push and
   confirm `origin/t-1` equals HEAD. Before the next tick, the ticket status
   already shows `B?`. Both question APIs show `q-0001`, `current-B`,
   `questions=[]` and recommendation `prior A`.
3. Take the disposable origin offline. Advance returns `waiting` with
   `the base branch could not be fetched`. As lead, run
   `factory queue leave q-0001 --note 'about A' --recommend 'use A'`.
   It exits 0, emits a second `question-left` event and both APIs now offer
   `use A` beside `current-B`.
4. Send the page's payload through `factory api --do answer` with project
   `demo`, ticket `T-1`, question `q-0001` and text
   `Go with the recommendation: use A`. It exits 0. Restore origin and run
   `factory advance T-1`. The result is `queued`, `q-0002`,
   `answer pending for blocked define`. The Define packet lists `001.md`
   with that answer. No card asks B.
5. In a fresh control run, restore origin before the second leave. The
   command exits 1 and names the replacement `q-0002`. B has no note.

A transient fetch failure can therefore send a decision about A into B's
step. For routed step questions, revalidate the basis before writing, handle
a failed refresh explicitly and refuse stale writes without an event. When
the local status already proves a mismatch, withhold the stale advice and
its buttons until reconciliation. Test both the pre-tick display and the
failed refresh. Preserve same-basis reuse, filed and factory questions and
the existing offline answer contract at `src/sdlc.rs:2966-2981`.

### r3 — Minor — A partial clone can fetch during a card read

**Open.** AC18. The explicit remote lookup in v1 is fixed. On a partial clone,
Git itself can fetch missing objects when reading status
(`src/questions.rs:573-577`, `src/dashboard.rs:177-184`,
`src/branch.rs:146-172,258-280`).

Use a local seed with `uploadpack.allowFilter=true` and
`uploadpack.allowAnySHA1InWant=true`. Clone with `--filter=blob:none` over
the file protocol, check out main and pin a ticket whose status blob exists
only on the ticket branch. With an open human item and a fresh clone per
endpoint, `GIT_TRACE` for both `factory api /api/questions` and
`factory api '/api/ticket?instance=demo&ticket=T-1'` showed
`git fetch origin --no-tags --no-write-fetch-head --recurse-submodules=no --filter=blob:none --stdin`
and `git upload-pack`. The blob went from missing to present in
`git rev-list --objects --all --missing=print`. With `GIT_NO_LAZY_FETCH=1`
each read kept the card, omitted the unavailable summary and left the blob
missing. Disable lazy fetch for display reads including config and tree
lookups, and add a partial-clone regression. Keep router fetches intact.

### r4 — Minor — File options can wait on a pipe or read an entire oversized file

**Open.** `src/cli.rs:1602-1610` calls `read_to_string` for both file options
before checking the caller or the 8,000-character limit
(`src/questions.rs:391-401,417-428`). In a disposable fixture, create a FIFO
with `mkfifo note-pipe` and no writer. As lead run
`factory queue leave <open-id> --note-file note-pipe`. It was still waiting
after two seconds when the probe stopped its child. This needs an unusual
input and showed no interactive prompt. Check for regular files before
opening, bound the read as in `src/questions.rs:278-293` and reject excess
text after normalizing line endings. Preserve Unicode character counting
and avoid truncating a recommendation.

## Checks and remaining risk

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
  and `cargo run -- specs preview sdlc-factory` succeeded.
- Fresh `cargo test` passed all 303 tests, including 135 cycle and 18 machine
  tests. Verify's earlier connection reset did not recur.
- `python3 docs/sdlc/t-20/evidence/verify-question-api.py target/debug/factory`
  and `sh docs/sdlc/t-20/evidence/r2-base.sh` passed for ordinary clones,
  including unpinned tickets and the alternate base. Keep v1 closed.
- Browser checks used headless Chrome. The routing and Git probes used local
  disposable remotes. Initial uninstrumented test runs used temporary homes
  and could have invoked installed clients. The recorders establish command
  invocation only. No live credential access or network activity by those
  clients was established.
