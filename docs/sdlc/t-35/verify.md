# T-35 independent verification

**Fail → Build** on 693e968ccfdf1da6522abb7ee95ce89cbc9cbf83, run q-0380-r1.
Medium risk because retry timing and escalation affect every per-run seat. The
change reads error metadata and does not change sign-in or permission policy.

## Findings

**v1 · major · open — Ticketless work keeps spent tries after a human handoff.**
[Both harnesses](evidence/verify-probe.log), verify_reset. Let three other errors
exhaust the allowance, hand the item back to Build, wait two seconds, and run
again. The returned item already has three retries. One new other error makes
four and sends the item straight to a person. The question itself says it
stopped once. This breaks ordinary recovery even with distinct timestamps.
The observer test exits successfully when it can print the results. The values
it prints fail AC15. See src/queue.rs handoff_item (1355–1377),
src/runs.rs:240 and :624. Reset or scope the retry count at this handback
boundary so the new work gets three tries and starts with ordinary settings.
Keep ticket phase accounting intact.

**v2 · major · open — The first run after handback can disappear from backoff.**
[Same-second trace](evidence/verify-probe.log), verify_handback. After both
harnesses went out, a person handed the item back and the dispatcher reserved
r3 at 07:53:55Z, the same second. Its overload launched r4 immediately
(started=1, claimed) instead of waiting one minute. This can happen on an
ordinary handoff just before a poll. src/runs.rs:305 keeps only starts strictly
later than the queue event, while src/util.rs:55 records whole seconds.
Use reservation order relative to the handoff, including a regression test
where the timestamps tie. Simply including all ties could retain older runs.
This also affects the row used for other error decisions. Only the overload
case was directly reproduced at the tie.

## Proofs

[Suite](evidence/verify-tests.log) contains the format and locked test commands.
Formatting passed and all 498 tests passed, including 29 errors_ cycle tests.
[Clock and handoff probes](evidence/verify-probe.log) use the [script](evidence/verify-probe.sh)
to compile temporary copies of the CLI fixture with extra tests. The first
invocation preceded adding verify_reset and used the two filters directly.
The temporary compiler path is abbreviated. Each poll ran a fresh dispatcher
tick against the real binary and isolated tmux sessions. Records were synthetic.
[Browser output](evidence/verify-browser.log) and [screenshots](evidence/verify-browser/)
come from headless Chrome against an isolated local hub. No live provider
responses or continuous daemon scheduling under load were tested.

| AC | Verdict | Observation and evidence |
|---|---|---|
| 1 | Pass | Clock probe, Codex 30.64 s and Claude Code 30.27 s. Both still claimed at poll one, then session-error with code, no session and queued. |
| 2 | Pass | Suite errors::tests::each_* checks the source tables and unknowns. |
| 3 | Pass | Suite limits::tests checks the age boundary and continuation. Cycle errors_wait and errors_leave cover missing sessions and completed work. |
| 4 | Pass | Suite limits and cycle fixtures distinguish quotes, nonterminal records, limit stops and model-only limits. |
| 5 | Pass | Chrome Home, both waiting tickets and three Runs views show timing, codes and try treatment. |
| 6 | Pass | Chrome shows sign-in and refusal reasons with access link. Suite questions::tests and errors_asks check counts and multi-harness advice. |
| 7 | Pass | Suite code bounds and question rendering, CLI fixtures and clock probe check synthetic message exclusion. |
| 8 | Fail | Suite errors_overloaded passes the ordinary path. v2 skips the wait after handback. |
| 9 | Pass | Suite errors_asks_when_both and harness choice table exercise exclusion, immediate switch and escalation. |
| 10 | Pass | Suite judge refusal, packet and choice checks cover unchanged retry, intervening errors and second refusal. Chrome shows the provider link. |
| 11 | Pass | Suite choice table and errors_tries check charged errors and fallback within a work sequence. |
| 12 | Fail | Suite tests growth, ceiling and twelfth escalation. v2 skips the first minute. |
| 13 | Pass | Suite errors_asks_after_a_judge and choice table keep the builder barred. |
| 14 | Pass | Suite errors_tries, retry settings, failed-start, pause and merge tests check accounting within a sequence including pushed running states. |
| 15 | Fail | Restart and ticket answer tests pass. Both handback probes contradict the fresh start promised in DESIGN lines 934–940 and 1179–1181. |
| 16 | Fail | Browser checks passed. DESIGN includes the tables and limits. Existing stand-ins stop at relaunch after handback and miss both AC15 failures. Add both regressions for both harnesses. |
