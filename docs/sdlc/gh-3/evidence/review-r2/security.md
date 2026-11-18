# Security axis: gh-3 review rerun

Applied sdlc-security to the complete new runtime diff and read the prior threat
model/receipt. Assets remain hub/peer bearer tokens, shared-home integrity,
diagnostic confidentiality and the operator's subprocess authority.

| Boundary / use case | Abuse case | Review and evidence |
|---|---|---|
| CLI/config/environment selecting local files and projects | Invalid JSON, hostile special keys or an operator-selected path/executable | No new lower-trust caller; own-key merge/lookup behavior unchanged. Current AC2/AC11/AC12 and special-key receipts are in evidence/r4. BigInt is data, never eval or command text. |
| Secret-bearing config/state overwrite | Other OS users read a replacement, or a pre-existing temp entry is clobbered | r8 resolved: openSync(tmp, 'wx', 0o600) precedes writing through its descriptor; close before rename; own temp removed on failure. Linux public CLI probe preserves 0600 and synthetic token values; evidence/r4/regressions-linux.json. New collision and serialization-failure controls pass in write-failures.json. |
| Config errors and stderr | Malformed source copies a bearer token to captured diagnostics | r9 resolved: generic ConfigError replaces the source-bearing SyntaxError, with no cause attached. Normal/verbose CLI and loader-stack negative checks pass; evidence/r4/regressions-{win32,linux}.json. |
| Ledger/event/breaker file input and output | Poison JSON, smuggle code, disclose malformed source, overwhelm resources | Safe JSON parsing/custom serialization; no new eval/HTML/query/remote sink. Existing trusted local producer/resource boundary unchanged; no issue/model ingestion added. |
| Notify subprocesses and output | Shell metacharacters, stdin wait, indefinite child or secret-bearing output | No change this round. Existing shell:false, ignored stdin, event allowlist and timeout retain current verified AC9 coverage. Configured executables are operator authority. |
| Evidence and dependencies | Committed credentials, entire environment output, malicious added package | 112 changed pinned blobs scanned with no candidates; security-scan.json. Manual review found only synthetic markers. Package/lock have zero dependencies/install scripts, so no dependency audit/install applies. |

Spoofing/elevation stay within the existing OS identity and operator-owned
configuration. Exclusive creation and private mode repair the tampering/
disclosure boundary rather than granting new authority. Audit/event semantics
are unchanged. Existing local resource usage is not a newly introduced remote
DoS boundary. No new endpoint/auth flow/network fetch/cross-origin policy,
external recipient, sensitive-data category, or personal-data store exists.
No real credential incident or person-only action was found.

```
node docs/sdlc/gh-3/evidence/review-r2/security-scan.mjs
exit 0; changedBlobsScanned: 112; candidates: []
```

The signature scan reports category/location only, never candidate values. Its
limits are explicit in the receipt. The prior cumulative scan covers unchanged
blobs; this scan covers every added/modified blob since the prior pinned review.
The negative credential and POSIX checks already VERIFIED at the unchanged
product SHA were inspected rather than repeated. No Windows ACL or macOS
execution claim is made.

Security result: r8/r9 resolved in 93ca941; no new findings.
