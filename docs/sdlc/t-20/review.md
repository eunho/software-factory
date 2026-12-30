# T-20 independent review

**Fail → Build.** Answer 6 defers product review until Build merges main.
Run `q-0305-r1` checked mergeability only. The five review axes and
confirmation of earlier fixes remain for the post-merge review.

## r5 · Blocker · Open · T-20 conflicts with main

The pushed T-20 head `911e06f` cannot merge cleanly with `f47765e`, which
merged T-18. The following command exited 1 and reported two content conflicts.

```sh
git merge-tree --write-tree --name-only 911e06f15b0828621bb7d18fef33ff8d9315b4ab f47765e57e1f5b55c4e5e564072ebeafe7e32bc2
```

```text
CONFLICT (content): Merge conflict in docs/DESIGN.md
CONFLICT (content): Merge conflict in src/runner.rs
```

Build should merge `origin/main` into `t-20`, resolve all conflicts, preserve
both branches' behavior and tests, and make no unrelated changes. Verify
and Review should then check the merge and the changes since the last
substantive review at `480d33e`, including closure of its findings. Rely on
earlier verdicts for unchanged work and apply the AGENTS.md severity rules.

This run made no product changes and ran no product tests. The prior Verify
pass covers the pre-merge code only. Earlier finding states carry forward.

---

## Previous review at `480d33e` (historical)

**Fail. Reopen r2 as major and return to Build, then Verify and Review.**
A recommendation about scope reached Define as the answer to a question
about export format. Both card APIs offered obsolete advice on a handoff
even though the new question was already on the branch. When refresh
failed, the lead could also add advice to that handoff. This violates
AC8 and Answer 1.

## Coverage

Run `q-0277-r1` took over `q-0274-r1` at
`4b712bc2cec565e855fca83f5b9f15282ef6c7bf`. The interrupted run left
only a claim. I repeated all five axes against main
`979e77388a87b084df16f4a14e604d2e780f6416`, including the ticket, answers,
decisions, spec, plan, build, verification, earlier review and branch diff.

Build `q-0262-r1` used Claude Code. Verify `q-0265-r1` and this review
used Codex. The factory recorded a lint and test pass under that main
policy at `317c6f57a8f0d60a8a3e31062fd4baeafe1d306f`. Verify started
there and recorded its pass at `3e8725b2262b12d8b705ea0dd44b111c4d5b8c72`.
Both checks below exited 0 with empty output at my claim `59e7c9a`.

```sh
git diff --exit-code 317c6f5 HEAD -- . ':(exclude)docs/sdlc/t-20'
git diff --exit-code 3e8725b HEAD -- . ':(exclude)docs/sdlc/t-20'
```

| Axis | Verdict | Evidence |
| --- | --- | --- |
| Correctness | Fail | r2. The queue lock serializes changes to an open item (`src/questions.rs:398-416`). A handoff can already be obsolete while still open. |
| Scope | Pass | The card, command, lead guidance, five skills, design and tests follow the plan. The additional hub response fix addresses the red gate at `a47596d`. The `src/hub.rs` patches at `aeda231` and `ee39b81` have the same stable patch ID. The machine test retains its assertions and adds read error diagnostics. No dependency, gate policy or answer authority change. |
| Security | Pass | The instance lead check (`src/questions.rs:460-467`), common API token check (`src/hub.rs:951-977,1118`), text nodes (`src/web/app.js:6-16,252-273`), marker isolation and quiet shell probes passed review. See r3 and r4 below. |
| Tests | Fail under r2 | `tests/cycle.rs:6444-6479` exercises the exact handoff but stops at card contents. The stale write and event checks at lines 6681-6705 never run on it. No weakened assertion found. |
| Simplicity | Fail under r2 | Both views share a card builder. One predicate conflates showing a step's words with checking whether the router would replace the item. |

## r2 · Major · Open again · The lead can leave actionable advice for a superseded question

Each case used a fresh disposable factory. Its Define seat claimed the
fixture item, pushed a blocked status asking `Which export format?` and
handed the item to a person with the note `Continue with this scope?`
(`skills/factory-queue/SKILL.md:58`). `/api/ticket` already returned the
format question in `status`. I compared its card with `/api/questions`.

