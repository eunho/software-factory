# Plan: T-22

Slice 4 (check files) and what other parts say about check files no longer hold: a
person had them removed after they were built (`answers.md`, answer 5).

## Approach

Two new modules, one new command, two actions, one API read, and the page. No new
dependency. The spec can be built as written; the readings are below. Checked by
reading the code on the base (`979e773`), not by a prototype.

- `src/merging.rs`: the choice, what is in effect, the cases, the approval, the merge
  step, and the marks. `src/checkfiles.rs`: which files are check files (A7).
- **Ship runs first, as today**: it opens the pull request, takes in the base, and
  calls `factory merge`. When a person is needed, the step says so and ship ends with
  `status: blocked`, `next: human`, and no questions. The router then asks. The
  approval starts a new ship run.
- **"Proven" stays the clearance.** `ship-check` and the merge step both write
  `cleared.json`. It gets one optional field, `person`: absent (written by the
  earlier version), `true` (a person was needed), or `false` (the merge was allowed).
  The router's question, the restart of ship, and the marks all read it, so no
  second state machine is needed.
- **The question is decided in `proof::check`**, which `advance`, `route`, and the
  check before a claim share. So a queued ship run also stops being due when the
  choice changes.
- **An approval is also an answer.** "Merge it" writes the approval, then an answer
  file through the code of `append_answer_to`. That closes the question, resets the
  tries (A13), wakes ship, and survives a crash, all as an answer does today.

### Records, all under `instances/<i>/`

| File | Holds |
| --- | --- |
| `merging.json` | the person's choice (`ask` or `proven`) and when. No file: no choice |
| `merge.lock` | held by the merge step, and by a change of the choice |
| `merges/<ticket>/risk.json` | every risk a finished phase pushed: value, phase, run, commit, time |
| `merges/<ticket>/approvals.json` | person, time, commit, question |
| `merges/<ticket>/step.json` | a merge whose end is not known yet: commit, base, process group and when it started, why it was allowed, and the proof |
| `merges/<ticket>/merged.json` | the mark: `approved`, `alone`, or `outside`, both commits, and a copy of the proof |

### Locks

Always in this order: `merge.lock`, ticket lock, queue lock.

- The gate can take long, so the merge step runs it before it takes `merge.lock`.
- The step holds `merge.lock` and the ticket lock from its last check until the merge
  is recorded. So no answer, choice, or question can come in between (A15, A17). The
  dispatcher can wait for that ticket for about 75 seconds in the worst case.
- Custody is checked under the queue lock right before `step.json` is written. The
  queue lock is not held while the command runs.
- `advance` never takes `merge.lock`: once it has the ticket lock, no live step works
  on that ticket.

### Traps found in the code

- `basis()` hashes the whole `ProjectConfig`. `check_files` must be an `Option` that is
  left out when absent, or every queued item is replaced after the update.
- `ticket_config` gives the defaults, and so `auto`, when the base has no file. What is
  in effect must come from `gate::policy_at_base`, which tells "no file" from "file".
- `ship_check` reads `answers_consumed` as the agent wrote it. The merge step must use
  `settle_acknowledged`, as the router does, or an unread answer passes (A17).
- `settle_answer` copies the `head` of a closed question to `accepted_head`, which
  accepts edits outside triage's lane. Keep the commit asked about in a new optional
  field of `QueueItem`, `merge`, which also marks the item as a merge question.
- `append_answer_to` closes every open question when none is named. A factory answer
  without a question must be refused while a merge question is open (A12).
- An answer file is told apart by a mark anywhere in its text. For the latest answer of
  a person, look only at the lines before the text.
- When a route goes from a person to a step without an answer, only a `hold` closes the
  open question. A16 needs its own closing, for items with `merge` only.
- A ship item that ship blocked instead of completing suppresses the new run, unless an
  answer is pending. Treat it as superseded when ship is due again (A16).
- The contract lets a blocked phase run again only after an answer. A16 therefore needs
  a `Factory route: ship is due ...` line (`due_line`).
- `source()` in `update.rs` says "not ours" also when the base cannot be read. For A5
  that must be "cannot tell".
- `landed()` sees only merge commits and fast-forwards. A18 also needs squash and
  rebase: walk the base's first-parent line from the cleared base, oldest first, to the
  first commit that holds the head's code on the ticket's paths, and check it with
  `faithful_squash`.
- `branch::own_session` cuts the terminal off, so a prompt cannot wait there. `gate.rs`
  already has the safe way to stop a process group a dead owner left behind: compare
  the start time, then `stop_group`.
