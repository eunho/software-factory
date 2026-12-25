# Plan: T-5 `factory api`

## Approach

The command is a second caller of the two functions the hub already uses. It
adds no route table and no action list, and makes no HTTP call.

- Reads: call `hub::respond("GET", target, None, &context)` with
  `require_token: false` and `token: None` (`host` and `port` from the config).
  A target that does not start with `/api/` never reaches `respond`; it gets
  the same `404 {"error": "not found"}`. This covers `/`, the page files,
  `/healthz`, and a missing leading slash without listing them.
  `/api/do/<action>` already answers 404 to a `GET`.
- Actions: split `actions::respond` (`src/actions.rs`) into its HTTP checks and
  a `perform(name, body, paths) -> HttpResponse` that holds today's `act` call,
  `WAKE` store, and status mapping. The hub calls both; the command calls only
  `perform`, so it never reads or makes the page key. `name` is passed as
  given, so `/api/do/ticket` is an unknown action.
- Size: one shared `too_long()` answer (413) next to `MAX_BODY`, used by
  `hub::read_body` and the command. The command reads stdin through
  `take(MAX_BODY + 1)` and refuses when it got more than `MAX_BODY`.
- Environment: move the hub's removal of `FACTORY_SEAT`, `FACTORY_RUN`,
  `FACTORY_RUN_SESSION`, and `FACTORY_INSTANCE` in `hub::serve` into one
  function. `serve` and the command both call it; the command calls it after
  the agent check.
- Dispatch: handle `Commands::Api` in `cli::run` **before** the `--run` block
  and the skill auto-install. Agent check for `--do`:
  `tickets::by_an_agent()` or a non-blank `--run`. This way `--run` never turns
  into a stderr-only error (the "cannot present run" bail), and reads install
  nothing.
- Output: write the response body bytes to stdout; add one newline only when
  the `Content-Type` is JSON. Exit 0 for 2xx, else 1. No `println!` of anything
  else.
- Clap: `path: Option<String>` and `--do <ACTION>` (field `action`), each
  `required_unless_present` the other and `conflicts_with` it, so a bad command
  line stays exit 2.

## Slices

### Slice 1: `factory api <path>` answers reads as the hub does
- Criteria: AC1, AC2, AC3, AC4, AC11 (reads), AC12, AC13
- Changes: `src/cli.rs` (subcommand, early dispatch, output and exit code);
  `src/hub.rs` (the environment function, used by `serve` and reads);
  tests in `tests/cli_flow.rs` and `tests/cycle.rs`.
- AC13: `load_factory_spec` treats a spec name that exists in the current
  directory as a path (`src/specs.rs`), so `/api/agents` could vary with the
  directory. For reads only, when `FACTORY_HOME` is absolute, set the current
  directory to `/` before answering. Do not do this for actions: relative
  folders there resolve from the caller (spec decision).
- Tests:
  - No hub (`cli_flow.rs`): `/api/board` exits 0; no `state/page.key`, no
    skill folders, and no daemon pid file appear; unknown paths (`/`,
    `/app.js`, `/healthz`, `/api/do/ticket`, `api/board`, `/api/nope`), a
    missing and a repeated parameter print the error JSON and exit 1; same
    answer from a directory holding a file named `sdlc-factory`; neither or
    both of path and `--do` exit 2.
  - Parity (`cycle.rs`, real hub via the `Hub` helper, add `get` returning raw
    bytes): all ten read paths, `/api/queue?instance=demo&status=queued`, and
    refusals for unknown instance, ticket, seat, and artifact. Compare parsed
    JSON with `generated_at` dropped; compare `/api/artifact` bytes exactly.
    Run the command with the hub's environment (tmux directory, harness bins).
    The hub's dispatcher changes records, so retry each pair with `eventually`.
- Check: `cargo test --locked api_` -> the new tests pass (name them `api_*`);
  the parity test must not print `skipped: tmux is not installed`.
- Risk / rollback: an answer may depend on the process environment and differ
  from the hub's; parity test shows it. Revert the slice commit; no data format
  changes.

### Slice 2: `factory api --do <action>` acts as the page does
- Criteria: AC5, AC6, AC7, AC8, AC9, AC10, AC11 (actions)
- Changes: `src/actions.rs` (`perform`, `too_long`); `src/hub.rs`
  (`read_body` uses `too_long`); `src/cli.rs` (`--do` branch).
- Order in the command: agent check, bounded stdin read, size check, drop the
  environment, `perform`.
- Tests:
  - `cycle.rs`: `add-ticket`, `ticket`, `answer`, and `project` pause/resume by
    command and by hub leave the same records (compare ticket state, queue item
    status, and pause flag, ignoring ids and times); a late ticket move and an
    unknown project give the same error JSON from both doors and change
    nothing.
  - `cli_flow.rs`: unknown action; unfinished body; body of `MAX_BODY + 1`
    refused as `too long`; body of exactly `MAX_BODY` not refused for size;
    refusal under `FACTORY_SEAT`, `FACTORY_RUN`, and `--run`, including `--run`
    that differs from `FACTORY_RUN`, while a read still works; blank values
    count as unset; same result with and without `FACTORY_INSTANCE` and
    `FACTORY_RUN_SESSION`; no `state/page.key` afterwards. Writing an oversized
    body may hit a closed pipe; the test ignores that write error.
  - AC11 process left behind: in the update fixture of
    `the_factory_updates_itself_and_goes_back_when_it_must`, or a copy of it,
    run `--do update` with `to: "now"` and a `FACTORY_CARGO_BIN` that waits on
    a marker file; `Command::output()` returns before the marker is written,
    and stdout parses as one JSON document.
- Check: `cargo test --locked api_` -> pass; `cargo test --locked actions::` ->
  the existing key and origin tests still pass.
- Risk / rollback: the split could move a hub check; the existing actions tests
  and page flow in `cycle.rs` guard it. Revert the slice commit.

### Slice 3: documented
- Criteria: AC14, AC15
- Changes: `docs/DESIGN.md` section 11 (both forms, what the command skips,
  exit codes, agent refusal, size limit, running hub sees it at its next poll,
  and correct the dropped-variable list to all four) and section 12 (CLI line;
  `api` skips the skill install); the command table in `README.md`; the doc
  comment on the subcommand so `factory api --help` names both forms.
- Check: `cargo run -- api --help` -> shows `<PATH>` and `--do <ACTION>`;
  `cargo run -- specs preview sdlc-factory` -> succeeds (CLI help changed);
  the gate commands below -> pass.
- Risk / rollback: text only.

## Verification surface

The real binary. Verify sets `FACTORY_HOME` and `HOME` to scratch directories,
never the live factory, adds a scratch project, runs `factory api` reads with
no hub, then starts `factory serve` on a free port and compares with `curl`,
and drives `--do` for the four named actions and each refusal.

## Gate commands

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Follow-ups

- From the spec: reach the command over SSH; decide whether agents may read
  ticket text through it.
- `load_factory_spec` resolving a bare spec name against the current directory
  affects the hub and other commands too; fix it separately.
