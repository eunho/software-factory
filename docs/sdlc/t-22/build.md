# Build: T-22

All eight slices of `plan.md` were built, one commit each. Slice 4 (check files) was then
removed on a person's word. `origin/main` with T-18, T-20 and T-24 is merged in. v5, v6 and v7 are fixed,
r2, r3, r4 and r5 after them, then r7, and now r8 and r9.

## Thirteenth run: r8 and r9 are fixed by simpler rules

A person allowed this run and named its scope (`answers.md`, answer 11). Main is still at `b706f98`,
which this branch contains. The fixes are commit `cb963e9`. The new tests were seen red first.

- **r8**: a push starts only as a direct `git push` in the form allowed before. Any other command is
  refused before the start when `push` or `send-pack` is written in it, whatever the options
  (`merging::writes_push`). Quotes, backslashes and line breaks are taken out first, so a word split over
  two lines is found too. The scan for forcing options is gone. `gh pr merge` keeps its own rule.
  Tests: `merging_step_never_starts_a_push_that_could_force`, where the recorder shows that nothing
  started for five shell scripts, three of them with line continuations, and that the direct push does
  start; and more cases in `merging_commands_must_name_the_checked_commit`.
- **r9**: `proof::landing` no longer stops at the first commit that matches. One match says the ticket
  came; then the base itself must hold the checked content on every path the ticket's commits touched,
  and the last commit there that touched one is recorded. Otherwise the merge is altered and a person is
  asked. Closure refuses a `merged_sha` when one of these paths changed on the base after it. The one
  exception is the commit the merge step itself recorded: it was judged at the end, so a later change
  by others does not undo it.
  Tests: `merging_step_takes_a_rebase_that_cleaned_up_after_itself` with the feature-first order, clean and
  altered, the mark, the retry, a later change by others, and closure on the commit that matched on the
  way; and `merging_outside_the_step_closes_only_on_the_end_of_the_replay`.

Changed in existing tests, as answer 11 says: the inline shell push that
`merging_commands_must_name_the_checked_commit` allowed is now refused, and the helper `merge_step` runs
its script from a file. Nothing else was relaxed. `docs/DESIGN.md` says both rules.

Run on the tree of `cb963e9` (`evidence/q362-gate.log`), the test programs side by side:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `specs preview sdlc-factory`: exit 0.
- Library 188 passed, `cycle` 235 in three parts, `machines` 18; none failed or ignored.
- `cli_flow`: 11 of 12 passed in that run. `api_reads_refuse_as_the_hub_does` could not start a program
  ("No such file or directory"). The likely cause is that other cargo commands ran at that moment
  and replaced the built binary; this was not proven. Run again alone, all 12 passed.

Not run: one plain `cargo test --locked` over everything, the page drivers (the fixes do not touch the page),
review's own probes, and a merge on a real forge.

Limits, for the judges:

- The word counts wherever it stands. A merge command for a repository whose name holds `push`, other
  than `gh pr merge`, is refused too and has to go into a script file.
- When others change one of the ticket's paths after a squash or rebase, before the factory has read the
  base, a person is asked though nothing may be wrong. This is under Known limits.

## Twelfth run: main with T-26 is merged in, and r7 and r8 are fixed

A person allowed this run and named its scope (`answers.md`, answer 10).

**The merge**, commit `8258505`, contains main at `b706f98`. Nothing conflicted.

**The fixes**, commit `04eaf7d`. Each test was seen red first.

- **r7**: `proof::landing` looked only at commits on the base that touch the paths of the net change, and
  stopped at the first one with the right content. It now follows every path the ticket's commits touched
  (`branch::touched_paths`), and looks on when a commit holds more than the ticket. It reports an altered
  merge only when no commit there holds just the ticket. Closure measures from the same paths.
  This is also stricter: a rebase that keeps a temporary file the branch had removed was taken for
  faithful when that file came in a commit of its own. It is refused now.
  Test: `merging_step_takes_a_rebase_that_cleaned_up_after_itself`. The command passes, or fails after its
  push; the mark, the retry and closure are checked. Two altered replays stay refused: an added file, and
  a temporary file left behind.
