# T-22: Let a person choose which merges need them

Risk: **high**. This changes who may let code onto the base branch, and merged
code runs on this computer with the person's rights.

The criteria A1 to A24 are part A of the spec of T-21, read at `ca41eec`. They were
settled there and keep their ids and wording. T-21 is the map; T-23 is part B
(installing versions of the factory that no person approved) and waits for this
ticket.

## Problem

A person approves every merge by hand, also when all proof is there and the
answer is always yes. The setting that would change this is only in a file, and
the factory's code does not enforce it: the hold for a person rests on the ship
agent's guidance.

## Outcome

A person decides per project whether a proven ticket merges by itself. Named
cases still ask them, and the card says which. The factory enforces this in the
step that merges, and nothing an agent pushes can loosen the choice.

## Terms

- **Choice**: what a person chose for a project: **Ask me first** or **Merge it
  when it is proven**. **File**: `docs/sdlc/config.json` on the base branch.
  **In effect**: the choice, or without one what the file says.
- **Proven**: what `factory ship-check` requires today, for the exact commit that
  is merged. It contains the current base, the factory's checks are green, a
  verify and a review pass from a harness that did not build it cover the code,
  and no blocker or major finding is open.
- **The change**: every path that differs between the base and that commit.
  Deleted files and both names of a renamed file count.
- **Case**: a reason to ask a person first (A6).
- **Approval**: a person's "Merge it" for one ticket and one commit.
- **Merge step**: the one command with which ship merges (A14).

## Acceptance criteria

The choice:

- A1 (main case): "Merge it when it is proven" is chosen. A ticket with recorded
  risk `low`, whose change is ordinary code and tests, is merged and closed
  without a question to a person. Its page says that nobody approved the merge,
  and shows the proof.
- A2: each project on Projects has the setting **When a ticket is ready to
  merge** with "Ask me first", "Merge it when it is proven", and "As the
  project's file says". It shows what is in effect and whether a person chose it,
  and when, or the file says it. It lists the cases that ask anyway. A locked
  page shows all this and can change nothing.
- A3: a person's choice wins over the file. Without one, `gates.merge: "human"`
  is "Ask me first" and `"auto"` is "Merge it when it is proven". Any other value,
  a missing or unreadable file, and a choice that cannot be read are "Ask me
  first", and the page says so.
- A4: the choice is changed only by an action (`merging`, with `project` and `to`:
  `ask`, `proven`, or `file`), on the page or with `factory api --do`. A seat's
  session and a page without the key are refused. A ticket's branch, the checkout,
  and a merged change of the file leave a person's choice as it is. Each change
  writes one event line that names the project and the new choice.
- A5: for the factory's own repository, "Merge it when it is proven" is refused
  with the reason, and `"auto"` in its file asks first. T-23 ends this. Its
  self-update works as today.

Who is asked first:

- A6: a proven ticket is merged without a person only when "Merge it when it is
  proven" is in effect and none of these cases holds:

  | Case | Holds when |
  | --- | --- |
  | Every merge | "Ask me first" is in effect |
  | Risk kept for people | a recorded risk is in the file's `autonomy.human_risks` |
  | No risk recorded | no finished phase recorded one, or a recorded value is not `low`, `medium`, or `high` |
  | Protected path | the change touches one of `protected_paths` |
  | Policy file | the change touches `docs/sdlc/config.json` |
  | What the checks run | the change touches a check file (A7) |
  | Tries used up | a phase of the ticket had `limits.max_attempts` or more runs since a person last answered or approved. Failed starts do not count. An answer the lead gave for the factory does not reset this |
  | Cannot tell | one of the above cannot be read or decided |

  Whatever goes to a person before the merge today still does.
