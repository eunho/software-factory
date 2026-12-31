# T-20: Show the reason and a recommendation on every question

## Problem

A person who opens "Needs you" often cannot tell why they are asked or what to
answer. When the factory itself asks, for example because a step used up its
tries, no step wrote a question, so the card shows a summary and an empty
field. The lead does write what is open and what it recommends, but into a file
the page does not show.

## Outcome

Every question card says in one plain sentence why it needs a person, whoever
asked. When the lead leaves a question to a person, its note and recommended
answer are on the card and work with the two recommendation buttons. While the
lead is still looking, the card says so. When nobody recommends an answer, the
card says that.

## Observed on the base (`979e773`)

From the code and this factory's own records. No browser run.

- Of 26 questions so far, 14 came from the factory and not from a step: 11 for
  used-up tries, 2 for files outside a step's lane, 1 for a result it could not
  follow.
- The router's reason is in the ticket's history and in the brief file
  `<ticket>-human.md`, not in the data of the card.
- That reason can hold an agent's own text. For T-10 it quoted a whole sentence
  an agent had put into the `next` field.
- The card takes questions and recommendations from whatever status is on the
  branch now. Nothing ties them to the question it shows.
- Two questions in a row can ask exactly the same: q-0070 and q-0071 of T-8 have
  the same fingerprint (`basis`).
- The lead answered or left its note 9 to 36 seconds after the question came, in
  the 7 cases on record.
- For a question filed with `factory queue create`, nothing records who filed it.
- The ticket page shows a card only for the first of several open questions.

## Terms

- **Question**: an open queue item for `human@<instance>`. Its id names it.
- **Step**: a phase, as the page calls it: "the build step".
- **Reason**: the one sentence that says why a person is needed.
- **Finding of the factory**: the router's exact reason, with paths and values.
- **Note**: what the lead writes when it leaves a question to a person.
- **Leave**: the lead's command that records a note (AC7).

## Acceptance criteria

The reason:

- AC1 (the T-18 case): the build step used 3 of 3 tries. The pushed status is
  verify `fail`, next `build`, with one major and one minor finding open and no
  questions. The lead has left a note with a recommended answer. The card on
  Needs you and the one on the ticket's page both show: a reason that names the
  build step and its 3 tries, both findings with their severity, the status
  summary, the note, the recommended answer, and both recommendation buttons.
  "Go with the recommendation" records the person's answer, closes this
  question, and the build step is queued again.
- AC2: every question has a reason that states the facts in the table below. A
  reason is made only of the factory's fixed words, names of steps and seats,
  ticket references, and counts.
- AC3: where the table says "+ finding", the finding of the factory is shown
  below the reason as separate text.
- AC4: a question that a seat filed or handed over names that seat and shows
  what it wrote: the body and body file, or the note of the handoff. A body file
  is read once, when the question is filed. Changing or removing the file later
  does not change the card. Text over 8,000 characters is cut, and the card says
  so.
- AC5: a question from before this change, or with a reason the table does not
  know, has the general reason of the last row, and can be answered as today.
- AC6: the card of a question the router asked lists the open findings of the
  pushed status with severity and title, blockers first, then majors. Fixed
  findings are not listed.

| Asked because | The reason says |
| --- | --- |
| A step is blocked, with questions | that this step waits for the person's answer |
| A step is blocked, without questions | that this step is blocked and wrote no question |
| A step ended with `next: human` | that this step leaves what comes next to the person |
| Tries used up | which step, and how many tries it had |
| Agent did not start | which step, and how many starts failed in a row |
| Stalled | that nothing is queued and nothing new came, and for how many minutes |
| A blocked item the factory cannot follow, or tickets that wait for each other | which of the two |
| Work taken back too often | that its agents stopped responding, and how often |
| Files outside the lane | which step changed files it may not change; + finding |
| Branch changed before triage ended | the same, and that an answer accepts the branch as it is; + finding |
| Result of verify or review does not count | which of the two; + finding |
| Result that cannot be followed (status, next, ticket, answers, JSON) | that the step's result cannot be followed; + finding |
| Branch history replaced | that; + finding |
| Factory's own checks cannot run | that; + finding |
| Merge or split not proven | that the factory cannot prove the ticket is finished; + finding |
| Ship is due with a blocker or major open | that, and how many |
| Ticket set to wait for a person | that |
| Filed or handed over by a seat | which seat |
| Anything else | that the factory needs a decision on this ticket or work; + finding, if there is one |

