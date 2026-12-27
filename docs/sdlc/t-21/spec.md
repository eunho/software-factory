# T-21: Let a person choose which merges need them

This ticket is split. It stays as the map and holds the criteria of both parts.

| Part | Ticket | Holds |
| --- | --- | --- |
| A | T-22 | The choice for merges, who is asked, the approval, the merge step, the marks |
| B | T-23 | Installing versions of the factory that no person approved. Needs part A |

Risk: **high**. Merged code runs on this computer with the person's rights.

## Problem

A person approves every merge by hand, also when all proof is there and the
answer is always yes. The setting that would change this is only in a file, the
factory's code does not enforce it, and it cannot be combined with the factory
updating itself.

## Outcome

A person decides per project whether a proven ticket merges by itself. Named
cases still ask them, and the card says which. Nothing an agent pushes can loosen
the choice. For the factory's own repository a second choice, off by default,
installs versions no person approved. Until then such a version waits for one
click.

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
- **Version**: a commit on the base branch of the factory's own repository.

## Part A: who approves a merge (T-22)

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
  with the reason, and `"auto"` in its file asks first. Part B ends this. Its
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

## Part B: versions no person approved (T-23)

- B1: "Update by itself" is on and the second choice is off. A version whose
  changes a person approved is installed by itself, as today. Any other version is
  not built or installed; it waits.
- B2: a version is approved when every commit on the base branch after the
  installed one is either part of a merge with an approval on record or changes
  only `docs/` and `tests/`. Everything else counts as not approved: a merge
  without a person, one outside the factory, a direct push, an unknown installed
  version, and a base branch whose history was replaced.
- B3: for a waiting version the project's card shows the commit, the tickets in it
  that were merged without a person, how many other commits nobody approved, and
  one button that installs it. Home has a line that leads there. The button
  installs exactly the commit shown, also when a newer one was merged since. The
  action carries the commit; without one, or with one that is not on the base or
  not newer than the installed version, it is refused.
- B4: the second choice, **Install versions that no person approved**, is off by
  default. It can be turned on only while "Update by itself" is on, and turning
  that off turns it off too. Only a person changes it, under the same rules as A4.
  Before it is turned on the page says: code that agents wrote and no person has
  looked at will be built and run on this computer with your rights, and so will
  anything else that reaches the base branch.
- B5 (main case): with both on and "Merge it when it is proven" in effect for the
  factory's own repository, a proven ticket without a case is merged and the new
  version is installed, with no question to a person. The refusal of A5 is gone.
- B6: whether a version may be installed is decided again before it is built and
  before it is put in place. Turning the second choice off stops an update that
  has not switched yet, and that version then waits.
- B7: when the new version does not start, the old one comes back, whoever or
  whatever allowed the update. The failed version is not tried again by itself.
- B8: `factory update`, run by a person, installs an approved version. For another
  one it installs nothing and prints the command that installs exactly that commit.
  An agent is refused, as today.
- B9: updating no longer depends on `gates.merge`. B1 to B4 take its place.
- B10: Rust tests cover B1 to B8, among them both choices together, a direct push
  between two approved merges, a newer commit after the page was drawn, turning
  off during the wait, and a new version that does not start. `docs/DESIGN.md`,
  `README.md`, and the page's texts describe the new rule. Lint and tests pass.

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
- A ticket that waited for its merge when part A is installed is asked about again,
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

## Findings on the base

Read in the code at `979e773`, nothing was run:

- `factory ship-check` never looks at `gates.merge`. Ship merges on its own after it,
  so today the setting rests on the agent's guidance.
- An answer is free text. The earlier approvals here ("Go with the recommendation:
  ...") name no commit, and ship merged a newer commit than the one asked about.
- An answer the lead gives for the factory resets the count of tries.
- The self-update installs whatever the base head is, direct pushes included.
- `gh pr merge` can be tied to one commit (`--match-head-commit`).
- This repository has no branch protection on `main`.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Split in two, merges first | About 35 criteria on a high-risk change; each part is useful and safe alone, and B needs A's records | `ticket.md` (brief) |
| Part A refuses "Merge it when it is proven" for the factory's own repository | Until B, an update could install what nobody approved | ticket |
| The factory runs the merge command itself, under a lock the choice also takes | It closes the gap between the check and the merge, and works for every forge | `ticket.md` (brief) |
| Ship names the merge command | It knows the forge and the repository's merge method today | factory default |
| "Merge it when it is proven" means the same from the file as from a person, cases included | One name, one rule; the file already lists `human_risks`; it only asks more often | factory default |
| Only a button approves, never text | The factory cannot read a commit or a yes out of free text | `ticket.md` (brief) |
| An approval covers a clean merge of the base | The same rule as for verify and review; otherwise a busy base asks without end | `docs/DESIGN.md` |
| Test and source files are not check files | Nearly every ticket changes tests, so the choice would never apply; verify and review judge weakened tests | `ticket.md` (brief) |
| An unknown check program asks, `check_files` settles it | When a check cannot be decided a person is asked; the project needs a way out | `ticket.md` (brief) |
| Every recorded risk counts for good | A later phase cannot lower it unnoticed | `ticket.md` (brief) |
| A merge outside the factory closes with its own mark | The factory cannot tell a person's merge on the forge from an agent's | factory default |
| Each version is judged by its merges, in place of the refusal | The ticket wants such a version to wait for a button | ticket |
| A direct push to the factory's repository waits for one click | Nothing shows who pushed it; agents use the person's account | `ticket.md` (brief) |
| The second choice ends with "Update by itself" | It should be a fresh decision each time | factory default |

For the person who approves these merges, the readings that matter most: a project
whose file says `auto` now asks in the named cases too; changed tests alone do not
ask; and in part B your own direct pushes to the factory's repository wait for one
click.

## Verification notes

- Use a temporary `FACTORY_HOME`, repository, bare remote, and port. Never change a
  choice, approve, or update in the operator's running factory.
- A15 needs a stand-in merge command that waits, so the change comes during it.
- Drive the page in a real browser, locked and unlocked.
  `docs/sdlc/t-17/evidence/page.mjs` shows a way with headless Chrome.
- For B, use a stand-in for cargo as the present update test in `tests/cycle.rs`.
- Keep the computer's name, home folders, and the page key out of evidence.

## Open questions

None. The ticket is the person's written authority for both choices and their
defaults. This repository asks a person before each of the two merges.

## Follow-ups

- T-18 and T-20 change the same files. Part A gives the cases as the reason on
  T-20's card when that has landed, and keeps the lead's note on it.