- The lead is nudged for each question. Not for this one: it may not answer it.

### How the spec is read

- A file that does not have `gates.merge` says `auto`: that is the documented default
  and what the config reader fills in. No file, or one that cannot be read, asks.
- "Once per commit" means one open question per commit. After a text answer ship runs,
  and if the merge still needs a person, the same commit is asked about again.
- The person's own choice "proven" applies to tickets for the project's repository. A
  ticket for another one follows that file; "ask" applies to both.
- "Tries used up" counts triage and the six phases, the ship run at work included.
- The change is the diff from the merge base to the commit. For a proven commit that is
  the current base. While a question waits, the base may move on, and others' work must
  not count as the ticket's.
- The mark `outside` is for a merge without an approval, as its words say. When a
  person approved that code and it was then merged by hand, the page names the approval
  and says that the merge step did not do it.
- A blocked ship status that has questions of its own, though a person was needed for the
  merge: while a case holds, the merge card shows them too. When none holds any more, the
  ticket waits for that other reason and is not touched.
- If the code changed while the question waited, the ticket goes to verify by the rule of
  today, and the question closes.
- Records of the earlier version: a blocked ship with a clearance without `person` is
  asked about with the new card. A ticket closed on such a clearance gets no mark (A22).

### With T-18 and T-20

T-18 is at verify and T-20 at build; both change `proof.rs`, `sdlc.rs`, `queue.rs`, the
page, `docs/DESIGN.md`, and `tests/cycle.rs`. If one has landed when build starts, merge
the base before slice 1.

- T-18: its `no-judge` hold wins over a merge question. Take the harness for the proof
  from the run record, which both versions have.
- T-20: `Human` needs a `why`; add one variant for the merge, with a fixed sentence. The
  card's `merge` object goes into its `/api/questions` as well. Build it in one function,
  so that either order of landing works.

## Slices

Name every new Rust test `merging_...` or `checkfiles_...`. Each slice ends with its
check and `cargo fmt --check` passing, committed and pushed. Tests in `tests/cycle.rs`
use the real CLI, a bare remote, and stand-in merge commands.

### Slice 1: a person's choice is kept and shown

- Criteria: A3, A4, A5; the data of A2
- Changes:
  - `merging.rs`: `choose`, `in_effect` (what, by a person or the file, when, and why
    when it falls back to asking), and `view` for a project.
  - `actions.rs`: `merging` with `project` and `to`. `choose` itself also refuses an
    agent's process. One event, `merging-changed`, with project and choice.
  - `update.rs`: one function that says whether a commit is the factory's source.
  - `projects.rs`: `merging` in each project of `/api/projects`.
- Tests: `human`, `auto`, another value, no field, no file, broken JSON, a broken
  choice; a push to the branch, an edit of the checkout, and a merged edit of the file
  change nothing; a seat, a run, and a page without the key; the factory's own
  repository by choice and by file; `file` removes the choice.
- Check: `cargo test --locked merging_` -> pass, more than 0 run
- Risk / rollback: nothing reads the choice yet. Revert the commit.

### Slice 2: only the merge step merges, and it keeps to the choice

- Criteria: A14, A15, A17, A18; of A6 the case "Every merge"
- Changes:
  - `cli.rs`: `factory merge <ticket> -- <command>`. Exit 0: merged, now or before. 3: a
    person is needed. 1: anything else, with what to do next. `--json` gives the same.
  - `sdlc.rs`: split `ship_check` into the part both share (caller, gate, locks, proof)
    and what follows. `ship-check` exits 0 when proven, and says whether a person is
    needed and why. Its text no longer tells anyone to merge.
  - The step: settle an earlier `step.json`, check, write `step.json`, run the command
    (own session, no input, output passed through, `GIT_TERMINAL_PROMPT=0` and
    `GH_PROMPT_DISABLED=1`, 60 seconds, then the whole group is stopped). Then fetch and
    read the base, again for up to 10 seconds, and record. `FACTORY_MERGE_SECONDS` can
    only shorten the limit.
  - `advance` settles a `step.json` it finds: wait for its group until the limit, stop
    it, read the base. Base not readable: the record stays, and nothing runs.
  - `choose` takes `merge.lock`, waits up to 3 minutes, stops a command whose owner
    died, and names the tickets whose merge ran while it waited. If it cannot get the
    lock, nothing is changed and it says so.
