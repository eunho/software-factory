# T-5 build

All three slices of `plan.md` are built. Verify's finding v1 is fixed (below).

## Slices

| Slice | Commit | What changed |
| --- | --- | --- |
| 1. reads | a299119 | `factory api <path>` calls `hub::respond`; `hub::act_as_the_person` is shared with `serve` |
| 2. actions | 895ebea | `actions::perform` and `actions::too_long` split out of the hub's path; `factory api --do <action>` |
| 3. docs | 3141f5b | `docs/DESIGN.md` sections 11 and 12, `README.md` command table, `api --help` |

`api` is handled before the `--run` check and the skill install, so an agent's
`--do` always gets the JSON refusal and a read installs nothing.

## Tests

Each slice's tests were run and failed before its code (`unrecognized
subcommand 'api'`; for slice 2, exit 2 on `--do`).

- `tests/cli_flow.rs`: `api_reads_work_with_no_hub_and_leave_nothing`,
  `api_reads_refuse_as_the_hub_does`,
  `api_reads_do_not_depend_on_the_directory`,
  `api_actions_refuse_what_the_page_would`, `api_actions_are_for_a_person`.
- `tests/cycle.rs`: `api_reads_answer_as_the_hub_does` (real hub, every read
  path and four refusals), `api_actions_do_what_the_page_does` (two factories,
  one acted on by page and one by command), and in
  `the_factory_updates_itself_and_goes_back_when_it_must` a check that
  `--do update` returns while the update it started is still building.

tmux was present: the parity tests ran and did not skip.

## Proof

Run in the ticket worktree on 3141f5b:

```
$ cargo run -q --locked -- api --help        # shows [PATH], --do <ACTION>, both forms
$ cargo run -q --locked -- specs preview sdlc-factory   # exit 0
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

## Follow-up (not part of this ticket)

In a fresh worktree, four committed files under `docs/sdlc/t-1/` show as
modified: the `factory scrub` clean filter rewrites paths that were committed
unscrubbed. They were left unstaged.

## Rework: finding v1 (run q-0037-r1)

**Cause.** `load_factory_spec` reads a bare name as a file when one of that name
is in the current directory. The reads passed it team names that are not user
input: the bundled names for `/api/projects`, and each instance's recorded
`builtin:<name>`, stripped of its prefix, for `/api/agents`. The command hid
this only for an absolute `FACTORY_HOME`, by changing directory, so it differed
from a hub started beside such a file.

**Fix** (dc936b7). `builtin:<name>` is always a team name (user spec of that
name, else the bundled one), never a file. The listed bundled teams and the
recorded team are passed in that form. A bare name or path given by a person is
read as before. The command still changes directory for an absolute home, so a
relative path written in a user's team spec is not read from the caller's.

**Same cause, one action.** `--do project` with `to: start` passed the recorded
team the same way and failed beside such a file. The same fix covers it.

**Tests**, failing before the fix:

- `api_reads_take_a_team_name_for_a_team_beside_a_file_of_that_name`
  (`tests/cycle.rs`): a real hub started beside the file; the command with an
  absolute home, a relative home, and a relative home from a sibling folder.
- `api_reads_do_not_depend_on_the_directory` (`tests/cli_flow.rs`): now also a
  relative home.
- `api_starts_a_project_beside_a_file_named_like_its_team` (`tests/cycle.rs`).

**Proof** on dc936b7:

```
$ python3 docs/sdlc/t-5/evidence/probe.py
AC13 relative equal True
AC2 absolute equal True
$ factory specs preview sdlc-factory      # exit 0, scratch homes
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

**Follow-up (not part of this ticket).** A team name a person types, to `up` or
in an `add-project` body (or left out there), is still read as a file when one
of that name is where the process runs. That is the existing rule for `up`.