- **r8**: `git push` may have only the options in `PUSH_OPTIONS` (output, `--atomic`, the hook switch);
  every other one is refused before the start. A forced or deleting push written out in another command
  (`sh -c`, `env`, a git alias on the command line) is refused too.
  Tests: `merging_step_never_starts_a_push_that_could_force`, where a recorder named `git` shows that
  nothing was started, and that the allowed push is; and more cases in
  `merging_commands_must_name_the_checked_commit`.

`docs/DESIGN.md` says both. No existing check was changed.

Run on the tree of `04eaf7d` (`evidence/q356-gate.log`):

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `specs preview sdlc-factory`: exit 0.
- All test programs, `cycle` in three parts: library 188 passed, `cli_flow` 12, `cycle` 234,
  `machines` 18; none failed or ignored.

Not run: `page.mjs` and the other page drivers (the fixes do not touch the page), review's own probes,
and a merge on a real forge.

Limits, for the judges:

- When someone else changes, between the clearance and the rebase, a file the ticket touched only for a
  while, the merge counts as altered and a person is asked, though nothing is wrong.
- As before, a commit that lands after the ticket's code is complete counts as somebody else's push. That
  holds too for something added to the last replayed commit when that commit has only the ticket's notes.
- As before, what a script calls without writing it out is not seen.

What follows is the record of the earlier runs.

## Eleventh run: r2, r3, r4 and r5 are fixed

A person allowed this run and named its scope (`answers.md`, answer 8). Main is still at `f42352a`,
which this branch contains. The fixes are commit `7642048`. Each test was seen red first.

- **r2**: after the proof and before the start, `merging::names_commit` refuses a command that is not
  about the checked commit. `git push` must push `<commit>:refs/heads/<base>` (or `<commit>:<base>`)
  and nothing else. `gh pr merge` needs `--match-head-commit <commit>`. Any other command must name that
  commit in full, and no other. The refusal says what to write.
  Tests: `merging_step_starts_only_a_command_for_the_checked_commit` (a push of an older commit that
  would go through leaves the remote as it is) and `merging_commands_must_name_the_checked_commit`.
- **r3**: the three `git diff` comparisons in `src/branch.rs` use `--ignore-submodules=none`, so scope,
  cases, approval, gate reuse and landing all count submodules.
  Tests: `merging_never_reaches_a_hidden_change_of_a_protected_submodule` (stopped at build) and
  `merging_sees_a_submodule_the_repository_hides` (the merge decision and the comparisons).
- **r4**: when ship is blocked with a question of its own, that question is asked, whatever approval
  exists. This also holds after ship took in a new base, and when the merge itself still needs a person:
  the merge question then comes after the answer. Before, the merge card stood in for both, and "Merge it"
  settled both. A block written by the earlier version still gets the merge card.
  Test: `merging_approval_leaves_a_later_question_of_ship_open`, in four orders.
- **r5**: an approval that counts but does not cover the commit is a case of its own, `changed`, so the
  merge asks whatever happened to the tries. One from before a cancellation is not. Approvals that
  cannot be read are "cannot tell".
  Test: `merging_asks_again_when_the_code_changed_after_an_approval`, the whole way with automatic merging.
- **r6** (minor) is one line under Known limits in `docs/DESIGN.md`, as the answer says. It stays open.

`docs/DESIGN.md` and the ship skill say this. The page has words for the new case.

Changed in existing tests: `merge_step` hands its script the pushed commit as `$1`, and the scripts merge
that instead of `origin/t-1`, because a command that names no commit is refused now. `page.mjs` does the
same. Their checks are the same as before.

Run on the tree of `7642048` (`evidence/q338-gate.log`, `evidence/q338-page.log`):

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `specs preview sdlc-factory`: exit 0.
- All test programs, side by side, `cycle` in three parts: library 187 passed, `cli_flow` 12,
  `cycle` 219, `machines` 18; none failed or ignored.