| Case | What happened |
| --- | --- |
| Online control | The probe printed `accepted False events 0 changed False`. Routing replaced `q-0001` with `q-0002` asking about format, with no note. |
| Offline, no answer | `factory advance` returned `waiting`. The same probe printed `accepted True events 1 changed True`. Both cards offered `Keep this scope.` Reconnecting closed the handoff as `replaced: something else is asked now` and asked about format. |
| Offline, accept the offer | The page payload through `factory api --do answer` saved `Go with the recommendation: Keep this scope.` Reconnecting queued Define with `answer pending for blocked define`. The packet included `001.md`. The format question never got its own card. |
| Advice already present | I handed over a running phase, left advice online, then pushed the blocked result. Both cards still offered the original advice. With no second write, an offline submission again printed `delivered True`. |

The last two cases exercised the page's payload through the CLI, with a
disposable inbox. Accepting the recommendation resumed blocked work even
though the person had never been asked to choose a format.
No malformed status, edited queue or change to answer authority was needed.

**Cause.** The phase item has the router's source and a phase basis
(`src/sdlc.rs:450-457,2581-2588`). Handoff keeps both and records
`Why::HandedOver` (`src/queue.rs:1188-1226`). The router still treats it
as its own brief (`src/queue.rs:1561-1574`) and replaces it when the
question basis differs (`src/sdlc.rs:2117-2147`).

`routed` excludes every such handoff. That keeps the step's words off the
handoff card, as AC12 requires, but also makes `outdated` return false
before it compares anything (`src/questions.rs:587-610,630-634`). After
a failed refresh, `leave` writes the note without saving the branch
observation, and the card returns it (`src/questions.rs:476-498,517-528,665`).
The lead's recommendation enables both buttons even with no step questions
(`src/web/app.js:275-294`). Offline answers still count. As the item is
the router's brief, its answer releases work (`src/sdlc.rs:2999-3015`,
`src/tickets.rs:984-1011`, `src/sdlc.rs:1147-1167,2544-2550`).

**Repair and regression checks.** Separate the rule for showing step text
from the rule for checking advice. Include router phase items handed to a
person in the latter. When the last fetched branch already asks a different
question, hide the whole note on both reads and reject the write without
changing the record or emitting an event. Extend the handoff test to check
both a new write and a previously valid note. Preserve the seat's handoff
text, local reads, unchanged-question advice, manual offline answers and
the router's replacement rule.

Keep independently filed questions separate. In a control with two cards
on one ticket, an offline note on a `queue create` item appeared only on
that item. Accepting its recommendation left the original router question
open on the same ID after reconnection.

## Other findings and limits

- **v2 · Minor · Open.** The [wrong-ticket probe](evidence/q265-ticket.log)
  showed step advice on a card after only the status ticket ID changed.
  [Submission](evidence/q265-send.log) failed online and succeeded offline.
  I found a second AC12 case. I repeated the scenario in
  `tests/cycle.rs:6888-6904` with a second bare origin, the same base
  and an unrelated orphan ticket head with the same blocked status.
  Before routing, both APIs dropped the lead note but kept the step's
  `Use the smaller scope` recommendation. Routing
  replaced the card with reason `history` and empty questions. These cases
  require a malformed ticket ID or unrelated history with the same question.
  `src/questions.rs:611-617,633-634,663-665` checks only the basis for step
  text. Withhold the step fields too on a known mismatch and assert this
  before the next tick in both API tests.
- **r3 · Minor · Open.** A partial clone may lazily fetch missing objects
  when reading status (`src/questions.rs:699-714`).
- **r4 · Minor · Open.** File options read the entire input before the
  length check and can wait for a pipe writer (`src/cli.rs:1602-1610`).
  Answer 1 accepts r3 and r4 as documented limits (`docs/DESIGN.md:2107-2111`).
  I checked these paths by inspection. The original probes remain in
  `git show a3e5190:docs/sdlc/t-20/review.md`.
- **v1 and r1 remain closed.** The local base lookup and isolated hub
  fixtures passed the fresh checks below (`src/sdlc.rs:152-191`,
  `tests/cycle.rs:7169`, `docs/sdlc/t-20/evidence/page.mjs:151,353`).

## Fresh checks

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
  and `FACTORY_SKILLS_AUTO=0 cargo run -- specs preview sdlc-factory`
  passed. The preview ended with `Validation: ok`.
- `cargo test --locked` passed 140 unit, 12 CLI, 146 cycle and 18 machine
  tests, 316 total with zero failures or ignored tests.