The lead's note:

- AC7: `factory queue leave <question>` records a note, from `--note <text>` or
  `--note-file <file>`, and optionally a recommended answer, from
  `--recommend <text>` or `--recommend-file <file>`. The question stays open and
  addressed to the person. Leaving it again replaces the note and the
  recommended answer together.
- AC8: it is refused, and records nothing, for anyone but the lead seat of that
  instance, a person at a terminal included; for an item that is not an open
  question, also when the branch already asks something else; for a missing or
  blank note; for a blank recommended answer; and for a text over 8,000
  characters. When the question is no longer open, the error names the open ones
  of that ticket.
- AC9: the card shows the note and the recommended answer under the lead's name,
  with their line breaks. "Go with the recommendation" sends
  `Go with the recommendation: ` and the text. "Edit the recommendation" loads
  the text alone, as it does for one question today. Both hold also when the
  step asked several questions: the lead's answer is one for all of them.
- AC10: when the step and the lead both recommend, both are shown, each with its
  author. The buttons use the lead's, and the card says so.
- AC11: a note is shown only on the question it was left for. After that
  question is answered or replaced, the next one of the ticket has no note, also
  when it has the same reason, status, and summary.
- AC12: a step's questions and recommendations are shown only on the question
  that this step's status caused. Not on one the factory asked while old
  questions were still in the status, not on one a seat filed, and not on an
  older question when a new status is already on the branch.
- AC13: a question without a ticket shows its reason, note, and recommended
  answer. It keeps its `queue show` command and has no buttons, as today.

While nobody has recommended anything:

- AC14: the card says that the lead is still looking only while all of this
  holds: the lead has left no note for this question; it was told of it, by a
  message or by a session started while the question was open; its session is
  still there; and that was less than 10 minutes ago. The person can answer all
  the while.
- AC15: a question with no recommendation from the step or the lead says that no
  recommended answer was given, or none yet while the lead is looking. With
  several questions, each one that lacks a recommendation says so, unless the
  lead's covers them all.
- AC16: a note that arrives while a person writes an answer appears without
  loading the page anew, and keeps the text, cursor, scroll position, and height
  of the field.

Where it is shown:

- AC17: the ticket's page shows a card for each open question of the ticket, with
  the same content as on Needs you. A locked page shows the same content.
- AC18: `GET /api/questions` returns every open question with all its card
  needs. `/api/ticket` returns the same for the questions of its ticket and
  keeps the fields it has. Both work with `factory api`, need the token where
  other `/api/` paths do, and never contact a remote.
- AC19: markup in a question, finding, note, recommended answer, or filed text is
  shown literally and is not run or rendered.
- AC20: a marker word put into a note, a recommended answer, a step's question, a
  finding title, and a status's `next` is in none of these: event lines, `/api/board`,
  `/api/queue`, `factory queue list` and `show` with and without `--json`, the
  hub's log, the message typed to the lead, and the comment on a GitHub issue.
  Leaving a question writes one event line with the references only.

Guidance, tests, documents:

- AC21: the message the lead gets about a question and the brief file both name
  `factory queue leave` with the question's id. The bundled lead role and the
  skills that describe questions to a person say: leave the question that is
  open with a note, and file a new one only when none is open.
- AC22: Rust tests cover a question by a step; by the factory without a note,
  with a note, and with an outdated note; a filed question; who may leave a
  note; each end of "still looking"; and AC20.
- AC23: `docs/DESIGN.md` describes the reasons, the note and where it is kept, its
  tie to one question, "still looking", the new command, and `/api/questions`.
- AC24: the repository's lint and test commands pass, and
  `cargo run -- specs preview sdlc-factory` succeeds.

## Edge cases