- `page.mjs` in headless Chrome: 68 checks, none failed. It has no check for the words of the new case.

Not run: a merge on a real forge, review's own probes, and the page drivers of T-18, T-20 and T-24.

Limit: the factory does not look at what a script does beyond the commit it names, so a wrapper that
names the right commit and pushes something else is not caught before it runs.

What follows is the record of the earlier runs.

## Tenth run: blocked, no product code changed

r2, r3, r4 and r5 need a build that nobody has allowed. Answer 7 (`answers.md`) allows one build for v5,
v6 and v7 only, and `df7cd75` used it. The other build it allows may only merge main, and main is still
at `f42352a`, which this branch contains. The ticket is high risk, so the question is in `status.json` (`b3`).

Causes, from reading the code at `72e5409`; review's probes and the tests were not run again:

- **r2**: `merging::run` starts the command as ship wrote it. Nothing compares the commit it names with
  the one that was proven; the base is read only afterwards.
- **r3**: `branch::changed_paths` runs `git diff` without `--ignore-submodules=none`, so a repository's
  `ignore = all` hides the change. `branch::same_paths` and `branch::code_equivalent` run `git diff`
  without it too, so scope, gate reuse and the landing check need the same change.
- **r4**: `proof::merge_route` leaves ship's own questions alone only when no approval covers the commit.
  With one, it takes the older clearance as the reason for the block and makes ship due again.
- **r5**: `merging::judge` drops an approval that does not cover the new code and keeps no trace of it.
  `needs_person` wants a case, and the approval has reset the tries, so none may be left.
- **r6** (minor): `src/merging.rs` calls `gate::stop_group` and `branch::own_session`, which exist on Unix only.

Proposed fix, if allowed, each part with a test seen red first:

- r2: refuse before the start unless the command is tied to the proven commit: `git push` pushes exactly
  that commit to the base, `gh pr merge` has `--match-head-commit` with it, and any other command names
  it in full. The ship skill says so. A test checks that the remote is unchanged after a refusal.
- r3: `--ignore-submodules=none` in all three comparisons, and a test with a protected submodule.
- r4: an approval ends only the wait for the merge it was given for; a question ship asks later stays
  open. Tests for both orders, before and after a new `ship-check`.
- r5: a standing approval that does not cover the commit is itself a reason to ask. One from before a
  cancellation is not. A test of the whole way with automatic merging.
- r6: one line under Known limits.

When the ticket's worktree was brought to the pushed head, uncommitted edits of an earlier run to
`decisions.tsv`, `status.json` and `verify.md` in it were dropped unread. Its untracked `q245` logs and
`verify-case.py` are still there and are not committed.

What follows is the record of the earlier runs.

## Ninth run: main with T-24 is merged in, and v5, v6 and v7 are fixed

A person allowed this run and named its scope (`answers.md`, answer 7).

**The merge**, commit `0dc25f0`, contains main at `f42352a`. Four files conflicted, and all keep both
sides: `docs/DESIGN.md`, `src/actions.rs`, `src/runner.rs`, `tests/cycle.rs`. In `src/runner.rs` the lead
is started and told after a pause as T-24 does it, and still not for a question whether to merge.
All tests passed on the merged tree before the fixes (library 185, `cli_flow` 12, `cycle` 212, `machines` 18).

**The fixes**, commit `df7cd75`. Each test was seen red first: the merge command ran.

- **v5**: `sdlc::with_ship_facts` counts the answer files with `tickets::reconcile_answers`, under the
  ticket lock, before the merge step decides. Saved answers that cannot be read are now an error,
  not "none"; this also holds for `advance` and for writing an answer.
  Test: `merging_step_counts_an_answer_a_crash_left_uncounted`.
- **v6**: the step looks for open questions again under the queue lock, which it now holds until the
  command is released. A question opened before that stops the merge; none can be opened in between.
  Test: `merging_step_sees_a_question_opened_during_the_proof`.
- **v7**: an approval keeps how often the ticket had been cancelled (`declines`) and counts only while
  that number is the same. The old one stays on record. The card does not say that the code changed.
  Test: `merging_approval_ends_when_the_ticket_is_cancelled`.

