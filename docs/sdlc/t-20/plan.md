# Plan: T-20

## Approach

A new module, `src/questions.rs`, a new command, two API reads, and the page's
card. No new dependency. The spec can be built as written; three readings are
below. Checked by reading the code on the base (`979e773`), not by a prototype.

- **One file per question**, `instances/<i>/questions/<item id>.json`: why it was
  asked, the finding of the factory, what a seat wrote, the lead's note, and when
  the lead was told. Nothing is added to `QueueItem`: `/api/queue`,
  `queue list`, and `queue show --json` print the whole item, so a new field
  there would break AC20. No file, or one that cannot be read, means the general
  reason (AC5).
- **The reason is kept as facts and written as a sentence when it is read.** An
  enum `Why` holds the kind and its step, seat, or counts. Its serde tag has an
  `other` variant, so an unknown kind reads as the general reason.
- **`RouteKind::Human` gets `why` beside `reason`.** `reason` keeps its text,
  since `Route::key()` and the question's `basis` are made from it. Both must stay
  the same, or the update asks every open question anew.
- **A step's questions belong to the item whose `basis` they produce.** The router
  already hashes route label, reason, questions, and summary. Move that into one
  function and compare: the card shows a status's questions only if the status is
  blocked, or its `next` is `human`, and gives the item's `basis`. This settles
  AC12 without new state, also for questions from before the change.
- **The file is written under the queue lock, before the queue is saved**, as run
  records are. Every way an item reaches a person writes the file anew, so a
  crash, a reused id, or a second handoff leaves no old note behind.

### Traps found in the code

- `Route::label()` holds the router's reason, and with it a status's `next`. The
  router passes it to `withdraw_stale_for_ticket` and `complete_if_blocked`, which
  put it into the item's outcome and history and into a `queue-withdrawn` event.
  AC20 fails there today (slice 5).
- The phase in a blocked status is the agent's text and is not checked. Use it in
  a reason only if it is `triage` or one of `PHASES`; otherwise say "a step".
- The label `scope` covers three cases: files outside the lane, a replaced
  history, and a result no run of that step reported. Each needs its own `Why`.
- The brief file is written before the item has an id, and AC21 wants the id in
  it. `create_item_once` refuses a missing file, so write it again after the
  create, before the lead is told.
- `create_item` also runs inside a seat's own `factory advance`. Never take
  `FACTORY_SEAT` there as the one who filed: only `queue create` and a handoff
  name a seat.
- `tmux display-message -t '=<name>:'` for a session that does not exist prints an
  empty line and exits 0 (measured). Empty is "no session".

### How the spec is read

- A result that no run of the step reported counts as "a result that cannot be
  followed", with the finding.
- The status summary and findings (AC1, AC6) are on every card whose item the
  router made and no seat handed over. Tries used up and work taken back are such.
- The lead is not "still looking" at a question it filed itself: it has said what
  it has. AC14 says when the card may say so, not that it must.

### With T-18

It changes the same files and is in build. After a merge of it, `Human { reason }`
patterns no longer compile (good, each is then seen), its hold for "no harness may
judge the code" needs a `why`, and `take_back` has a longer note. Give that case
its own row, as the spec's follow-ups say. If T-20 lands first, nothing is needed.

## Slices

Name every new Rust test `card_...`. Each slice ends with its check and
`cargo fmt --check` passing, committed and pushed.

### Slice 1: the router's questions can be read with their reason

- Criteria: AC3, AC5, AC6, AC12, AC18; AC2 for all rows the router decides
- Changes:
  - `questions.rs`: `Why`, its sentence, the file, and `card(...)`, the JSON of one
    question: id, instance, ticket, summary, phase, created_at, reason, finding,
    status summary, open findings (blocker, major, the rest), the step's questions.
  - `sdlc.rs`, `proof.rs`: `why` at each place that makes a `Human` route, also in
    `decide()`. `NewQueueItem` takes the reason; `create_item_once` writes the file.
  - `dashboard.rs`, `hub.rs`: `GET /api/questions` as `{"questions": [...]}` over
    all instances; `questions` in `/api/ticket` has the same objects and keeps `id`
    and `created_at`. Read each ticket's status once per request, never fetching.
    An unreadable status or ticket leaves reason and id.
- Tests: one per router row, with the exact facts; an invalid phase; old questions
  still in the status when tries run out; a new status pushed but not yet routed;
  no file; an unknown kind. Add `/api/questions` to
  `api_reads_answer_as_the_hub_does`, and one read without a token where the hub
  needs one.
- Check: `cargo test --locked card_` -> pass, more than 0 run; then
  `cargo test --locked --lib sdlc::` and `cargo test --locked --test cycle api_`
  -> pass, with no existing assertion changed but the added path
- Risk / rollback: the riskiest seam. A changed `reason` text asks open questions
  again; test that the `basis` of a blocked status equals a literal value taken on
  the base. Revert the commit.

### Slice 2: every other way to a person has its reason