- The lead leaves a note at the moment the person answers: one of the two comes
  first. A late note is refused, and no answer is lost.
- The person sends the lead's recommendation while the lead replaces it: the
  text the person saw is what is recorded.
- The team has no lead, its session is gone, or tmux is missing: the card never
  says that the lead is looking.
- The status cannot be read: the card still has its reason and its field.
- The project is paused: a question and its note are shown as usual.

## Must stay the same

- Who may answer, what the lead may decide, and when a person is asked. A sent
  recommendation is the person's answer.
- `factory answer`, the `answer` action, and how answers reach the next step.
- What makes the router reuse or replace a question.
- The shape of `status.json` and the fields of `/api/board`.
- The words "Go with the recommendation" sends for a step's recommendations, and
  the rule that every question needs one for the buttons to show (T-17), unless
  the lead's covers them all.
- Proposal cards. They already say why they are there.
- A queue file written by the earlier version can still be read.
- The page stays plain JavaScript that puts text on the page only as text nodes.

## Non-goals

- Letting the lead decide more than it may today.
- Reading or converting notes already in brief files.
- Reasons on Home, in `factory ps`, or on GitHub issues.
- A recommended answer as a separate part of a question a seat files. The lead
  can add one with `factory queue leave`.
- Joining two questions about the same ticket into one card.
- Notifying a person outside the page.

## Known limits

- A question stays the same while the router keeps it. If somebody pushes other
  findings with the same summary, a note about the old ones stays on the card.
- "Still looking" says that the lead was told and is there, not what it is doing.
- To go with the step's recommendation where the lead gives another one, the
  person has to copy or write it.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| The note is tied to the question's id, not to its fingerprint | Two questions in a row had the same fingerprint | records, `ticket.md` |
| A command of its own, not free text in the brief file | The file has one name per ticket and is rewritten | `ticket.md` (brief) |
| Files are accepted as well as arguments | Notes have several lines and code marks, which a shell would change | factory default |
| Only the lead seat may leave a note | It answers for the operator today, and its name on the card is then always true. A person simply answers | `ticket.md` (brief), code |
| A note is required, the recommended answer is not | The lead may see what is open and still have no advice | factory default |
| Note and recommendation are in the ticket and question data only | The other outputs must not carry agents' text | `ticket.md`, `AGENTS.md` |
| The buttons use the lead's recommendation when both exist | It is the later one, and was written knowing the step's | factory default |
| Reason and finding are separate | The router's reason can hold an agent's text and is not a plain sentence | records |
| "Still looking" ends after 10 minutes | The slowest case took 36 seconds; this leaves room for a busy lead. The person can answer meanwhile | records, factory default |
| A filed question's file is read once, when filed | The hub must not serve whatever a path points to later | factory default |
| `GET /api/questions` for Needs you | A question without a ticket has no ticket data, and the board carries no text | code |
| All open questions on the ticket's page | "The same" as on Needs you | `ticket.md` |
| 8,000 characters per text | Far above the 100 to 150 words the skills ask for, and well within the size of an action | factory default |
| Bundled role and skills change here | The product's way to leave a question changes; it is not a fix for one ticket | `ticket.md` (brief) |

The sentences themselves are for build to write. The table fixes the facts.

## Verification notes

- Use a temporary `FACTORY_HOME`, repository, and port. Do not leave a note on or
  answer a question of the operator's running factory.
- Drive the page in a real browser. `docs/sdlc/t-17/evidence/page.mjs` shows a
  way with headless Chrome.
- For AC12, push a new status and read `/api/ticket` before the next tick.
- For AC14, use a private tmux server with a stand-in for the lead, and set the
  recorded time back instead of waiting.
- For AC19, use at least `<img src=x onerror=...>` and `</script>`.
- Keep the computer's name, home folders, and the page key out of evidence.

## Open questions

None.

## Follow-ups

- T-18 (in progress) changes the same files and adds a reason for the case that
  no harness may judge the code. Give it a row of its own if it lands first;
  until then the last row covers it.
- T-21 can use the reason for "why was this not merged automatically".