`docs/DESIGN.md` says all three. Nothing else was added.

Run on the tree of `df7cd75`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `specs preview sdlc-factory`: exit 0.
- All test programs, side by side, `cycle` in three parts: library 185 passed, `cli_flow` 12,
  `cycle` 215, `machines` 18; none failed or ignored (`evidence/q332-gate.log`).
- Verify's three probes (`evidence/q332-probes.log`): the answer and the question probe get exit code 1
  and main is unchanged; the cancel probe gets exit code 3. The cancel probe's first try,
  beside the test suite, ended with `fetch failed` and showed nothing; the log holds the second, run alone.
- In headless Chrome: `page.mjs` of this ticket 68 checks, of T-20 58, of T-18 35, none failed
  (`evidence/q332-pages.log`).

Not run: T-24's live drivers (`live.sh`, `browser.js`). Its page changes merged without a conflict, and
its tests in `cycle` passed. That the queue lock is held until the command starts is read from the code;
the test covers a question opened during the proof.

What follows is the record of the earlier runs.

## Eighth run: blocked, no product code changed

v5, v6 and v7 need a build that nobody has allowed. Answer 6 (`answers.md`) covers one build, one
verify, and one review; `a5c5137` used the build. The ticket is high risk, so the question is in
`status.json` (`b2`).

Causes, from reading the code at `5ff0aa2`; verify's probes and the tests were not run again:

- **v5**: `sdlc::with_ship_facts` loads the ticket and compares its saved count of answers. Only
  `advance` calls `tickets::reconcile_answers`, which counts the files on disk.
- **v6**: `src/merging.rs` looks for open questions once, before `proof::prove`. The later step
  under the queue lock checks custody only, and lets go of that lock before the command is released.
- **v7**: `merging::judge` takes any approval whose commit covers this one. An `Approval` does not
  say whether the ticket was cancelled since. The ticket's history does keep each `wontfix`.

Proposed fix, if allowed, each part with a test seen red first:

- v5: count the answer files under the ticket lock before the merge step decides. Refuse when
  that fails or an answer is unread.
- v6: look for open questions again under the queue lock, and hold it until the command is
  released.
- v7: keep the number of cancellations with an approval, and accept it only while that number is
  the same. The old approval stays on record.

## Seventh run: main is merged in

A person allowed this run and named its scope (`answers.md`, answer 6).

**r1**, fixed in the merge commit `a5c5137`, which contains main at `8ab47d1`. All ten files that
conflicted keep both sides. No test that either side still has was dropped; a test helper of this
ticket was renamed (`asking` to `asks_first`), as T-20 has one of the same name.

Where both sides had to meet, beyond placing them next to each other:

- The question whether to merge has a reason of T-20's kind (`Why::Merge`): "The ticket is
  ready to merge, and the merge needs you."
- `/api/questions` gives its card in `merge`, since Needs you now reads only that.
  `/api/ticket` keeps its `merge` field. Both are judged from what was last fetched, as T-20 asks.
- The lead's note and recommendation are on this card as text. **Merge it** stays the only way
  to approve, without the two recommendation buttons. The lead is still not told of such a
  question, so the card never says that it is looking.
- Ship's own questions stay on this card while ship is blocked.
- A cap on tries still tells what each harness did, and `open_blocking` gives a list of ids.

`docs/DESIGN.md` says this, and has one entry under Known limits for T-20's open finding v2. A phrase
in a conflicting line about unknown programs in the checks, left over from slice 4, is gone.

New test: `card_of_a_merge_has_a_reason_the_cases_and_the_note`. It also reads the card with the
remote gone and no pinned base. It was written after the code, so it was not seen red.

Run on the tree of `a5c5137`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `specs preview sdlc-factory`: exit 0.
- All programs of `cargo test --locked`, side by side, `cycle` in three parts: library 171
  passed, `cli_flow` 12, `cycle` 191, `machines` 18; none failed or ignored
  (`evidence/build-merge-gate.log`).
