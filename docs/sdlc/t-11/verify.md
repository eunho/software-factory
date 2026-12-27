# T-11 independent verification

Candidate `b4dd2fc8f104bebd628f233ac0a0fe2012d8d49b` on macOS. The claim changed only ticket status. No answer file or pending answers.

| Criterion | Verdict | Observation and evidence |
| --- | --- | --- |
| AC1 | Pass | [Live hub](evidence/live.log) recorded the exact 25 s problem. The login stand-in was gone by the first process snapshot 24 ms after detection. |
| AC2 | Pass | [Live probe](evidence/live.py) enumerated the separate process group before timeout. Both outer shells, login stand-in, signal-ignoring child and sleeping grandchild disappeared. |
| AC3 | Pass | [Live hub](evidence/live.log) and sibling shared a different group. The sibling survived, the API reported the timeout and the hub recorded recovery. |
| AC4 | Pass | [Live hub](evidence/live.log) started the next probe automatically after 60.115 s. The [machines integration test](evidence/checks.log) also checks equality of prior tools, old=true and subsequent clearing. |
| AC5 | Pass | The live probe forced a failed login on recovery. Plain sh returned six tool entries online with old=false. The [suite](evidence/checks.log) also exercises normal login and fallback in the probe test. |
| AC6 | Pass | The exact candidate integration test on [base](evidence/base.log) failed at the survivor assertion with all three PIDs alive. The [candidate](evidence/checks.log) passed it. |
| AC7 | Pass | [Design excerpt](evidence/checks.log) covers the local group, separate SSH handling, escape from the group and hub interruption. |
| AC8 | Pass | [Configured checks](evidence/checks.log) cover formatting, strict Clippy and locked tests. |

## Reproduction from the ticket root

```sh
e=docs/sdlc/t-11/evidence
bash "$e/checks.sh" >"$e/checks.log" 2>&1
bash "$e/base.sh" >"$e/base.log" 2>&1  # expected exit 101
python3 -u "$e/live.py" >"$e/live.log" 2>&1
```

The base script stages only the candidate test over an exported base in a temporary directory. Logs abbreviate local checkout and temporary paths. An initial probe reached its six-second setup cutoff before PID collection. The recorded rerun used a short temporary directory and observed the full group before timing the result.

## Findings and limits

No open findings. SSH checks used offline stand-ins. Live remote connections, Linux and non-Unix systems were not exercised. Group escape and stopping the hub mid-check remain documented exclusions.
