# T-19 verification

**Pass.** All 15 criteria passed. Route to Review. No open findings.

Run `q-0259-r3` checked `2dc8dab049cad2ed6b6cd15a759dcc59200fcab5`.
Answers 2 and 3 authorized a fresh run. The claim changed only answers and status.
Earlier reports remain in Git and prior transcripts are unchanged.

## Proofs

[CLI](evidence/r3-live.log) records commands and sanitized output on macOS.
[Probe](evidence/r3.py) runs [recheck.py](evidence/recheck.py) and
[live-checks.py](evidence/live-checks.py) in disposable homes with an offline
skill installation, stand-in openers and agents, and a separate build of
`979e773`. [Rust](evidence/r3-gate.log) records the local build and checks.
[Coverage](evidence/r3-coverage.log) includes source excerpts, the claim diff
and the separate factory receipt for the pushed candidate.

| ID | Verdict | Evidence and observation |
| --- | --- | --- |
| AC1 | Pass | CLI AC1 occupied each localhost family in turn. Both open modes matched lsof on the other family. |
| AC2 | Pass | CLI AC2 checked the 0600 file, key fragment, default host, bracketed IPv6, port zero and changed settings. |
| AC3 | Pass | CLI AC3 saw exit 1 in both modes with no opener call or private file. |
| AC4 | Pass | CLI AC4 found a reachable replacement with a locked record and null address. Both modes refused it. After release a new daemon took the port. |
| AC5 | Pass | CLI AC5 got one restart line after about six seconds in each mode with the earlier daemon. Restart restored access. Rust covers missing, cut and delayed records. |
| AC6 | Pass | CLI parsed numeric IPs and ports. Rust a_record_that_is_not_whole_is_no_address exercised every truncated prefix, a hostname, port zero and incomplete proof fields. |
| AC7 | Pass | CLI wildcard IPv4 and IPv6 checks saw the locked warning and no fragment in either mode. |
| AC8 | Pass | CLI AC8 returned bind errors without a daemon PID for a busy port and an older foreground hub. Rust also covers publication failure and concurrent starts. |
| AC9 | Pass | CLI AC9 compared start and status against lsof after changing settings. The older daemon reported null address, reachable bracketed fallback and a settings notice. |
| AC10 | Pass | CLI AC10 reused the manual hub. Both up and dispatcher reported running, with one record and no daemon PID. Stop preserved the listener. |
| AC11 | Pass | CLI AC11 retained the daemon PID and redirect even when settings pointed to the manual hub. |
| AC12 | Pass | CLI AC12 and AC10 matched logged and foreground serve URLs against sockets. |
| AC13 | Pass | Rust and Coverage map the service, dispatcher and machine tests. The localhost loop holds real competing listeners. |
| AC14 | Pass | Coverage shows the files, proof and rejection rules, start wait, address field, restart and wildcard behavior, and navigation race in DESIGN.md. |
| AC15 | Pass | Formatting and Clippy succeeded. All 299 tests passed, including the previously failing machine actions case. The factory receipt agrees. |

## Findings rechecked

- v1 remains closed. The live replacement failed to establish identity. The Rust
  regression also exercised a matching process name from another home with
  silent and echoing replacements, in both modes.
- r1 and r3 remain closed. Machine tests checked an opener that printed the file
  to both streams and failed, and a spaced binary path through start, status,
  open, settings changes and stop.
- r2 remains closed. Coverage shows fallback cleanup selects locked sandbox
  records with a matching command. The suite exercised cleanup and checked
  the other home remained running. I did not force kernel PID recycling.

## Probe limits

The first two AC4 setups failed to rebind the just-released port (errno 48).
The retained wrapper sets SO_REUSEADDR on the Python listeners. It changes no
product, timeout or assertion. The successful run checked the redirect file
and opener arguments. It did not launch a browser, test other platforms or
rule out address replacement between validation and navigation.