- In headless Chrome: `page.mjs` of this ticket 68 checks, of T-20 58, of T-18 35, none failed
  (`evidence/build-merge-pages.log`). The made-up data of this ticket's script has the new shape
  of questions, and two checks of the note were added.

What follows is the record of the earlier runs.

## Sixth run: the tracing of check files is removed

A person allowed this run and named its scope (`answers.md`, answer 5). Commit `7e50209`:

- `src/checkfiles.rs`, the setting `check_files`, the case "what the checks run", and the
  page's note about programs the factory does not know are gone. A program that is not
  known is no "cannot tell" any more. No other case changed.
- `docs/DESIGN.md` says under Known limits that a changed test or check script does not ask
  a person unless its path is protected. `README.md`, the contract skill, and the words
  on the page follow.
- `spec.md` has the changed A6 and A7. The words of A14 stay; its cases are those of A6.
- **v4** no longer applies, by the same answer: no script is looked up by name any more. It
  is closed for that reason, not by a fix. The code that fixed v1, v2, and v3 is gone too:
  what they describe is now the known limit. Verify's probes for v1 to v4 change
  check scripts at paths that are not protected, so such a change now merges, as wanted.
- `check_files` in a project's file is ignored, like any field the factory does not know.

Test, seen red before the change:
`merging_asks_about_a_check_script_only_when_its_path_is_protected`. It replaces
`merging_asks_when_a_change_could_loosen_the_checks`, whose criterion the person changed.
The 16 `checkfiles_` tests went with their module.

Run on the code of `7e50209`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`: library 143 passed, `cli_flow` 12, `cycle` 128, `machines` 18; none
  failed or ignored.
- `cargo run --locked -- specs preview sdlc-factory`: exit 0. All in
  `evidence/build-answer5-gate.log`.
- `node docs/sdlc/t-22/evidence/page.mjs src/web <built factory>`: 66 checks `ok`, none
  failed (`evidence/build-page.txt`). Its made-up data no longer has the removed case and note.

What follows is the record of the earlier runs. What it says about check files is history.

## Fifth run: blocked, no product code changed

v4 needs a build that nobody has allowed. A person allowed one more build, for v3 (`answers.md`,
answer 1), and `daff1be` used it. Answer 4 covers no further build. The ticket is high risk, so
the question is in `status.json` (`b1`).

Cause, from reading `src/checkfiles.rs`; the probe and the tests were not run again. `Walk::files`
and `Walk::folders` are looked up by the exact spelling. In `given_file`, `ci/RUN` is not found
for `ci/run`: the name is recorded in lower case, but the file is never read, so `ci/tests.sh`
is missed. Nothing is reported as unknown either. Links are already found in any case.

Proposed fix, if allowed:

- Match each part of a path with the base's files, folders, and submodules whatever its
  capitals, in the one place where paths are resolved, so that scripts, folders, package
  scripts, make and just files all get it.
- Follow and count what matches. Ask a person when more than one path matches.
- Tests first: verify's pair `ci/run` and `ci/RUN`, a folder in other capitals, and two base
  paths that differ only in capitals.

## Findings fixed, fourth run

A person allowed this run and named the fix (`answers.md`, answer 1).

**v3**, fixed in `daff1be`. The list of the base's files did not tell a link from a file, and no
path was followed through one. Now, in `src/checkfiles.rs`:

- Links are read from the base tree and followed wherever a check names a path: scripts,
  folders, package scripts, make and just files. The link, what it leads to, and the path
  as written are check files. `..` is taken both as the system takes it and as `cd` does.
- Files that steer tools (`clippy.toml -> conf/lint`, `.cargo -> conf/cargo`) and the
  policy's `check_files` count under every name a link gives them.
- What cannot be resolved asks: a link that is absolute, leaves the repository, leads to
  nothing, or is one of more than four on the way, and a path into a submodule. A broken
  link that the checks do not use is no reason to ask.
- A link, file, or submodule that a branch puts in the place of a folder with a check file
  counts too. This and the submodule are the same gap, found while fixing v3.

Tests, seen red before the fix: `checkfiles_follows_links_and_counts_link_and_target`,
`checkfiles_sees_settings_and_listed_files_through_links`,
`checkfiles_counts_what_a_branch_puts_in_the_place_of_a_folder`,
`checkfiles_asks_when_a_link_cannot_be_resolved` (its submodule part was added later), and
verify's pair in `merging_asks_when_a_change_could_loosen_the_checks`. Verify's probes for v3,
v1, and v2 get exit code 3 in all six cases, and the remote's main is unchanged:
`evidence/build-v3.log`.

Run on the tree of `daff1be`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`, one command per test program, side by side: library 159 passed,
  `cli_flow` 12, `cycle` 128. `machines`: 17 passed and 1 failed, then all 18 passed when run
  again. The failure was `unlock_over_a_connection`, a "connection reset by peer" while the
  test read the hub's reply, as with another test of that file in the third run. This change
  does not touch that code; the cause was not looked for.