- A7: check files are
  - every file of the repository that a `typecheck`, `lint`, or `test` command
    names, and every file named in such a script, in the `scripts` of
    `package.json`, or in a make or just file that a command uses, followed until
    no new file turns up;
  - in any folder, the files that steer the tools those commands use. At least,
    for cargo: `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/`, and the
    toolchain, clippy, and rustfmt files. For npm, pnpm, yarn, and bun:
    `package.json`, lock files, `.npmrc`, `.yarnrc*`, `tsconfig*.json`, and the
    configuration files of the lint and test tools. For Python: `pyproject.toml`,
    `setup.py`, `setup.cfg`, `pytest.ini`, `tox.ini`, `noxfile.py`, `conftest.py`,
    and `requirements*.txt`. For Go: `go.mod` and `go.sum`. Make and just files;
  - `.gitattributes` and `.gitmodules`;
  - what the file lists in the new optional field `check_files`, with the patterns
    of `protected_paths`.

  Other source and test files are not check files. They are read as the base has
  them. A command with a program the factory does not know is "Cannot tell",
  unless `check_files` is set; the project's setting then names that program and
  says that every ticket will ask.
- A8: `status.json` has a field `risk`: `low`, `medium`, or `high`. Define records
  it, and verify and review record what they judge it to be. The factory keeps
  each value that a finished phase pushed. A later lower or missing value removes
  none of them.

The question and the approval:

- A9: when a proven ticket needs a person, the factory asks by itself, once per
  commit. The card shows every case that holds, also under "Ask me first", with
  the paths, risk, or phase it is about. It shows the commit, the pull request
  when there is one, the proof, and the number of open minor findings. Titles and
  other text by agents are on the page only, never in event lines or queue
  summaries.
- A10: the card's main button is **Merge it** (action `approve-merge` with
  `project`, `ticket`, `question`, and `commit`). It takes the place of "Go with
  the recommendation". A text answer is still possible, goes to ship, and is no
  approval; the card says so. After "Merge it" the ticket is merged without
  another question.
- A11: an approval covers the commit it was given for and a later one that differs
  only by a clean merge of the base and the ticket's own notes. For any other
  commit the person is asked again, and the card says that the code changed since
  they approved.
- A12: refused, with nothing recorded: an approval from a seat's session or
  without the page key; one for a question that is no longer open or a commit it
  did not ask about; and any answer the lead gives for the factory to this
  question. Approvals are kept with the person's name, the time, and the commit.
- A13: an approval counts as a person's answer for the limit on tries.

The merge:

- A14: ship merges only with `factory merge <ticket> -- <merge command>`. It checks
  again, on the pushed commit, that the ticket is proven and that no case holds or
  an approval covers it. Only then it runs the command, which must end within 60
  seconds and gets no input. Then it reads the base and records the merge. In
  every other case the command is not run, and the answer says what to do next.
  `factory ship-check` still tells whether a ticket is proven, and whether a
  person is needed and why. It no longer allows a merge.
- A15: once a change to "Ask me first" is confirmed, no merge command starts
  without an approval. A merge under way at that moment is waited for, and the
  confirmation names its ticket. An approval given before stays good.
- A16: a change of what is in effect, by a person or in the file, counts for
  tickets that already wait, within one round of the dispatcher. A ticket that
  waited only for "Every merge" goes on without a person and its question closes.
  One with another case stays, and its card shows the cases that hold now.
  Tickets that wait for another reason are not touched.
- A17: the merge step refuses while an answer is recorded that ship has not read,
  and while any other question about the ticket is open.
- A18: a merge that went through while the factory or ship died, or whose command
  reported an error, ends with the same record, mark, and closed ticket, and is not
  done twice.

What a person sees later:

- A19: a ticket's page says who approved the merge and when, or **Merged without a
  person**. For the latter it shows: the commit checked and the merge commit, the
  checks with their result, the verify and review runs with their harness, the
  recorded risk, the open minor findings, and whose setting allowed it. This stays
  true when the choice changes later.
- A20: Home lists the tickets merged without a person, newest first: eight at once
  and all with one click. Each leads to its ticket.
- A21: a proven ticket that was merged in another way than the merge step closes
  as today. It is marked **Merged outside the factory, no approval on record** and
  is in the same list. One that was never proven goes to a person, as today.
