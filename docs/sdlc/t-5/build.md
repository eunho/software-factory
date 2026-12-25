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

## Rework: finding v2 (run q-0039-r1)

**Cause.** A relative `path:` agent in a user's team spec was resolved from the
folder of whichever process asked. A hub started beside that folder found the
agent. The command, which leaves the caller's folder for an absolute
`FACTORY_HOME` and stays in it for a relative one, did not.

**Fix** (8338ee7). A recorded team reads those paths from the project's folder
(`instance.json`'s `cwd`), the stable base every caller agrees on
(`LoadedFactory::read_agents_from`). The hub, `factory api`, and the settings
overlay get it through `team::resolved`.

**Same cause, one action.** Starting a stopped project (`--do project` with
`to: start`, or the page) went through `up`, which read the path from the
calling process's folder. Starts made for a project (`projects::start_team`)
now read it from the project's folder. `factory up` is unchanged.

**Behavior change.** A hub no longer reads a recorded team's relative agent
path from its own start folder. An agent placed there, outside the project, is
no longer found.

**Tests** (`tests/cycle.rs`, real tmux), both failing before the fix:

- `api_reads_a_relative_agent_from_the_project_folder_as_the_hub_does`: a real
  hub with a decoy of the same name in its folder; the command from the project,
  its sibling, and the hub's folder, with absolute and relative homes.
- `api_starts_a_project_whose_agent_is_named_from_its_folder`.

**Proof** on 8338ee7:

```
$ python3 docs/sdlc/t-5/evidence/q-0038/team.py
AC13 equal True
AC2 equal True
$ python3 docs/sdlc/t-5/evidence/probe.py
AC13 relative equal True
AC2 absolute equal True
$ factory specs preview sdlc-factory      # Validation: ok, scratch homes
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

**Follow-up (not part of this ticket).** `factory up --cwd <project>` run from
another folder still reads a relative agent path from that folder, while the
record it leaves is read from the project. They agree when `up` runs in the
project's folder.

## Rework: finding v3 (run q-0042-r1)

**Cause.** With a relative `FACTORY_HOME`, a user's team file was recorded as a
relative path (`instance.json`'s `spec_ref`), so each caller read it from its
own folder.

**Fix**, as answered (answer 1, q-0041). `util::factory_home` returns an
absolute path, so `up` records the team file's absolute path. A path given to
`up` was already made absolute. `factory api` reads now always leave the
caller's folder, since the home is never relative. Records written earlier with
a relative path are not handled: a known limit in `docs/DESIGN.md`, and AC2 and
AC13 are narrowed to match.

**Test** (`tests/cycle.rs`, real tmux), failing before the fix:
`a_relative_home_leaves_a_record_every_caller_reads_alike`.

**Proof** on the fix commit:

```
$ python3 -u docs/sdlc/t-5/evidence/q-0040/manifest.py
AC13 equal True
AC2 equal True
$ python3 docs/sdlc/t-5/evidence/q-0038/team.py
AC13 equal True
AC2 equal True
$ python3 docs/sdlc/t-5/evidence/probe.py
AC13 relative equal True
AC2 absolute equal True
$ factory specs preview sdlc-factory      # Validation: ok, scratch homes
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

**Not checked.** Whether a seat that inherits a relative `FACTORY_HOME` in its
environment, and runs in another folder, finds the same home. This change does
not rewrite the variable.

## Rework: finding v4 (run q-0045-r1)

**Cause.** A relative `FACTORY_HOME` such as `../records` was made absolute but
kept its `..`, so the team paths that `/api/projects` lists were spelled
through the caller's folder.

**Fix** (a385303). At the source, as answer 1 asked: `util::factory_home` returns
a path without `..`. The folder before a `..` is resolved first, so a link
there is followed as the file system follows it. A home that is not there yet
is still read as empty. A home named without `..` keeps its spelling.

**Tests**, failing before the fix:

- `api_reads_name_a_users_team_file_alike_from_every_folder`
  (`tests/cycle.rs`): a user's team, a real hub, and two sibling callers with
  `../factory-home`.
- `a_parent_is_followed_as_the_file_system_follows_it` (`src/util.rs`, new with
  the function): a link, an absent folder, and a path without `..`.

**Proof** on a385303:

```
$ python3 -u docs/sdlc/t-5/evidence/q-0044/projects.py
AC13 identical environment and arguments, child == sibling True
AC2 hub == child True
AC13 root == child True
$ python3 -u docs/sdlc/t-5/evidence/q-0040/manifest.py    # AC13 and AC2 True
$ python3 docs/sdlc/t-5/evidence/q-0038/team.py           # AC13 and AC2 True
$ python3 docs/sdlc/t-5/evidence/probe.py                 # AC13 and AC2 True
$ cargo run -q --locked -- specs preview sdlc-factory     # exit 0
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

**Note.** A hub given an absolute home through a link, and a caller that names
the same home relative to a folder, spell it differently: the first keeps the
name it was given, the second starts from the folder's real name.

## Rework: finding v4, reopened (run q-0047-r1)

**Cause.** A relative `FACTORY_HOME` can name a link in the caller's folder
(`records` pointing at one shared home). The earlier fix resolved a link only
before a `..`, so the home, and every path an answer builds from it, kept the
spelling of the caller's folder.

**Fix** (5d86473). At the source, as answer 1 asked: `util::factory_home` also
resolves the links of a relative value once the folder is there. That covers
the team paths in `/api/projects` and any other path taken from the home, such
as one in an error message. An absolute value, the default included, keeps its
spelling, and a folder that is not there yet is left by its name. Verify
suggested resolving the manifest path in the team listing instead; that would
also change what `specs list` prints for an absolute home behind a link.

**Test**, failing before the fix:
`api_reads_name_a_users_team_file_alike_from_every_folder` (`tests/cycle.rs`)
now also names the home through a link in each caller's folder.

**Proof** on 5d86473:

```
$ python3 -u docs/sdlc/t-5/evidence/q-0046/links.py
AC13 identical environment and arguments, child == sibling True
AC2 hub == child True
AC13 root == child True
$ python3 -u docs/sdlc/t-5/evidence/q-0044/projects.py    # AC13 and AC2 True
$ python3 -u docs/sdlc/t-5/evidence/q-0040/manifest.py    # AC13 and AC2 True
$ python3 docs/sdlc/t-5/evidence/q-0038/team.py           # AC13 and AC2 True
$ python3 docs/sdlc/t-5/evidence/probe.py                 # AC13 and AC2 True
$ cargo run -q --locked -- specs preview sdlc-factory     # exit 0, scratch homes
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```

**Not covered.** A hub and a caller given different values of `FACTORY_HOME`,
one of them an absolute name through a link, can still spell the same file two
ways.

## Rework: answer 3, finding v4 (run q-0050-r1)

**Direction.** Answer 3 (q-0049): no relative factory home at all. It replaces
answer 1 where they differ.

**Change.**

- `util::factory_home` refuses a relative `FACTORY_HOME` and asks for an
  absolute path. An absolute value and the default are used as given.
- Removed the relative-home handling added since answer 1 (making the home
  absolute, following `..` and links) and its tests:
  `a_parent_is_followed_as_the_file_system_follows_it`,
  `api_reads_name_a_users_team_file_alike_from_every_folder`,
  `a_relative_home_leaves_a_record_every_caller_reads_alike`, and the
  relative-home callers in three other tests, which keep their other checks.
- `docs/DESIGN.md`, `README.md`, and AC2 and AC13 in `spec.md` say the home is
  absolute. Another spelling of the same path is recorded as a known limit.

v4 is closed: its fixture names the home relatively, which is now refused, and
a second spelling of one path is the known limit above. The earlier probes
under `evidence/` that set a relative home now stop at the refusal.

**Test**, failing before the change: `a_relative_factory_home_is_refused`
(`tests/cli_flow.rs`).

**Proof.**

```
$ factory gate T-5
gate lint       pass  exit=0 cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
gate test       pass  exit=0 cargo test --locked
gate: pass
```