- In that same crowded run the second case of the v1 probe and of the v2 probe ended with exit
  code 1, `fetch failed`, and nothing merged. Run again with less beside them, both gave 3.
  The log holds the second runs. Why the fetch failed was not looked for.
- `cargo run --locked -- specs preview sdlc-factory`: exit 0.
- `evidence/page.mjs` was not run again: the page did not change.

Limits: names are compared as written, except links, which are found in any case. A link
target is one `git` call each, once per base commit and process.

## Findings fixed, third run

**v2**, fixed in `01bcee3`. A followed file was seen only from the root, its own folder, and
the folders it names, and was read once whoever ran it. In `src/checkfiles.rs` each text
now carries the folders it can be run from:

- A script gets every folder of the text that runs it, also through `sh -c`, `make`, and
  `just`. It is followed again when a new folder turns up, until none does.
- What a sourced file does to the folder is given back to the text that sources it.
- Folders add up: `cd ci; cd scripts` leads to `ci/scripts`.
- A folder that cannot be told asks: `cd "$1"`, `cd c*`, `make -C $X`, `find -execdir`, and
  a `cd` to a folder the base does not have. So does `sh "$X/run"` with an unknown `$X`,
  even when the root has a `run`. `cd "$(dirname "$0")/.."`, `git rev-parse
  --show-toplevel`, and variables set once to such a place are understood.

Tests, seen red before the fix: `checkfiles_carries_the_folder_into_the_scripts_a_script_runs`
and `checkfiles_asks_when_it_cannot_tell_the_folder`. Verify's pair is in
`merging_asks_when_a_change_could_loosen_the_checks`. Verify's probes for v2 and v1 now get
exit code 3 in all four cases, and the remote's main is unchanged: `evidence/build-v2.log`.

Run on the tree of `01bcee3`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`, one command per test program, side by side: library 155 passed,
  `cli_flow` 12, `cycle` 128. `machines`: 17 passed and 1 failed, then all 18 passed when
  run again. The failure was `unlock_leads_to_the_listening_address_of_localhost`, a
  "connection reset by peer" while the test read the hub's reply. This change does not
  touch that code; the cause was not looked for.
- `cargo run --locked -- specs preview sdlc-factory`: exit 0.
- `evidence/page.mjs` was not run again: the page did not change.

Limits: the folders are all possible ones, not the exact one, so a file of the same name in
another of them asks too. A program run by a path with an unknown start (`"$X/run"`) is
still looked for in these folders and asks only when none has it. Following is slower for
many scripts that call each other: 160 of them in 80 folders took 11 s in a debug build,
once per base commit and process.

## Findings fixed, second run

**v1**, fixed in `0989419`. The code that follows the file a shell is given was there, but
never ran for `sh ci/run`: the word `ci/run` had already marked the file as read, and an
extensionless file without `#!` or mode was then left unread. What was followed is now
recorded by how it is run. In `src/checkfiles.rs`:

- A file given to a shell, `.`, `source`, python, or node is followed whatever its name and
  mode. So is an own file that is run by its path and has no `#!` line.
