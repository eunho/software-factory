# T-17 independent review

**Fail. Return to Build for r1, then run the gate and Verify again.** One
major and three minors are open. The Files fix (v1) stands.

Reviewed the full change from `2ca069f` to the routed head
`f02dd48100735f0d4de1ae817d2ce71cd6c15e1f`. Verify judged
`f40fbd619b96ff53e12dc108a57d7e505d3bcb19`.
`git diff --exit-code f40fbd6 f02dd48 -- . ':!docs/sdlc/t-17'` exited 0
with no output. The difference in verdict comes from additional cases.

## Findings

### r1 — Major — Unlock can send the browser to a different listener

Open. AC10 and the local account boundary. In `src/hub.rs:469-477` the
socket binds one endpoint, but the context keeps the input host and port.
`src/actions.rs:242-247` builds the destination from those inputs. With
`localhost`, the browser can independently choose the other loopback address.
A different local service there could serve the document that receives the
page key in its fragment. The fragment stays off the wire, but scripts in
that document can read it. This is the risk identified in the spec's
address decision. The new request can initiate this handoff without a key.

I ran `target/debug/factory serve` with temporary homes, stand-in
openers and a fresh port per test. I compared the serving process's
listening socket (`lsof -nP -a -p PID -iTCP -sTCP:LISTEN`) with only the
authority in the private file after a JSON POST to `/api/do/unlock`.
All three requests returned HTTP 200 with `opened=now`.

| Serve options | Bound socket | Written destination |
| --- | --- | --- |
| `--host localhost --port 50401` | `[::1]:50401` | `localhost:50401` |
| `--host localhost --port 50548` with the IPv6 port reserved | `127.0.0.1:50548` | `localhost:50548` |
| `--host 127.0.0.1 --port 0` | `127.0.0.1:50395` | `127.0.0.1:0` |

The reservation was a bound socket without a listener. In a separate
key-free check, two neutral HTTP fixtures on the same port returned only
their address family. Headless Chrome chose IPv6 for `localhost`. No key
was delivered to another service. Port zero also gives a reproducible
wrong destination without a second service.

Build should take the unlock destination from `listener.local_addr()?`
after bind and format the resulting `SocketAddr` including IPv6 brackets.
Keep Host and Origin checks independent. Add served-hub tests comparing
the doorway's authority with the actual socket for localhost and a
system-assigned port. The existing alias test changes the requesting
browser's address while keeping a fixed numeric listener.

### r2 — Minor — A redraw loses the selection in a second answer

Open. AC17. At `src/web/app.js:581-583,594-599` only the active element
gets its selection restored. In the headless page fixture I loaded the long
recommendation on Needs you, selected characters 5–50 backwards, focused
another answer and triggered a redraw with new board data. The first field
went from `[5,50,backward]` to `[1349,1349,none]`. All 1,349 characters
remained. Save each answer's range and direction alongside its scroll and
height and restore focus only to the active one. The unfocused case at
`evidence/page.mjs:203-207` omits the range assertion.

### r3 — Minor — Selected page text defers the other tab's unlock

Open. AC5. In the locked Needs you fixture I selected the heading and let
another tab of that origin store the key. After 3.5 seconds the key was
present, the answer still disabled and Unlock still visible. Clearing the
selection and refreshing enabled the field and removed Unlock.
`src/web/app.js:628,647-648,665-669` updates the flag but defers rendering
while page text is selected. Ensure a lock transition updates the controls
even during a selection. Keep ordinary refreshes from disturbing reading.

### r4 — Minor — A randomly generated test key can fail the port assertion

Open. `src/actions.rs:759-763` rejects `4790` anywhere in the private
file. The 64 random hex characters from lines 61–66 can contain those
digits. With a synthetic key starting with those four digits and 60 more
hex characters, the expected authority check was true and the negative
whole-file check false. Compare only the authority or assert the exact
destination with the fixture key. Avoid printing the full page on failure.

## Five axes

- **Correctness — fail.** See r1–r3. The mutex serializes the opener and
  shares overlapping failures. The cooldown leaves the file intact.
  The request keeps the answer's outer whitespace and the existing record
  handling stays unchanged. The Files view now calls `unlock()` directly
  at `src/web/app.js:422`, including tickets without a question.
- **Scope — pass.** The five runtime files, two Rust test files, design
  contract and T-17 artifacts match the plan. No new dependency, policy
  change or change to another ticket.
- **Security — fail.** See r1. Only the exact unlock path skips the key
  check. The existing HTTP guards, place allowlist, private write, null
  streams and fixed responses protect the other reviewed boundaries.
- **Tests — gaps.** See r1–r4. No existing check was weakened. Verify's
  [current real hub evidence](evidence/verify-q-0175-real.txt) covers the
  two direct Files clicks, twenty concurrent requests, failure retry and
  the slow opener. Its first attempt expired at fixture startup and the
  rerun separated startup from the measured request.
- **Simplicity — pass.** The opener state belongs to the shared hub.
  The CLI keeps its existing flow. The dashboard reuses its field and
  action helpers and the test compares the route list with the page.

## Checks and limits

- `cargo test` exited 0 with 135 library, 12 CLI, 108 cycle and 16 machine
  tests passing (271 total, zero failures).
- `node docs/sdlc/t-17/evidence/page.mjs src/web` printed `all passed`
  and exited 0. The additional browser probes above used the same fixture
  helpers with a disposable headless Chrome profile.
- The result excludes real system opener behavior, Linux and other browsers.
  History has the plan's Back and Forward meaning. The browser's separate
  visited-pages list can retain the fragment.
