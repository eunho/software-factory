# T-35 independent verification

**Pass → Review.** All 16 criteria passed. No open findings.

Run q-0385-r1 checked eb96b33b0b0fedcfe9af6d930ba88487709eec08.
Risk is medium because the timing, retry and escalation changes apply across
per-run seats. Sign-in and permission policy stay unchanged.

## Retest of both major findings

- **v1 closed.** In [verify_reset](evidence/recheck-probe.log), both harnesses
  exhausted three tries. After the handback the zero retry count was omitted,
  then one charged error left the count at one, destination delivery-build and
  no blocked reason. Both errors_asks_when_another_error tests also exercised
  three fresh tries, ordinary then retry models, and one new question.
- **v2 closed.** In [verify_handback](evidence/recheck-probe.log) the handback
  and r3 reservation both occurred at 08:36:13Z. The overload left the item
  queued with zero starts. Both errors_asks_when_both tests also forced all
  three start times to tie with the handback. Neither older error carried over.

The [previous results](evidence/verify-probe.log) remain for comparison.

## Evidence

The [suite log](evidence/recheck-tests.log), [probe log](evidence/recheck-probe.log)
and [browser log](evidence/recheck-browser.log) start with the exact commands.
The [probe](evidence/verify-probe.sh) compiles a temporary copy of the cycle
fixture and drives the candidate CLI with isolated tmux sessions. The
[Chrome fixture](evidence/page.py) uses a local hub and invented records.
All eight DOM checks passed. See the [screenshots](evidence/recheck-browser/).
The checks used synthetic session records and individual dispatcher ticks.
Live providers and continuous daemon scheduling under load were outside this run.

| Criterion | Verdict | Observed evidence |
|---|---|---|
| AC1 | Pass | Probe verify_clock used 15-second polls. Both runs remained claimed at poll one. Codex at 30.48 s and Claude Code at 30.62 s recorded session-error with kind and code, lost their sessions and queued without a restart. |
| AC2 | Pass | Suite errors::tests::each_* covered both classification tables including unknown codes. |
| AC3 | Pass | Suite limits::tests and errors_wait / errors_leave checked the 20-second boundary, later activity, absent sessions and completion. |
| AC4 | Pass | Suite limits and errors reader tests distinguished quoted, nonterminal and sidechain records, limit stops and model-only limits. |
| AC5 | Pass | Chrome Home, two ticket views and three Runs views showed timing, codes and try treatment. Suite errors_page checked the API. |
| AC6 | Pass | Chrome question views showed sign-in advice and the refusal link. Suite questions::tests and errors_asks checked counts, step, harnesses and advice. |
| AC7 | Pass | Suite code bounds and record rendering tests, fixture message scans and probe checks excluded the message marker. |
| AC8 | Pass | Suite errors_overloaded waited then resumed on the same harness. See v2 for the handback case. |
| AC9 | Pass | Suite errors_asks_when_both and errors_choose checked switching, exclusion and escalation. |
| AC10 | Pass | Suite judge refusal, packet and choice checks covered unchanged retry, intervening errors and escalation on refusal two. Chrome showed the provider link. |
| AC11 | Pass | Suite errors_tries and errors_choose checked charged errors and fallback. Probe verify_reset confirmed a single charge. |
| AC12 | Pass | Suite errors_wait_longer and errors_asks_after_the_twelfth checked growth, ceiling and escalation even at capacity. See v2. |
| AC13 | Pass | Suite errors_asks_after_a_judge and errors_choose kept the builder barred. |
| AC14 | Pass | Suite errors_tries, errors_use_a_try, merge, pause and launch tests checked the accounting table including repeated pushed running states. |
| AC15 | Pass | Suite answer, completion, blocked handback and interrupted queue-write tests passed. Both earlier failures now pass as detailed above. |
| AC16 | Pass | All 29 errors_ cycle tests passed, including both handback regressions on both harnesses. Chrome passed 8 views. DESIGN covers kinds, counts, next actions, outcomes, events, reasons and limits. Formatting and all 499 locked tests passed with none ignored. |