- Shell options with a value (`-eo pipefail`), `-ec`, and variables set once are understood.
- A script that cannot be told is "cannot tell" and asks: `sh "$X"`, `sh ci/*.sh`, `... | sh`,
  `sh < file`. Projects with such a check command now ask until `check_files` is set.

Tests, seen red before the fix: `checkfiles_follows_a_script_an_interpreter_is_given_whatever_its_name`
and `checkfiles_asks_when_it_cannot_tell_which_script_runs`. Verify's pair is also kept in
`merging_asks_when_a_change_could_loosen_the_checks`. Verify's probe now gets exit code 3 for
both names, and the remote's main is unchanged: `evidence/build-v1.log`.

Run on the tree of `0989419`:

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`: exit 0. Clippy ran
  before a last change that only wrapped lines in `docs/DESIGN.md`.
- `cargo test --locked`, one command per test program, side by side: library 153 passed,
  `cli_flow` 12, `machines` 18, `cycle` 128; none failed or ignored.
- `cargo run --locked -- specs preview sdlc-factory`: exit 0.
- `evidence/page.mjs` was not run again: the page did not change.

## First run

| Slice | Commit | Criteria | Proof |
| --- | --- | --- | --- |
| 1 the choice | `c2bfc6b` | A1-A5 | `cargo test merging_` |
| 2 the merge step | `a7db5a7` | A14, A15, A17, A18 | `cargo test merging_step merging_choice` |
| 3 risk, paths, policy, tries | `0137253` | A6, A8, A13 | `cargo test merging_` |
| 4 check files | `b03c6f7` | A7 | `cargo test checkfiles_` |
| 5 question and approval | `54d5f0e` | A9-A13, A16 | `cargo test merging_` |
| 6 marks | `94cc02f` | A18, A19, A21, A22 | `cargo test merging_` |
| 7 the page | `94c6f87` | A1, A2, A9-A11, A15, A19-A21 | `evidence/page.mjs`, output in `evidence/build-page.txt` |
| 8 skills, roles, documents | `71d8f66` | A23, A24 | `grep -rln "factory merge" ...`: all six places |

## Commands run on `71d8f66`

- `cargo fmt --check`: exit 0. `cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`, its test programs run beside each other: library 151 passed,
  `machines` 18, `cli_flow` 12, `cycle` 128; none failed or ignored.
- `cargo run -- specs preview sdlc-factory`: exit 0.

On the working tree that became `94c6f87`:

- `node docs/sdlc/t-22/evidence/page.mjs src/web <built factory>`: 66 checks `ok`,
  none failed. Two of them take a ticket through a hub, home, repository, and bare
  remote of their own: one merged without a question (A1), one with **Merge it** on
  the page (A10). It was not run again after slice 8, which changes text only.

No choice, approval, or merge was made in the running factory.

## Decisions while building

- An unknown program in `package.json`, make, or just is reported only when a check
  command reaches its script or recipe. Files are taken from all package scripts.
- `risk: null` counts as missing. Other values must be exactly `low`, `medium`, or `high`.
- Run records that cannot be read are "cannot tell". A `step.json` that cannot be
  read keeps the ticket waiting.
- The step's record is removed when nothing was merged, so a later merge by hand is
  marked as outside the factory.
- A person who closes the question with a queue command is asked again.
- On the page the ticket's proof line "Cleared to merge" is now "Proven", since a
  clearance no longer allows a merge.

## Known limits

They are in `docs/DESIGN.md` under Known limits: a changed test or check script does not
ask unless its path is protected, and a merge that lands after the step gave up is marked
as outside the factory. The plan's limit about a squash merge
by hand while the question waits no longer holds: it is noticed.

## For verify

- `docs/DESIGN.md` and the skills were written last. Compare their words with the
  behavior, above all the exit codes and what ship does after exit code 3.
- `gh pr merge` against a real forge was not tried. The tests merge in a bare remote as a
  merge commit, a squash, a rebase, and a fast-forward.
