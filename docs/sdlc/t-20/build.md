# Build: T-20

All seven slices of `plan.md` are built, in its order. No new dependency. The
second run fixed finding v1; the sections after it describe the first run.

## Eighth run: r5 (blocker), the conflict with main, fixed

Merge commit `c903da8` brings in `origin/main` at `f47765e` (T-18). Answer 6 limits
this run to the merge. r3, r4, and v2 stay open as minor known limits.

Text conflicts:

- `docs/DESIGN.md`: the API table has the fields of both tickets, and the list of tests
  and page checks names both.
- `src/runner.rs`: the question about an agent that does not start keeps T-20's facts
  (step and count) and T-18's words about what was tried on each harness.

Conflicts that git did not see:

- `src/proof.rs`, `src/sdlc.rs`, `src/runner.rs`: T-18 asks a person when no harness may
  judge the code. T-20 needs a reason for each question. This one has the general reason
  with the exact finding below it, as the last row of the spec's table says. The hold
  that T-18 puts on the ticket keeps the reason.
- `src/proof.rs`: adding what was tried to a used-up limit keeps the reason of the card.
- `src/runs.rs`: a test of T-18 calls `queue::unblock` with its new argument.
- `tests/cycle.rs`: both sides had a helper `asked`. T-18's is now `asked_brief`.
- `tests/cycle.rs`, `card_says_when_a_judge_does_not_count`: it gave the judge the
  harness of the builder before the claim, which T-18 refuses. It failed in the first
  full run. It now changes the run's record after the claim, as T-18 changed
  `only_the_assigned_judge_can_pass_a_ticket`. What it asserts is unchanged.

One assertion is new: `judge_without_a_harness_is_asked_about_before_it_starts` also
checks the card, which shows the general reason and the finding.

As on both sides before, what was tried on each harness is in the brief file and the
ticket's history. The card gives the step and the count only (AC2 and AC3 of the spec).
The spec's follow-up, a row of its own for "no harness may judge", is not built, because
answer 6 allows no additions.

Checks on `c903da8` (`evidence/build8-checks.log`); only documents changed after it:

- `cargo fmt --check` and Clippy pass. The tests, run as parallel parts: 163 unit,
  170 cycle, 12 CLI, and 18 machine tests passed, 0 failed.
- The page checks of T-18 (`docs/sdlc/t-18/evidence/page.mjs`) and of T-20 (kept and
  new) passed. `verify-question-api.py`, `r3-route.sh`, `q244-legacy.sh`,
  `build5-split.sh`, `q265-ticket.sh`, `build7-handoff.sh`, and
  `specs preview sdlc-factory`: exit 0. These ran on the same code just before the commit.
- `factory gate` was not run by hand; the factory runs it on the pushed head.

## Seventh run: r2 (major) reopened, and v2 (minor), fixed

Commit `9b419a5`. r3 and r4 stay open as minor known limits (answer 1).

- **Cause of r2.** One predicate, `routed`, decided both whether a card shows the
  status's words and whether its advice can be outdated. A handoff must not show
  those words, so its advice was never compared with the branch.
- **Fix of r2.** Two rules now: `shows_status` for the words, and `outdated` for
  advice. Work of a step that is with a person, handed over or taken back, is never
  what the router itself asks. When the router looks at the branch and asks a person
  nothing, it records what it saw on that work (`questions::work_stays`). Advice
  holds for exactly that branch and waits on any other, in both APIs and in
  `queue leave`. This also covers questions that the router asks for its own
  reasons, which the status alone does not show.
- **Fix of v2.** A step's name, questions, and recommendations are held back with
  the advice when the item is known to be outdated.
- **Changed for a handoff.** The lead cannot leave advice on one offline before the
  router has looked at it once. After a push, advice waits until the router looks.
- **Unchanged.** The router's replacement rule, the seat's handoff text, answers sent
  offline, reads without a remote, and questions filed with `queue create`.
- **New known limits** in `docs/DESIGN.md`. The router does not replace triage work
  that is with a person, so that card takes no advice while the branch asks something
  else. A ticket's first triage item comes from intake, not from the router; handed
  over, it is treated like a filed question and keeps its advice.

