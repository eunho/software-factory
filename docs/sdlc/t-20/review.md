# T-20 independent review

**Fail. Return to Build for r2, then repeat Verify and Review.** The lead's
recommendation can still answer a different question. An answer about a
split into T-2 reached Define after the branch changed the split to T-3.
This reopens the existing major finding under AC8 and Answer 1.

## Coverage

Run `q-0257-r1` took over `q-0250-r1` under Answer 3. The earlier claim
provided no verdict. I reviewed the full diff from main
`979e77388a87b084df16f4a14e604d2e780f6416` to the pushed head
`8ec9df3676b110bb4ca3989c1f9fc039cc8b29b4` and read the ticket, spec,
plan, decisions, answers, build, verification and previous review.

The recorded lint and test gate passed for Build `q-0231-r1` at
`10f25e28d1029d9ee0ee9900dc60725fe55d61e8` under that main policy.
Verify `q-0244-r1` started there and ended with the recorded pass at
`7d2848e463aa5fc50656999e0a78842083e5bbea`. Build used Claude Code and
the judges used Codex. Both comparisons below exited 0 with no output.
`c891c44` is the takeover claim.

```sh
git diff --exit-code 10f25e2 8ec9df3 -- . ':(exclude)docs/sdlc/t-20'
git diff --exit-code 7d2848e c891c44 -- . ':(exclude)docs/sdlc/t-20'
```

| Axis | Verdict | Evidence |
| --- | --- | --- |
| Correctness | Fail | r2. The queue lock orders writes and closure, but a still-open item can already describe the wrong decision. |
| Scope | Pass | The card, note, reasons, lead guidance and tests follow the seven slices. The artifact endpoint uses the same local lookup as the two card reads. No change to dependencies, gate policy, other tickets or who can answer. |
| Security | Pass | The new command checks the instance's lead at `src/questions.rs:450-457`. The new route uses the shared API guards. The token and text-isolation checks passed. The page renders the fields through text nodes. Both hub fixtures now use quiet shells. |
| Tests | Fail | The existing tests pass for changed step, prompt and reason, but miss a replacement caused by a different split target or changed path. Extend `tests/cycle.rs:6681-6705` with the cases below. No existing assertion was weakened. |
| Simplicity | Fail under r2 | The shared card and reason functions work for both views. `asks_digest` duplicates part of the routing decision and misses inputs used in proof checks. |

## r2 — Major, open again — The lead can leave actionable advice for a superseded question

**Observed with the built CLI and a local bare origin.** Two runs started
with a completed Define run and `pass` to `done`. The factory could not
prove the split. It opened `q-0002` about T-2. The lead recommended
`Use T-2`. I changed only `split_into` to name T-3. The local tracking ref
was current. Before taking the remote offline, `/api/ticket` already
reported `["T-3"]` while its card and `/api/questions` still offered
`Use T-2`. A failed refresh then left the item open.

1. A second `queue leave` succeeded, changed the record and added one
   `question-left` event. Restoring the remote and advancing **without**
   answering produced a new item, `q-0003`, about T-3 with no note. This
   proves that the router considers it a different question.
2. In a fresh run I sent the original offer using the page's answer payload
   through `factory api --do answer`, without a second leave. The answer
   file contained `Go with the recommendation: Use T-2`. Reconnecting
   queued Define with that answer in its packet and no T-3 question.
   A person can therefore send advice for the previous decision through
   the ordinary recommendation flow. No change to offline answering is
   needed to prevent the offer.

**Why it happens.** The router compares the full reason, questions and
summary (`src/sdlc.rs:1015-1028,2125-2163`). Its closure reason includes
the child ID (`src/proof.rs:985-1021`). The separate comparison at
`src/sdlc.rs:1031-1058` drops `split_into`. The commit check applies to a
router brief only for the early lane case (`src/sdlc.rs:2247-2257`).
After a failed refresh, `leave` and both cards rely on that incomplete
comparison (`src/questions.rs:466-491,588-606,653`). The page uses the
offered text at `src/web/app.js:275-294`. The existing answer path accepts
an offline answer at `src/sdlc.rs:3009-3025`. Once online, a new unread
answer sends the ticket to Define before the split is checked again
(`src/proof.rs:559-585`).

**Other cases and controls.** I used the same disposable setup to check
which changes actually replace an item.

| Change while the question stays open | Before routing and on offline leave | After reconnecting without an answer |
| --- | --- | --- |
| Define pass to Plan, replace out-of-scope `a.txt` with `b.txt`, leaving status identical | Both APIs kept the old advice. Leave added one event. | The router replaced the item and named `b.txt`. The path comes from `src/proof.rs:1254-1282`. |
| Legacy item without a question record, Build attempt cap changes to Define attempt cap | Leave created a record and advice on the old ID. The fallback at `src/questions.rs:604-605` compares only questions a step asks itself. | A new item named Define. |
| Blocked Define changes to blocked Build, same summary and empty questions | Both APIs hid the note. Leave failed with zero new events and an unchanged record. | New ID, no note. |
| Same blocked question with only a new minor finding | Advice remained available. | Same ID and note, as specified. |

**Repair and regression checks.** Keep the router's reuse rule. For questions
that depend on proof, retain the branch observation in the question record
and withhold advice on a changed observation until the router confirms
the same basis. Account for closure inputs including `split_into` and
`merged_sha`, and for changes outside the status file. Keep this separate
from the queue head used to accept an early branch change. On a legacy
item, avoid attaching advice to the current status when the original
factory question cannot be matched. Use the same check for both reads
and writes. Preserve same-question reuse, unrelated filed questions,
offline manual answers and local-only page reads. Assert that a stale
leave changes neither the record nor events, and that both APIs omit the
offer before the next tick.