- Tests: merge commit, fast-forward push, squash, rebase; a refused merge; a command
  that merges and fails; one that never ends and has a child; a killed step whose
  command goes on; an unreachable base after the command; a choice during a waiting
  command; an unread answer, one that `status.json` falsely claims to have read,
  another open question; a caller that is not ship's open run.
- Check: `cargo test --locked merging_`, then
  `cargo test --locked --test cycle ship` -> pass, more than 0 run in each
- Risk / rollback: the riskiest slice. A wrong "not merged" could merge twice, so the
  step always looks at the base before it runs a command. Revert the commit.

### Slice 3: a recorded risk and the other cases ask first

- Criteria: A6 without check files, A8
- Changes:
  - `advance` keeps the risk where it accepts a finished result, after the scope check,
    next to `record_verdict`. A value that is not one of the three is kept as such.
  - `merging::cases`: a list of kind and what it is about (paths, risk, phase). An error
    while a case is decided gives "Cannot tell" and does not hide the others.
  - The route's reason and all event texts name the kinds only, never a path or a value.
- Tests: one for each case with every other case absent, and one with none. High, then
  low, then missing; a risk of a failed phase; `none` and a number as risk; tries after
  a person's answer, after the lead's, and with failed starts; a deleted and a renamed
  protected file; a broken `risk.json`; a ticket for another repository.
- Check: `cargo test --locked merging_` -> pass
- Risk / rollback: a case that never holds merges what should ask. Hence each alone.
  Revert the commit.

### Slice 4: a change of what the checks run asks first

- Criteria: A7
- Changes, `checkfiles.rs`:
  - Text to follow: the `typecheck`, `lint`, and `test` commands; the files they name that
    are scripts (shebang, executable, script extension), make or just files; and the
    `scripts` of every `package.json` when npm, pnpm, yarn, or bun is used. All read at
    the base, until nothing new turns up.
  - A word names a file when it is a path of the base or of the change, seen from the
    root, from the file's own folder, or from a folder named in the same text. `./`, and a
    leading variable or `$(...)/`, are dropped. A folder or a pattern names no file.
  - Known programs with their files, in any folder and without regard to case, since
    macOS would find `cargo.toml` too: the spec's list, and what the known lint and test
    tools read. Shells, `env`, `timeout`, `npx`, `uv run`, and the like are looked
    through to the program behind them. An unknown cargo subcommand is unknown.
  - An unknown program in a command, a package script, a shell script, or a make or just
    recipe is "Cannot tell", unless `check_files` is there. The project's `view` names
    the program. What a script in another language starts is not read: a known limit.
  - Keep the result per repository and base commit, since the page asks often.
- Tests: every command `detect_commands` can write and this repository's own are known; a
  script that names a script; `cd web && sh check.sh`; `. "$DIR/lib.sh"`; a script the
  command names but only the branch has; a branch that shortens a script; a new
  `clippy.toml` in a subfolder; `package.json` in a repository that checks only with
  cargo is no check file; a changed test is none; an unknown program with and without
  `check_files`; an earlier green gate and a queued item stay valid.
- Check: `cargo test --locked checkfiles_` -> pass, more than 0 run
- Risk / rollback: too narrow merges, too wide asks. In doubt it asks, and the page says
  why. Revert the commit.

### Slice 5: the factory asks, and "Merge it" approves

- Criteria: A9, A10, A11, A12, A13, A16; A1 up to the merge
- Changes:
  - `proof.rs`: for a ship status that is blocked, or running without a live run, with a
    clearance that has or needs `person`: a pending answer or a landed merge goes to
    ship; a case without an approval asks; none goes to ship. Share the rule "same code
    plus a clean merge of the base" with `missing_verdict`.
  - `sdlc.rs`: the question's `basis` is made from the cleared commit alone, so other
    cases keep the same question. Write the brief again when the cases change.
  - `actions.rs`: `approve-merge`. As with `answer`, advance first, then under the ticket
    lock check question, ticket, and commit. The answer it writes names no person, since
    ship copies answers to the branch; the name is in `approvals.json` only.
  - `dashboard.rs`: `merge` in `/api/ticket`: question, commit, cases, proof, number of
    open minor findings, whether an approval no longer covers the code, and the pull
    request from a new `status.json` field, `pull_request`, only when it is `https://`.
