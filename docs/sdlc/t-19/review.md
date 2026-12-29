# T-19 independent review

**Fail. Return to Build, then repeat Verify and Review.** Three majors and
two minors remain open. The listener proof closes v1. A stale PID can still
make one home claim another home's dispatcher and stop that hub.

Run `q-0271-r1` (Codex) took over `q-0268-r1` at
`36c095dcba2884430cf4ec91ef609e7f3d2c8a43` and repeated all five axes
against `main` at `979e77388a87b084df16f4a14e604d2e780f6416`.
[Answer 3](answers.md) covers this review. Build `q-0237-r1` used
Claude Code. The prior finished review is at this path in `0c96659`.

## Open findings

### r4 — A stale PID can hide a missing dispatcher and stop a foreground hub

**Major, `open: true`.** [AC8, AC9 and the stop rule](spec.md#must-stay-the-same),
`spec.md:78-91,119-121,132-135`, `docs/DESIGN.md:1709-1714,1725-1733`.
PID reuse is unusual. It breaks ordinary routing and the recommended
recovery can shut down another project's hub.

I ran the following controls on macOS, with isolated homes A and B. I used
the PID of my own live `factory serve --host 127.0.0.1 --port 0` child to
model reuse after a crash by writing that PID to A's `state/hub.pid`.
The hub records were genuine. I checked listeners with
`lsof -nP -a -iTCP -sTCP:LISTEN -Fn -p PID` and observed the child's exit.

1. I configured A for B's port 53804. In A, I ran `factory --json daemon start`
   and `factory --json up sdlc-factory --cwd DIR --name NAME` using a
   fresh local repository and instance per trial. A had zero hub records
   throughout. B remained up through all three trials.

   | A's PID file | Start | Up | Dispatcher |
   | --- | --- | --- | --- |
   | Absent | 1, port in use | 1, degraded | failed |
   | B's PID | 0, running, null address, reachable | 0, running | running |
   | Removed | 1, port in use | 1, degraded | failed |

2. With B's PID recorded, `daemon status` in A exited 0. `open --print`
   exited 1 without writing or opening anything and advised `factory daemon stop`.
   With the same PID recorded, that command in A exited 0 and B's child
   exited on SIGTERM. No cross-home page key transfer was observed.
3. In a separate trial, I ran a foreground hub in A on 54317 and occupied A's
   configured port 54321 with an unrelated listener. Without the PID file,
   status, start and print mode exited 1. With the foreground PID recorded,
   status and start reported a daemon on 54317. Both open modes wrote a
   keyed redirect there. Removing the file restored refusal. With 54317
   configured and no PID file, opening succeeded and stop left the foreground
   child alive. Restoring 54321 and the stale PID made stop terminate it.
4. I repeated the cross-home stop with a separate build of `979e773`.
   Both versions killed the foreground child with an ordinary executable
   path. With a space in that path the base left the child listening and
   the candidate killed it. The r3 fix extends an inherited problem.

`src/service.rs:58-113,336-355` treats a matching PID and command as
daemon ownership. The new proof authenticates a record's listener but
cannot distinguish a manual launch from this home's daemon. Start accepts
`running` alone at `src/service.rs:374-376`, as does the dispatcher at
`src/supervise.rs:641-648,979-991`. The advice at `src/service.rs:460-463`
leads to the same command check before signals at lines 483-524.

Tie daemon status and signals to this home's specific launch. Retain safe
upgrade handling for earlier daemons without address records. Exercise
start, up and stop with the stale PID still present. The test at
`tests/machines.rs:1670-1683` removes it before checking the other hub.

### r5 — Windows file creation can expose the page key and hub proof

**Major, `open: true`.** Static review of `spec.md:128-129` and
`docs/DESIGN.md:1478-1491,1689-1699`. The base failed to generate a fresh
page key where `/dev/urandom` was absent (`979e773:src/actions.rs:61-66`).
The candidate now generates secrets there. Only the Unix branches set
owner-only permissions on the drafts for `page.key`, `open.html` and the
hub record (`src/actions.rs:38-64,91-110`, `src/service.rs:176-197`).

If a Windows state directory grants another account inheritable read access
to child files, that account can read the new page credential and proof.
At the project's Rust minimum, [OpenOptions defaults](https://github.com/rust-lang/rust/blob/1.89.0/library/std/src/sys/fs/windows.rs#L175-L193)
pass null security attributes to [CreateFileW](https://github.com/rust-lang/rust/blob/1.89.0/library/std/src/sys/fs/windows.rs#L285-L297).
[Windows inherits the parent's permissions at creation](https://learn.microsoft.com/en-us/windows/win32/fileio/file-security-and-access-rights#security-descriptors).
Renaming the draft preserves those permissions.

Require private access before writing secrets or refuse to issue them.
Test under a parent granting inherited read access. The mode assertions
at `src/actions.rs:856-866` and `src/service.rs:681-686` are Unix-only.

### r6 — Non-Unix credentials use a hash table's hasher as a random source

**Major, `open: true`.** Static review. `src/util.rs:12-30,76-78` fills
each eight-byte chunk with a hash of a seconds-resolution timestamp under
a new `RandomState`. This supplies both the page key (`src/actions.rs:62`)
and the hub's two proof values (`src/service.rs:191-195`).

Rust documents [randomized hash table state](https://doc.rust-lang.org/std/hash/struct.RandomState.html)
and an [unspecified default hash algorithm](https://doc.rust-lang.org/std/hash/struct.DefaultHasher.html).
These APIs give no guarantee of secure random bytes for authentication.
Generating 64 hex digits this way does not establish the 32 random bytes
promised at `docs/DESIGN.md:1478-1479,1691-1693`. I did not test predictability.

Use an operating system random source for all three values, for example
[the getrandom API](https://docs.rs/getrandom/latest/getrandom/), and test
that a source failure prevents publication.

### r7 — Discovery can accept a result after six seconds

**Minor known limit, `open: true`.** AC5 and `docs/DESIGN.md:1482-1484`.
I preinstalled the bundled skills offline, started a disposable daemon at port
zero and verified its executable and socket. I paused that daemon with
SIGSTOP. Start took 4.032 s to return a null address. Plain open refused at
10.516 s and print mode at 10.520 s. Neither wrote a file or called the
opener. In the next print trial I scheduled SIGCONT at 7.25 s. It succeeded
and wrote the file at 7.336 s. The resumed control took 0.025 s.

`src/service.rs:363-376` can perform two proofs of up to two seconds each
before `listening_address` starts a fresh six seconds. Lines 450-466
accept a returned address before checking the deadline and call status
without passing the remaining time. Use a shared discovery deadline across
the probes. Test paused and late-answering hubs as well as missing records.

### r8 — The retained CLI probe can run installed sign-in tools

**Minor known limit, `open: true`.** `docs/sdlc/t-19/evidence/live-checks.py:28-53` sets
harness variables and a disposable home but leaves the machine check's
login shell unset. Every served hub starts that check at `src/hub.rs:535-541`.
It resolves tools by name through the shell at
`src/machines.rs:555-617,1104-1120,1231-1233`. The harness variables do
not select them.

I ran the retained Sandbox's `serve` helper with a private shell shim
preserving the sandbox search path and recording stand-ins for all three
names. They saw `claude auth status`, `codex login status` and
`gh auth status`, each first with `--help` and then without. With the
quiet `SHELL` used for the other review probes, they saw no calls. I
did not establish which tools ran in the original Verify session. Use a
stand-in login shell as in `tests/machines.rs:413-421,465-472` on future
replays. Keep the original transcripts intact.

## Earlier findings

| ID | Disposition and fresh evidence |
| --- | --- |
| v1 | Closed. I stopped a foreground child, locked its original record, renamed it for an identical-command child in B and put an echo listener on the old port in A. With and without the PID file, both open modes exited 1 without a file or opener. All 88 requests observed at the replacement carried the challenge. None carried the expected answer or page key. B stayed live. See `src/service.rs:239-314` and `src/hub.rs:728-736`. |
| r1 | Closed. A stand-in printed the private file to both streams on success and failure. The captured CLI output contained no key, and failure named the file. Print mode called no opener. See `src/cli.rs:1148-1163`. |
| r2 | Closed for the historical kill loop. `tests/machines.rs:1087-1116,1143-1153` now filters remaining records by lock and executable command. The production stop call still needs r4. |
| r3 | Closed. From a path with spaces, a real daemon on port zero kept its PID through open and stopped successfully. With each localhost family occupied in turn, changing the settings preserved the live daemon's address. See `src/service.rs:58-113`. |

## Review axes

| Axis | Verdict | Basis |
| --- | --- | --- |
| Correctness | Fail | r4 breaks startup, reporting and shutdown. r7 exceeds the discovery wait. Bound IPv4 and bracketed IPv6 redirects matched the sockets in ordinary use. |
| Scope | Pass | The full 36-file diff covers seven runtime modules, three test files, README, design and T-19 artifacts. The port helper addresses the earlier red test. No dependency, skill, policy or other ticket changes. |
| Security | Fail | r5 and r6 affect newly issued non-Unix secrets. On macOS the key, redirect and record had mode 0600. The typed redirect requires a loopback IP for the key. Both seat and run markers blocked open. |
| Tests | Fail | The Rust suite exercises competing listeners, proof failure, publication, concurrent starts and cleanup. r4 needs an ownership regression, r5 and r6 need platform checks, and r7 and r8 limit timing and replay coverage. |
| Simplicity | Pass | The shared typed doorway and per-hub record keep destination selection explicit. Reuse one ownership decision and one time budget when fixing r4 and r7. |

## Evidence and limits

The factory's [gate receipt](evidence/r3-coverage.log) for
`2dc8dab049cad2ed6b6cd15a759dcc59200fcab5` matched the live passing
lint and test record under the base policy. The live Verify verdict names
`9f694c644ab5cc37d0224ff8fe9ebbebbf8e6794` and run `q-0259-r3`.
`git diff --quiet 2dc8dab b74a3d5 -- . ':(exclude)docs/sdlc/t-19'`
and the same comparison from `9f694c6` exited 0. Both review claims kept
the judged code unchanged.

- `cargo build --locked`, `cargo fmt --check` and
  `cargo clippy --all-targets --locked -- -D warnings` exited 0.
- `cargo test` exited 0 with 299 passed, 0 failed and 0 ignored (144 unit,
  12 CLI flow, 108 cycle and 35 machines). This included the updater,
  both stale-record tests and the machine action that previously failed.
- With the other localhost family occupied, `factory open` and
  `factory open --print` agreed with the hub sockets at `[::1]:56670`
  and `127.0.0.1:56689`. At each, GET /hub returned 404 without the
  challenge and 200 with the expected answer and no-store when supplied.
  GET /healthz returned 200.
- With a genuine earlier daemon built from `979e773`, status showed no
  known address and print mode refused in 6.117 s. Stopping it and
  reopening with the candidate succeeded at the same port. My first
  cleanup check compared literal executable paths and stopped the probe.
  I checked the old process was gone, then repeated the full control with
  file identity and listening socket checks.

The CLI probes used disposable homes, local sockets, stand-in openers
and isolated projects with a private tmux directory. Only my test
processes were signalled. No real browser, Linux or Windows run was
performed. PID reuse was simulated. The documented race between
validation and browser navigation remains.