- From the worktree root with `e=docs/sdlc/t-20/evidence`, I ran
  `sh "$e/r3-isolate.sh"` with each of `cycle`, `new` and `kept`.
  The marker test and all 10 new and 48 inherited headless Chrome checks
  passed. All three recorder controls worked and each saw zero calls
  from the tests.
- `python3 "$e/verify-question-api.py" target/debug/factory` and
  `sh "$e/r2-base.sh"` passed with zero remote lookups on pinned, unpinned
  and alternate-base reads. `python3 "$e/build6-reset.py" target/debug/factory`
  received 500 HTTP 403 responses in each of three cases, zero lost.
- `sh "$e/build5-split.sh"` now reports `accepted False new events 0`,
  with no offer in either run. The prior review is at
  `git show 4b712bc:docs/sdlc/t-20/review.md`. `sh "$e/r3-route.sh"` and
  `sh "$e/q244-legacy.sh"` both refused offline advice after a phase change.

## Reproduce r2

Run `cargo build --locked` from the ticket worktree. This reuses the saved
fixture setup and the card comparison helper. All remotes are local and
each temporary factory is removed on exit.

```sh
set -eu
e=docs/sdlc/t-20/evidence
for mode in online replace send prior; do
  {
    sed -e '/^    probes = /,$d' -e '/^    push_tracking_status({$/,/^    })$/d' "$e/verify-question-api.py"
    sed -n '/^    remote = /,/^        return c$/p' "$e/r3-route.sh"
    cat <<'PY'
    mode = sys.argv[2]
    base_env['FACTORY_SKILLS_AUTO'] = '0'
    folder = ticket_file.parent.parent
    file = folder/'instance.json'
    project = json.loads(file.read_text())
    seat = 'delivery-define@shop'
    project['seats'].append(dict(project['seats'][1], member='define',
        role='define', address=seat, session='define'))
    put(file, project)
    run_git('push','origin','main')
    def define(*args):
        return json.loads(subprocess.check_output([binary,'--json','queue',*args],
            env=dict(base_env,FACTORY_INSTANCE='shop',FACTORY_SEAT=seat), timeout=90))
    q = cli('advance','T-1')['queue_item']
    run = define('claim',q)['run']
    def push(state, nxt, **fields):
        push_tracking_status(dict(ticket='t-1',phase='define',status=state,
            next=nxt,run=dict(id=run),**fields))
        run_git('push','origin','t-1')
    def block():
        push('blocked','human',questions=[dict(id='q1',question='Which export format?',
            recommendation='Use CSV',why_human='Public contract')])
    if mode == 'prior': push('running','define')
    else: block()
    define('handoff',q,'--to','human','--note','Continue with this scope?','--run',run)
    assert card()['body']['text'] == 'Continue with this scope?'
    def leave():
        return cli('queue','leave',q,'--note','Scope','--recommend','Keep this scope.')
    if mode == 'prior':
        assert leave() and card()['note']
        block()
    detail = cli('api','/api/ticket?instance=shop&ticket=T-1')
    print(mode, detail['status']['questions'][0]['question'])
    if mode != 'online':
        run_git('remote','set-url','origin',str(root/'missing.git'))
        assert cli('advance','T-1')['action'] == 'waiting'
    if mode != 'prior':
        def events(): return (home/'events.jsonl').read_text().count('question-left')
        record = folder/'questions'/(q+'.json')
        n, data = events(), record.read_bytes()
        print('accepted',bool(leave()),'events',events()-n,'changed',data!=record.read_bytes())
    offer = card()['note']
    if offer and mode in ('send','prior'):
        body = dict(project='shop',ticket='T-1',question=q,
            text='Go with the recommendation: '+offer['recommendation'])
        subprocess.run([binary,'api','--do','answer'],input=json.dumps(body),
            env=base_env,text=True,timeout=90,check=True)
        print('saved',(ticket_file.parent/'t-1.answers/001.md').read_text().splitlines()[-1])
    run_git('remote','set-url','origin',str(remote))
    result = cli('advance','T-1')
    print(cli('queue','show',q)['outcome'],result)
    if result['action']=='human': print(card()['questions'])
    if result['phase']=='define':
        print('delivered','001.md' in (folder/'packets/t-1-define.md').read_text())
PY
  } | python3 -u - target/debug/factory "$mode"
done
```