Tests, with both APIs. These failed before the fix:
`card_of_a_handoff_names_the_seat_and_its_note` (extended with the stale write),
`card_drops_advice_on_a_handoff_once_the_branch_asks`,
`card_drops_advice_on_a_handoff_once_the_factory_asks`,
`card_drops_a_steps_words_once_the_status_names_another_ticket`, and
`card_drops_advice_once_the_history_was_replaced` (extended with the step's words).
`card_keeps_advice_on_a_handoff_that_the_router_keeps` passed before too.
`card_drops_advice_on_triage_work_once_the_branch_asks` was written after the fix and
not run without it.

Checks on `9b419a5` (`evidence/build7-checks.log`); only documents changed after it:

- `evidence/build7-handoff.sh`, the review's reproduction: in all four cases no
  outdated offer. The three stale writes gave `accepted False events 0 changed False`.
- `cargo fmt --check` and Clippy pass. The tests, run as parallel parts: 140 unit,
  151 cycle, 12 CLI, and 18 machine tests passed, 0 failed.
- `page.mjs`: 48 kept and 10 new checks passed. `verify-question-api.py`,
  `r3-route.sh`, `q244-legacy.sh`, `build5-split.sh`, `q265-ticket.sh`, and
  `specs preview sdlc-factory`: exit 0.
- `factory gate` was not run by hand; the factory runs it on the pushed head.

## Sixth run: the red factory gate at `a47596d`, fixed

The gate failed in `unlock_over_a_connection` (`tests/machines.rs`) with
"Connection reset by peer". This ticket's changes do not touch that path; the
fault is also on the base.

- **Cause.** The hub answers a refused request without reading its body, then
  closes. If body bytes are unread or still arrive, the system resets the
  connection and the client can lose the answer.
- **Fix.** The hub ends its side after the answer, then reads and drops what the
  client still sends, for at most 2 s. A pause within the limits no longer ends a
  request. T-18 already has this fix as `ee39b81`, not yet on the base. It is taken
  from there with its two tests and its lines in `docs/DESIGN.md`, so that the
  branches merge cleanly. No assertion of the failed test changed; its helper
  now says more when a read fails.
- **Before and after.** `an_answer_arrives_when_the_rest_of_the_request_was_not_read`
  fails with the old way to close. `evidence/build6-reset.py` sends 1500 refused
  requests to a real hub: the old one lost 9 answers to a reset, and 181 to 195 with
  the computer under load; the new one lost none in either case
  (`evidence/build6-reset.log` has the runs without load).
- **Not reproduced.** The probe lost answers only when head and body were sent
  apart. The failed test sends them in one write, which never failed in the probe,
  so that the gate failed for this cause is inferred from the same error.

Checks on the final code (`evidence/build6-checks.log`): `cargo fmt --check` and
Clippy pass. 140 unit, 146 cycle (in three parts), 12 CLI, and 18 machine tests
passed, 0 failed, and the three `unlock` tests passed 10 more times.
`specs preview sdlc-factory`: exit 0.

An earlier run of the cycle suite had one failure,
`card_of_used_up_tries_has_the_reason_and_the_findings`: "No such file" when it
started `factory`. Other cargo commands ran beside it, and each one replaces
`target/debug/factory`; a watch saw the file missing for moments while they
ran. Without them the whole suite passed. The gate runs one cargo command at a time.

`page.mjs` and `factory gate` were not run; the factory runs its gate on the pushed
head. r3 and r4 stay open as minor known limits (answer 1).

## Fifth run: r2 (major) reopened, fixed

Commit `5ef2544`. r3 and r4 stay open as minor known limits (answer 1).

- **Cause.** The digest listed the parts of a status that can be in the router's
  reason. The router's reason also rests on proof: `split_into`, `merged_sha`, the
  files a step changed, the base. No list of status fields covers that.
- **Fix.** The question's record keeps what the router saw (`questions::Asks`): the
  whole status, the branch's head, and the base's head. For a question that rests
  on checks, any difference holds advice back in both APIs and refuses
  `queue leave`, until the router replaces the question or keeps it
  (`questions::kept`). What makes the router reuse a question is unchanged.
- A question the status asks itself is still compared by its `basis`, ticket, and
  answers, so a new finding leaves its note. New: a replaced history ends it too.
- A router's question without a record takes advice only when the status gives its
  `basis`, or once the router has kept it.
- The cards read the branch as the router does (`sdlc::read_status_kept`), so a
  branch deleted at its merge does not hide advice for good. Side effect:
  `/api/ticket` also shows the status of such a ticket, where it showed none.
- An unreadable status now holds advice back; the reason and field stay.
- New known limit in `docs/DESIGN.md`: when only the factory's own records change
  the reason, the note stays until the router looks again.

Tests, all with both APIs. These five failed on the code before the fix:
`card_drops_advice_once_the_split_names_another_ticket`,
`..._once_other_files_are_outside_the_lane` (identical status),
`..._once_the_history_was_replaced`,
`card_takes_no_advice_on_a_question_without_a_record_that_cannot_be_matched`, and
`card_advice_waits_for_the_router_when_the_base_moved`.
`card_keeps_advice_when_the_branch_was_deleted_after_its_merge` guards the deleted
branch and passed before too. A stale leave changes neither the record nor events.

Checks on the final code (`evidence/build5-checks.log`):

- The review's reproduction, saved as `evidence/build5-split.sh`: no offer in either
  mode, the write refused, 0 new events, and the replacement names T-3.
- `cargo fmt --check` and Clippy pass. The parts of `cargo test --locked`: 138 unit,
  146 cycle (in three parts), 12 CLI, and 18 machine tests passed, 0 failed.
- `page.mjs`: 48 kept and 10 new checks passed. `verify-question-api.py`,
  `r3-route.sh`, `q244-legacy.sh`, and `specs preview sdlc-factory`: exit 0.
- `factory gate` was not run by hand; the factory runs it on the pushed head.

## Fourth run: r2 (major), fixed

Commit `1d1afbd`. No other finding was touched; r3 and r4 stay open as minor
known limits (answer 1).

- **Cause.** The digest that tells whether the branch still asks the same covered
  only a status's questions and summary. The router also replaces a question for
  its label and reason, so a change of step with both fields empty went unseen.
- **Fix.** `sdlc::asks_digest` now covers what can be in the router's reason. For
  a step that asks itself that is the router's own `basis`. For any other status
  it is the phase, status, next, and attempts. The ticket, the answers consumed,
  and, on the way to ship or the end, the open blockers and majors count for both.
  A question about a changed lane is also tied to its commit.
- The digest can differ where the router then keeps the question. The note is held
  back until the next tick, when the router records the new digest
  (`questions::kept`) and the note is on the card again.
- A question without a kept digest is compared by its `basis` when a step asks.
- Tests: `card_drops_advice_once_another_step_asks` (another step, another reason,
  a result that cannot be followed; each with both APIs, a refusal offline without
  an event or a change of the record, and the replacement once the remote is back;
  it failed before the fix) and
  `card_has_advice_again_when_the_router_keeps_the_question`.
  `card_keeps_advice_while_the_same_is_asked` still covers a new finding alone.
- `evidence/r3-route.sh`, unchanged, exits 0 with and without `SEND=1`
  (`evidence/build4-route.log`). It exited 1 before.
- The policy for answers sent offline is unchanged. Not covered by a test of their
  own: the commit of a changed lane, a question without a kept digest, and open
  findings on the way to ship.

Checks on the final code: `cargo fmt --check` and Clippy pass. The parts of
`cargo test --locked`, run side by side: 138 unit, 140 cycle (in three parts), 12
CLI, and 18 machine tests passed, 0 failed. `page.mjs`: 48 kept and 10 new checks
passed. `verify-question-api.py` and `specs preview sdlc-factory`: exit 0.
`factory gate` was not run by hand; the factory runs it on the pushed head.

## Third run: r1 and r2 (major), fixed; r3 and r4 recorded

Allowed by answer 1 (`answers.md`). Commit `a0a6725`.

- **r1.** The hub in `card_text_of_agents_is_on_the_card_alone` and the one in
  `usedUpTries()` of `evidence/page.mjs` now get the quiet shell that the other
  hubs use. Check: with a recording `SHELL` in the caller's environment, the whole
  cycle suite made no `exec sh -s` probe call. With recorders for `claude`,
  `codex`, and `gh` first on the path as well, both parts of `page.mjs` recorded
  nothing.
- **r2.** Cause: `leave` ignored a failed refresh and then checked only that the
  item was open, and the card always showed the note. The question's record now
  keeps a digest of what the status asked (`questions::Asks`): its questions and
  summary, as in the router's `basis`. When the last fetched status asks something
  else, `queue leave` is refused without a record or event, and both APIs hold
  back the whole note, so the page has no lead's advice for its buttons.
  This covers the factory's own questions and a status that is no valid JSON.
- Tests: `card_drops_advice_once_the_branch_asks_something_else`,
  `card_drops_advice_on_a_question_of_the_factory_too` (before the next tick, with
  the remote gone, and with it back; both failed before the fix), and
  `card_keeps_advice_while_the_same_is_asked` (a new finding alone keeps the note;
  offline, the lead may still leave one).
- **r3, r4.** In `docs/DESIGN.md` under Known limits. Not fixed; both stay open as
  minor.
- Left as it was: an answer sent offline is still taken. When the remote has
  changed and nobody here has fetched it, advice is taken and shown until the next
  fetch.

Checks on the final code: `cargo fmt --check` and Clippy pass. The parts of
`cargo test --locked`, run side by side: 138 unit, 138 cycle (in four parts), 12
CLI, and 18 machine tests passed, 0 failed. An earlier run of the cycle suite had 5 failures: the
recording shell also stood in for the shell of the tests' tmux and did not run
its commands. With the usual shell all five pass. `page.mjs`: 48 kept and 10 new
checks passed. `verify-question-api.py` and `specs preview sdlc-factory`: exit 0.
`factory gate` was not run by hand; the factory runs it on the pushed head.

## Second run: v1 (major), fixed

- Cause: the pages took the artifact directory from `sdlc::ticket_config`, which
  asks the remote for the base branch when the ticket has no pinned one.
- Fix, commit `be34ebb`: `sdlc::shown_artifact_dir` finds the directory from
  what was last fetched. Without a pin it uses the default branch the clone
  recorded, else `main`, and the base that branch's config names. `/api/questions`
  and `/api/ticket` use it, and the latter finds the directory once. Decisions
  of the router and the gate still use `ticket_config`.
- `/api/artifact` had the same call with the same cause, so it uses the same
  function.
- Test: `card_of_a_ticket_without_a_pinned_base_asks_no_remote`. A git that
  notes and fails remote commands is first on the path. The base names another
  artifact directory, so a default would not pass. It runs with and without a
  recorded default branch. Before the fix it failed with `ls-remote`, `fetch`.
- `evidence/verify-question-api.py`: every line passes, exit 0. It exited 1 before.
- Known limit: when the clone recorded no default branch, the base is not `main`,
  and the artifact directory is not `docs/sdlc`, an unpinned ticket's page
  shows no pushed status or files. Its question keeps its reason and field.

Checks on the final code: `cargo fmt --check` and Clippy pass. The parts of
`cargo test --locked`, run side by side: 138 + 135 + 12 + 18 passed, 0 failed.
`page.mjs`: 48 kept and 10 new checks passed.
`specs preview sdlc-factory`: exit 0.

## Slices

| Slice | Commit | What changed | Check |
| --- | --- | --- | --- |
| 1 | `feat: every question of the router says why it is asked` | `questions.rs` (new): the reason as facts, its sentence, the question's file, the card. `sdlc.rs`, `proof.rs`: each route to a person names its facts. `hub.rs`: `GET /api/questions`; `dashboard.rs`: the same cards in `/api/ticket`. | `card_` tests in `tests/cycle.rs`; the `basis` of a question is the value the code before gave |
| 2 | `feat: questions from stalled, blocked, filed, and handed-over work say why` | `queue.rs`, `watchdog.rs`, `runner.rs`, `tickets.rs`, `cli.rs` | `card_` tests for each row of the table |
| 3, 4 | `feat: the lead leaves a note on one question, and its card says while it looks` | `factory queue leave`; the nudge and the brief name it; "still looking" from the lead's session and the time it was told | `card_shows_the_note_of_the_lead`, `card_note_...`, `card_of_no_ticket_takes_a_note_too`, `card_says_while_the_lead_is_looking`, and a unit test for its ends |
| 5 | `fix: a queue item and an event name the route, not what a status says` | `Route::place()` in the four texts "the route moved to ..." | `card_text_of_agents_is_on_the_card_alone`; it failed before (`evidence/leak-before.log`) |
| 6 | `feat: the card shows why it is asked, the lead's note, and what is recommended` | `app.js`, `app.css`: one card per question from one API object, text nodes only | `evidence/page.mjs` |
| 7 | `docs: the lead leaves the open question with a note; the card in the design` | the lead role, five skills, `docs/DESIGN.md` | `grep -rln "queue leave" specs/agents/lead skills docs/DESIGN.md`: the role, the five skills, the document |

Slices 3 and 4 are one commit: both change the same record and the same part
of `supervise.rs`.

## Criteria and their checks

| Criterion | Check |
| --- | --- |
| AC1 | `page.mjs` on a real hub with a bare remote, until the build step is queued again; `card_of_used_up_tries_has_the_reason_and_the_findings` |
| AC2, AC3, AC5, AC6 | the `card_says_...`, `card_counts_...`, `card_names_...`, and `card_without_a_record_...` tests |
| AC4 | `card_of_a_filed_question_shows_what_was_filed`, `card_of_a_handoff_names_the_seat_and_its_note` |
| AC7, AC8 | `card_shows_the_note_of_the_lead`, `card_note_is_refused_from_others_and_without_words` |
| AC9, AC10, AC13, AC15, AC16, AC17, AC19 | `page.mjs`, lines named by criterion |
| AC11, AC12 | `card_note_does_not_pass_to_the_same_question_asked_again`, `card_has_a_steps_questions_only_when_that_status_asked` |
| AC14 | `card_says_while_the_lead_is_looking`, `card_stops_saying_that_the_lead_looks`, and `page.mjs` |
| AC18 | `api_reads_answer_as_the_hub_does`, and the 401 list in `hub.rs` |
| AC20 | `card_text_of_agents_is_on_the_card_alone` |
| AC21 to AC23 | the grep of slice 7, and reading |
| AC24 | the gate commands below |

## Gate commands, on the final code

- `factory gate T-20`: pass (`cargo fmt --check && cargo clippy --all-targets
  --locked -- -D warnings`, and `cargo test --locked`).
- The same tests as four parts side by side: 134 + 138 + 12 + 18 passed, 0
  failed.
- `cargo run -- specs preview sdlc-factory`: exit 0.

- `node docs/sdlc/t-20/evidence/page.mjs src/web target/debug/factory`: 58 of 58
  `ok`, exit 0. 48 are the checks of T-17, kept as they were; 10 are new.
  `PART=kept` and `PART=new` run the halves side by side in about 35 seconds
  (`evidence/page-kept.log`, `evidence/page-new.log`). It is not part of the gate.

## Choices within the plan

- When the lead recommends an answer, the card's buttons use it even when the
  step has several questions and some have no recommendation.
- A recommendation of only blank space counts as none on the page.
- A question a person files at a terminal names no one and has the general
  reason, since only a seat can be named.
- A work item blocked on something that is no ticket does not show its block
  reason on the card. The table of the spec asks only which of the two it is.
- The lead's text is refused when it is too long, and filed text is cut.

## For verify

- The page reads what the dispatcher last fetched. After a push, the card
  follows at the next tick.
- "Still looking" needs tmux. Without it the card never says so.
- `factory queue leave` runs the router first. On a real instance it can close a
  question that the branch has already replaced. Use a temporary `FACTORY_HOME`.
- Not run: Firefox, Linux, and a real lead session.