### Reproduction from the ticket worktree

Run `cargo build --locked` first. This uses the saved fixture and both API
reads. It creates two independent temporary factories. The send run uses
only its own local answer inbox.

```sh
set -eu
e=docs/sdlc/t-20/evidence
for mode in replace send; do
  {
    sed '/^    probes = /,$d' "$e/verify-question-api.py"
    sed -n '/^    remote = /,/^        return c$/p' "$e/r3-route.sh"
    cat <<'PY'
    folder = ticket_file.parent.parent
    file = folder/'instance.json'
    project = json.loads(file.read_text())
    project['seats'].append(dict(project['seats'][1], member='define',
        role='define', address='delivery-define@shop', session='define'))
    put(file, project)
    put(folder/'queue.json', dict(next_id=2, items=[]))
    start = subprocess.check_output([git,'-C',repo,'rev-parse','HEAD'],
        env=base_env, text=True).strip()
    put(folder/'runs/q-0001-r1.json', dict(id='q-0001-r1', item='q-0001',
        ticket='t-1', phase='define', seat='delivery-define@shop', runtime='codex',
        started_at=now, heartbeat_at=now, ended_at=now, outcome='done', start_sha=start))
    status = dict(ticket='t-1', phase='define', status='pass', next='done',
        summary='Split into children.', split_into=['T-2'])
    push_tracking_status(status)
    run_git('push','origin','main','t-1')
    q = cli('advance','T-1')['queue_item']
    assert 'T-2' in card()['finding']
    def advise(text):
        return cli('queue','leave',q,'--note',text,'--recommend',text)
    assert advise('Use T-2')
    status['split_into'] = ['T-3']
    push_tracking_status(status)
    run_git('push','origin','t-1')
    detail = cli('api','/api/ticket?instance=shop&ticket=T-1')
    assert detail['status']['split_into'] == ['T-3']
    offer = card()['note']
    run_git('remote','set-url','origin',str(root/'missing.git'))
    assert cli('advance','T-1')['action'] == 'waiting'
    if sys.argv[2] == 'replace':
        def events():
            return (home/'events.jsonl').read_text().count('question-left')
        n = events()
        print('accepted', bool(advise('Still use T-2')), 'new events', events()-n)
        card()
    elif offer:
        body = dict(project='shop', ticket='T-1', question=q,
            text='Go with the recommendation: '+offer['recommendation'])
        subprocess.run([binary,'api','--do','answer'], input=json.dumps(body),
            env=base_env, text=True, timeout=90, capture_output=True, check=True)
        assert body['text'] in (ticket_file.parent/'t-1.answers/001.md').read_text()
    run_git('remote','set-url','origin',str(remote))
    print(cli('advance','T-1'))
    if sys.argv[2] == 'replace' or not offer:
        print(card()['finding'])
    else:
        print('sent to Define', '001.md' in (folder/'packets/t-1-define.md').read_text())
PY
  } | python3 -u - target/debug/factory "$mode"
done
```

The first run printed `accepted True new events 1`, then
`closure unproven: split_into names 'T-3', which is not another ticket`.
The second printed `sent to Define True`. A fix should omit the offer in
both runs, refuse the write, add zero events and show the replacement.

## Earlier findings and remaining limits

- **v1 and r1 remain closed.** Local reads used the fetched base, and the
  isolated hub runs recorded zero client or login probes. See
  `src/sdlc.rs:152-187`, `tests/cycle.rs:7010` and
  `docs/sdlc/t-20/evidence/page.mjs:151,353`.
- **r3 remains open, minor.** A partial clone may lazily fetch a missing
  object during a display read (`src/questions.rs:671-680`,
  `docs/DESIGN.md:2101-2102`).
- **r4 remains open, minor.** The file options still read an entire file
  before checking length and may wait on a pipe (`src/cli.rs:1602-1610`,
  `docs/DESIGN.md:2103-2105`).
- Answer 1 accepts r3 and r4 as documented limits. I confirmed those code
  paths by inspection. The earlier reproductions remain available with
  `git show a3e5190:docs/sdlc/t-20/review.md`.

## Fresh checks

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
  and `cargo run -- specs preview sdlc-factory` passed.
- `sh docs/sdlc/t-20/evidence/r3-isolate.sh` with `cycle`, `new` and
  `kept` passed the focused Rust test and 10 new plus 48 inherited
  headless Chrome checks. Each recorder saw its control and zero calls
  from the tests.
- `sh docs/sdlc/t-20/evidence/r3-route.sh` and
  `sh docs/sdlc/t-20/evidence/q244-legacy.sh` passed. Both refused
  offline advice after a change of step.
- `python3 docs/sdlc/t-20/evidence/verify-question-api.py target/debug/factory`
  and `sh docs/sdlc/t-20/evidence/r2-base.sh` passed for pinned, unpinned
  and alternate-base tickets with no remote Git calls on reads. Each first
  attempt timed out at 15 seconds on the first fixture creation during
  the Rust suite. Each unchanged retry passed.
- `cargo test --locked` passed all 308 tests, with 138 unit, 12 CLI, 140
  cycle and 18 machine tests. No failures or ignored tests. The split
  reproduction above exercises a case outside those checks.