- Criteria: AC4; the rest of AC2
- Changes:
  - `tickets::Hold` gets an optional `why`; `escalate_ticket` and
    `escalate_idle_ticket` take one (watchdog: stalled with the minutes since the
    last item closed, cannot follow, wait for each other; runner: failed starts).
    A hold without it has the general reason and its text as finding.
  - `queue.rs`: `take_back` (step's agents, `retries`), `unblock` to a person, and
    `handoff_item` to a person (the seat and its note).
  - `cli.rs`, `queue create` for a person: the calling seat, the body, and the body
    file. Read the file before the lock, only if it is a regular file, and only as
    much of it as 8,000 characters can take. Body and file are cut separately, each with a mark
    that it was cut. Filed at a terminal: the general reason and the text.
- Check: `cargo test --locked card_`, then
  `cargo test --locked --lib watchdog:: && cargo test --locked --lib queue::` -> pass
- Risk / rollback: an item moved without its file shows a general reason, never a
  wrong one. Revert the commit.

### Slice 3: the lead leaves a note on one question

- Criteria: AC7, AC8, AC11, AC21 (message and brief file)
- Changes:
  - `cli.rs`: `queue leave <question>` with the four options, each pair exclusive.
    It prints the id only.
  - `questions.rs`: check the texts and the caller first (the calling seat is
    `seat_for_role("lead")`; no `FACTORY_SEAT` is refused). Then advance the ticket
    as `answer_question` does, ignoring its error, so a replaced question is closed.
    Then, under the queue lock, check that the item is open and for a person, and
    replace note and recommendation together. Too long is refused here, not cut.
    Line ends become `\n`.
  - One event, `question-left`, with the id and ticket.
  - `supervise::nudge_text` and the brief file name the command with the id.
- Tests: `tests/cycle.rs` through the real CLI: the lead, another seat, no seat; a
  closed item, a work item, a status that already asks something else (the error
  names the new question); blank and long texts; leaving twice; the same block
  asked twice in a row, where the second has no note.
- Check: `cargo test --locked card_`, then
  `cargo test --locked --lib supervise::` -> pass
- Risk / rollback: a note on the wrong question. The id and the check under the
  lock prevent it. Revert the commit.

### Slice 4: the card knows whether the lead is still looking

- Criteria: AC14
- Changes:
  - `nudge_item` records the time after the line was typed, for a person's item only.
  - A session started while the question was open: compare tmux's
    `#{session_created}` with `created_at`. This covers `factory up` and the
    on-demand start, and needs no record.
  - `looking` in the card's JSON, from a pure function of note, filer, time told,
    session start, and now.
- Tests: the function for each end (note, 10 minutes, no session, never told, filed
  by the lead); one with a private tmux server and a stand-in for the lead.
- Check: `cargo test --locked card_` -> pass
- Risk / rollback: the card says it wrongly for at most 10 minutes. Revert the commit.

### Slice 5: agents' text stays out of the public outputs

- Criteria: AC20
- Changes, `sdlc.rs`: the four "the route moved to ..." texts name only the kind of
  route and its step ("a person", "build", "done", "the gate"). `label()` stays for
  packets and the commands' own output.
- Tests: one flow with a marker in the note, the recommended answer, a step's
  question, a finding's title, and `next`, the last with a work item queued so that
  it is withdrawn. Look in all outputs AC20 names. For the GitHub comment, use the
  `gh` stand-in of `labelled_issues_become_tickets_and_hear_back`.
- Check: `cargo test --locked card_` -> pass. The test fails without the change:
  run it once with the old text and keep the output in `evidence/leak-before.log`.
- Risk / rollback: none for routing; nothing reads these texts. Revert the commit.

### Slice 6: the page shows it

- Criteria: AC1, AC9, AC10, AC13, AC15, AC16, AC17, AC19
- Changes, `app.js`, `app.css`:
  - `questionCard` takes one object of the API. Needs you reads `/api/questions`
    instead of each ticket; the ticket's page draws one card per question.
  - Order: reason, finding, findings, status summary, the step's questions, what a
    seat wrote, the lead's note and recommended answer, "still looking" or "no
    recommended answer", field, buttons.
  - `reply()`: the lead's recommendation replaces the step's for both buttons, once
    for all questions. Without one, the rule and words of T-17 stay.
  - All of it as text nodes with `white-space: pre-wrap`, never through `markdown()`
    or `inline()`.
  - The new data is part of what `refresh()` compares, or a late note is not drawn.
- Harness: copy `docs/sdlc/t-17/evidence/page.mjs` to `docs/sdlc/t-20/evidence/` and
  serve `/api/questions` in it. Keep its checks: they hold what T-17 promised. The
  t-17 copy stays as it is and cannot drive the new page. Add checks named by
  criterion, and AC1 with a real hub, a temporary home, and a bare remote, up to the
  build step being queued again.
- Check: `cargo build --locked && node docs/sdlc/t-20/evidence/page.mjs src/web target/debug/factory`
  -> exit 0, no line that is not `ok`, and at least one line for each criterion above
- Risk / rollback: a person's text is lost, or an answer goes to another question.
  The kept checks cover the first; the field's name holds the question's id.
  Revert the commit.

### Slice 7: guidance and the design document

- Criteria: AC21 (role and skills), AC22, AC23, AC24
- Changes:
  - `specs/agents/lead/guidance/role.md` and the skills `factory-human`,
    `factory-queue`, `factory-decide`, `factory-sdlc`, `orchestration-team`: leave
    the open question with a note; file a new one only when none is open.
  - `docs/DESIGN.md`: module map, home layout, Queue (human items, `leave`), Router
    and advance (reasons, brief), HTTP server (`/api/questions`, which paths carry
    text), the card under "Locked and unlocked", CLI contract, Tests, Known limits.
  - Go through AC22's list and add what is missing.
- Check: `grep -rln "queue leave" specs/agents/lead skills docs/DESIGN.md` -> the
  role, the five skills, and the document; then the gate commands
- Risk / rollback: text only. Revert the commit.

## Verification surface

- API and CLI: a built `factory` with its own `FACTORY_HOME`, repository, port, and
  `TMUX_TMPDIR`. `factory api /api/questions` shows a card's data without a hub.
- Page: the harness of slice 6, in headless Chrome.
- The time told is in the question's file and can be set back for AC14.
- Never against the running factory of the operator.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`
- `cargo run -- specs preview sdlc-factory`

## Follow-ups

- Question files are kept after the question closes, as run records are. They are
  small; removing old ones can come with a cleanup of both.
- T-18 and T-21: see the spec.