- A22: tickets merged before this change have no mark and are not in the list.

Guidance, tests, documents:

- A23: the bundled skills and seat roles that name `gates.merge`, `ship-check`,
  risk, or approvals say what is true now. At least: ship, define, verify, review,
  contract, sdlc, and human skills, the ship and lead roles, and `README.md`.
- A24: Rust tests cover each case of A6 alone, each refusal in A4, A5, A12, and
  A17, the approval rule of A11, a change of the choice during a merge (A15) and
  for waiting tickets (A16), and A18. `docs/DESIGN.md` describes the choice, its
  record, the cases, the approval, the merge step, and the marks. The repository's
  lint and test commands and `cargo run -- specs preview sdlc-factory` pass.

## Edge cases

- The base moves after an approval: ship merges it into the branch and the approval
  still covers it. A conflict that had to be resolved does not count as clean.
- Verify or review fails after an approval: the ticket is not proven. If the code
  changes for it, the person is asked again.
- Two tickets of a project are ready at once: one merges, and the other takes in the
  new base first, as today.
- A ticket for another repository than the project's follows that repository's file.
  "Ask me first" for the project asks for it too.
- The forge refuses the merge (branch rules, a required review): nothing is recorded
  as merged, and ship reports it as today.
- A ticket that waited for its merge when this is installed is asked about again,
  with the new card. It has no recorded risk, so it also asks under "Merge it when it
  is proven".
- The project is paused: as today, running agents finish and nothing new starts.

## Must stay the same

- What makes a ticket proven, and how a ticket is closed.
- Where there is no choice, the file decides between the two. `factory init` and
  adding a project write the same file as today.
- Every kind of repository ship can merge today: a pull request on GitHub, a remote
  without pull requests, and another forge whose command ship knows. Its merge
  method (merge, squash, rebase) stays free.
- Nothing pushes by force, and no step waits on a prompt.
- Records of the earlier version load. Its clearances still close tickets that were
  merged with them. A new policy field does not make green checks run again.
- How answers reach a step, and every other question and its card.
- `gates.merge` in this repository's own file stays `human`.

## Non-goals

- Undoing a merge from the page, and the factory allowing itself more tries (ticket).
- A control to withdraw an approval. Cancelling the ticket does it.
- A "seen" mark for the list on Home.
- Keeping out an agent that clears its environment or edits the factory's records.
  `docs/DESIGN.md` names this limit for every action.
- Choosing by path, size, or author which merges ask.
- Installing versions of the factory that no person approved, and any change to
  when the factory updates itself (T-23).

## Findings on the base

Read in the code at `979e773`, which is still the head of `main`. Nothing was run.

- `factory ship-check` (`sdlc::ship_check`, `proof::clear_for_merge`) checks who
  asks, the base, ship's scope, open findings, the gate, and the verdicts. It never
  reads `gates.merge`. Ship merges on its own after it.
- `autonomy.human_risks` is only a field of the config; no code acts on it. No code
  reads a risk from `status.json`.
- The clearance keeps only the ticket, the commit, the base, and the time. Closing a
  ticket needs it, so it already tells a proven merge from another one (A21).
- `runs::attempts` leaves out failed starts, but counts from the latest answer of
  anyone. An answer the lead gives for the factory therefore resets it. Answer files
  carry a mark that tells a person's answer from the factory's.
- An answer is free text and names no commit. Earlier approvals here named none, and
  ship merged a newer commit than the one asked about.
- The action `answer` records the account name of the person as the author. An
  approval can use the same name.
- The self-update is refused unless `gates.merge` is `human` on the base. It finds
  the factory's own repository by the package name in `Cargo.toml` on the base.
- `gh pr merge` can be tied to one commit (`--match-head-commit`).
- This repository has no branch protection on `main`.

## Decisions and assumptions

Taken over from T-21:

| Decision | Why | Authority |
| --- | --- | --- |
| "Merge it when it is proven" is refused for the factory's own repository | Until T-23, an update could install what nobody approved | ticket |
| The factory runs the merge command itself, under a lock the choice also takes | It closes the gap between the check and the merge, and works for every forge | T-21 spec |
| Ship names the merge command | It knows the forge and the repository's merge method today | T-21 spec |
| "Merge it when it is proven" means the same from the file as from a person, cases included | One name, one rule; it only asks more often | T-21 spec |
| Only a button approves, never text | The factory cannot read a commit or a yes out of free text | T-21 spec |
| An approval covers a clean merge of the base | The same rule as for verify and review; otherwise a busy base asks without end | `docs/DESIGN.md` |
| Test and source files are not check files | Nearly every ticket changes tests; verify and review judge weakened tests | T-21 spec |
| An unknown check program asks, `check_files` settles it | When a check cannot be decided a person is asked; the project needs a way out | T-21 spec |
| Every recorded risk counts for good | A later phase cannot lower it unnoticed | T-21 spec |
| A merge outside the factory closes with its own mark | The factory cannot tell a person's merge on the forge from an agent's | T-21 spec |

Settled here, where the criteria leave a detail open:

| Decision | Why | Authority |
| --- | --- | --- |
| Criteria taken over unchanged | Nothing has landed on the base since they were settled | ticket |
| One ticket, no further split | The criteria need each other to be safe: a choice without the enforced step, or the step without the cases, would merge what should ask. Plan orders the slices | T-21 spec |
| A5 is about the repository a ticket is for, found as the self-update finds it | A ticket of another project can be for the factory's repository, and its merge is just as risky | factory default |
| For A7 the commands, scripts, and listed files are read from the base. The names of tool files are matched against the whole change, so a new `clippy.toml` counts | A branch must not shorten the list that judges it, or add a file that steers a check | A7 |
| `factory merge` may be run by those who may run `ship-check` today: the open ship run the factory queued, or a person at a terminal. A person at a terminal gets no exception from the cases; they approve with the action | One rule for who may approve, and the approval stays on record | A4, A12, A14 |
| A merge command that is still running after 60 seconds is ended with everything it started. Then the base decides whether the merge happened (A18) | No step may wait without end, and the forge may have merged anyway | A14, A18 |
| When the base cannot be read after the command, nothing is recorded as merged or as refused, and the next round reads it again. The command is not run a second time before that | A second merge would be worse than a late record | A18 |
| The run of ship ends when a person is needed. The approval starts a new one | No run waits for a person | `factory-sdlc-contract` |
| The person's name of an approval stays in the factory's records and on the page. It is not written to the branch or the pull request | The repository may be public | `factory-sdlc-contract` |

For the person who approves this merge, the readings that matter most: a project
whose file says `auto` now asks in the named cases too, and changed tests alone do
not ask.

## Verification notes

- Use a temporary `FACTORY_HOME`, repository, bare remote, and port. Never change a
  choice, approve, or merge in the operator's running factory.
- A15 needs a stand-in merge command that waits, so the change comes during it. A18
  needs one that merges and then reports an error, and one that never ends.
- Test the cases of A6 each alone, with every other case absent. Otherwise one that
  never fires stays hidden behind another.
- Drive the page in a real browser, locked and unlocked.
  `docs/sdlc/t-17/evidence/page.mjs` shows a way with headless Chrome.
- Keep the computer's name, home folders, account names, and the page key out of
  evidence.

## Open questions

None. The ticket is the person's written authority for the choice, its default, and
the cases that ask. This repository's file keeps `gates.merge` at `human`, so a
person approves the merge of this ticket.

## Follow-ups

- T-23 needs the records of this ticket: which merges have an approval, which have
  none, and which happened outside the factory.
- T-18 (at verify) and T-20 (at build) change the same files. Whichever lands first,
  the other merges the base. When T-20 has landed, the cases are the reason on its
  card, and the lead's note on it stays.
