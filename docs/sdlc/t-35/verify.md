# T-35 independent verification

Run q-0393-r1 checked 64bf13826cdfd08a399eac80c40941a2ce2b1700.
Risk is medium. The watchdog and dispatcher affect retries and escalation
across projects. Sign-in, permissions and merge authority are unchanged.

## Finding retests

The [suite](evidence/r3-tests.log) exercised both harnesses for each cycle
case below. The [CLI probe](evidence/r3-probe.log) used separate tmux
sessions. The [Chrome log](evidence/r3-browser.log) covers nine views at
two viewport heights. Each log includes the commands.

| Finding | Result | What the check established |
|---|---|---|
| r1 | Closed | Both errors_asks_about_*elsewhere cases produced one question for an external reference. After handback three fresh charged tries produced one new question. [Needs you](evidence/r3-browser/page-question-elsewhere.png) offered the queue command without a local answer field. |
| r2 | Closed | errors_packet_and_page_count_the_same_tries reused the same item after a free and a charged error. The packet prescribed attempt 2 exactly once without naming the error. |
| r3 | Closed | The same test read 2 from the ticket API before exhaustion and 1 on the first run after the answer. |
| r4 | Closed | errors_wait_also_when_the_item_is_addressed_again saw zero starts after a same-seat handoff and one after advancing past the wait. |
| r5 | Closed | watchdog::tests::a_run_that_finished_meanwhile_is_not_reported completed between observation and release. No failure was reported. |
| v1 | Closed | Probe verify_reset exhausted three tries, handed back and observed one retry after the next charged error, with no blocked reason. |
| v2 | Closed | Probe verify_handback reserved r3 in the handback second at 12:12:58 UTC. The next overload left zero starts and a queued item. |

## Acceptance evidence

The [probe script](evidence/verify-probe.sh) drives the candidate CLI at
15-second intervals for the timing check. The [page fixture](evidence/page.py)
uses a local hub. These checks use invented records and stand-ins. They do
not measure live provider behavior or daemon scheduling under sustained load.

| Criterion | Result | Observation |
|---|---|---|
| AC1 | Pass | verify_clock saw claimed sessions at poll one. At poll two Codex (30.29 s) and Claude Code (30.32 s) had session-error, overload kind and code, no session and a queued item. |
| AC2 | Pass | errors::tests::each_* classified both source tables and unknown codes. |
| AC3 | Pass | limits tests covered the 20-second boundary. errors_wait_twenty and errors_leave covered continuation and completion. See r5. |
| AC4 | Pass | Reader and limit tests distinguished quoted, sidechain and nonterminal records, real limit stops and model-only limits. |
| AC5 | Pass | [Home](evidence/r3-browser/page-home.png), two ticket views and three Runs views showed waits, codes and try treatment. See r3. |
| AC6 | Pass | Chrome showed sign-in advice and the [provider link](evidence/r3-browser/page-question-refused.png). questions::tests and errors_asks covered step, harness, count and advice. |
| AC7 | Pass | Code length and character tests, question rendering and keeps_no_message scans excluded invalid codes and the synthetic message marker. |
| AC8 | Pass | errors_overloaded resumed on the same harness after waiting. See r4 and v2. |
| AC9 | Pass | errors_choose and errors_asks_when_both covered exclusion, switching and escalation. See r1. |
| AC10 | Pass | Judge refusal, packet and choice tests covered unchanged retry, intervening errors and escalation on the second refusal. |
| AC11 | Pass | errors_tries and errors_choose covered charged attempts and fallback. See v1. |
| AC12 | Pass | errors_wait_longer and errors_asks_after_the_twelfth exercised doubling, ceiling and escalation at full capacity. |
| AC13 | Pass | Judge refusal and choice tests excluded the builder's harness. |
| AC14 | Pass | errors_tries, errors_use_a_try, merge, pause and failed-start checks covered counting including repeated running pushes. See r2 and r3. |
| AC15 | Pass | Answer, completion, handback and interrupted queue-write checks preserved the work boundary across restarts. See v1, v2 and r1. |
| AC16 | Pass | All 37 errors_ cycle checks passed. Chrome passed nine views. DESIGN documents kinds, next actions, counts, outcomes, events, reasons and limits. Formatting passed and the complete locked rerun passed 508 tests with none ignored. |

## Verdict and repeatability

**Pass to Review.** No open findings. No product or test changes.

The [first suite](evidence/r3-tests.log) passed formatting but failed two
Codex usage-limit tests. At tests/cycle.rs:8594 the fixture could not read a
session directory. At line 8945 the first session was absent after the
reset-time checks passed. Both passed [serially](evidence/r3-limits.log)
and in the [full unchanged rerun](evidence/r3-repeat.log). The latter log
starts with a rejected two-filter command that ran no tests. The subsequent
cargo test --locked exited 0. The original failures remain unexplained.