- Tests: A1 from define to the closed ticket with a low risk. Approve, then a moved base,
  a base that conflicts, and new code. Every refusal of A12, each with all records
  unchanged. A text answer, then the same commit asked again. A change of the choice and
  of the file with tickets that wait for "Every merge" only, for more, and for something
  else. A crash between approval and answer. A waiting ticket of the earlier version. A
  marker in title, summary, finding, and question that is in no event, queue summary, or
  outcome.
- Check: `cargo test --locked merging_`, then
  `cargo test --locked --test cycle question` -> pass, more than 0 run in each
- Risk / rollback: a ticket that waits with no question, or ship started over and over.
  The attempt cap ends the second. Revert the commit.

### Slice 6: a merge without a person leaves its mark

- Criteria: A21, A22; the data of A19 and A20
- Changes:
  - The step writes `merged.json` when it records a merge, from the copy of the proof in
    `step.json`. When ship closes a ticket that has none, `advance` writes one: approved,
    `outside`, or, for a clearance of the earlier version, none.
  - `GET /api/merged`: the marks `alone` and `outside` of all projects, newest first, with
    the title. Add it to `api_reads_answer_as_the_hub_does`.
  - One event per merge: ticket, and "approved" or "without a person".
- Tests: each mark; the mark after each case of A18; a changed choice, file, and later
  runs leave the proof as it was; a never proven merge goes to a person.
- Check: `cargo test --locked merging_`, then
  `cargo test --locked --test cycle api_` -> pass, more than 0 run in each
- Risk / rollback: a wrong mark, never a wrong merge. Revert the commit.

### Slice 7: the page shows it

- Criteria: A2, A19, A20; the page's part of A1, A9, and A10
- Changes, `app.js`, `app.css`:
  - Projects: the setting with three choices, what is in effect and since when, the cases
    that ask anyway, and the unknown program. While a merge is waited for it says so;
    then it names the ticket. Locked: the same without controls.
  - The merge card, in Needs you and on the ticket: cases with what they are about,
    commit, pull request, proof, minor findings, "Merge it", and the text field with the
    note that text does not approve.
  - The ticket's mark with its proof, and the list on Home, eight and then all.
  - Text by agents only as text nodes. New data is part of what `refresh()` compares.
- Harness: copy `docs/sdlc/t-17/evidence/page.mjs` (or T-20's, if that landed) to
  `docs/sdlc/t-22/evidence/` and keep its checks. Add checks named by criterion, and A1
  and A10 against a real hub with a temporary home and a bare remote.
- Check: `cargo build --locked && node docs/sdlc/t-22/evidence/page.mjs src/web target/debug/factory`
  -> exit 0, no line that is not `ok`, and at least one line for each criterion above
- Risk / rollback: an approval for a commit the person did not see. The button sends the
  drawn commit and question, and both are checked. Revert the commit.

### Slice 8: guidance and documents

- Criteria: A23, A24
- Changes:
  - `factory-ship` and the ship role: `factory merge`, tied to the commit where the forge
    can (`gh pr merge --match-head-commit`), what each exit code means, and that ship
    writes no question when only the merge needs a person.
  - `factory-define`, `factory-verify`, `factory-review`: record `risk`. The contract:
    `risk`, `pull_request`, `check_files`, clearance, human gates. `factory-sdlc`,
    `factory-human`, `factory-git`, and the lead role: only a person approves a merge, and
    only with the button or the action.
  - `README.md`, and in `docs/DESIGN.md`: module map, home layout, config, `status.json`,
    router, clearance, closure, answers, actions, HTTP reads, CLI, invariants, tests, and
    known limits.
  - Go through A24's list and add the tests that are missing.
- Check: `grep -rln "factory merge" skills/factory-ship skills/factory-git skills/factory-sdlc-contract specs/agents/ship README.md docs/DESIGN.md`
  -> all six places; then the gate commands
- Risk / rollback: text only. Revert the commit.

## Verification surface

- A built `factory` with its own `FACTORY_HOME`, repository, bare remote, port, and
  `TMUX_TMPDIR`. `factory api` shows and changes everything without a hub.
- A15 and A18: `factory merge T-1 -- sh -c '...'`, with a script that waits for a file,
  merges and then fails, or never ends.
- The page: the harness of slice 7, in headless Chrome, locked and unlocked.
- Never change a choice, approve, or merge in the operator's running factory.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`
- `cargo run -- specs preview sdlc-factory`

## Follow-ups

- T-23 reads `merged.json`, `approvals.json`, and the factory's own-source check.
- A squash merge by hand while the question waits is not noticed until the person answers.
  Ship then finds it merged. To be named under Known limits.
