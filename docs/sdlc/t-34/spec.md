# T-34: Verify against the real outside programs and data

Risk: **high**. This changes when a merge needs a person, and it has verify read
real data, which can be private.

## Problem

Verify proves each criterion on our own program. Nothing tells it to look at the
programs, services, and data outside the repository that ours depends on. On T-24
the first verify passed with a stand-in for Codex. With real session files, 0 of
130 past runs were matched. Only review noticed.

That verify did write "All proofs used stand-ins for both programs", but in prose
that nothing reads. Such a ticket is merged without a person today when "Merge it
when it is proven" is on.

## Outcome

Verify uses the real outside thing, or data it really wrote, wherever that costs and
changes nothing. Where that is not possible, the ticket says for which criterion and
why, and a person decides about the merge.

## Terms

- **Outside**: a program, service, file format, or data source that is not part of
  the repository and that a criterion rests on. What every check runs for real anyway
  does not count: the operating system, the toolchain, and pinned libraries.
- **For real** (`real`): the outside thing itself ran or answered in the proof. For a
  criterion with nothing outside: nothing in the proof was replaced.
- **On real data** (`real-data`): our program worked on what the outside thing really
  wrote or sent earlier, unchanged.
- **Stand-in** (`stand-in`): something made for the proof takes its place, such as a
  fake program, a made-up file, or a made-up answer.
- **List**: what define writes, each criterion with what it rests on outside.
- **Record**: what verify writes, each criterion with how it was proven.

## Acceptance criteria

Naming what is outside:

- AC1: the define skill asks for a section **Outside dependencies** in every spec, and
  its template has it. The section names each outside thing, the criteria that rest on
  it, and how it can be tried for real within the limits of AC4, or why it cannot.
  When there is nothing, it says "None".
- AC2: define also writes the list in `status.json`, as `outside`. It is an object with
  every criterion that verify has to prove, and the names of what it rests on:

  ```json
  "outside": {"AC1": ["Codex session files"], "AC2": []}
  ```

  `{}`, or only empty lists, says that nothing is outside. A missing list, or one in
  another form, is "not said". The factory keeps the list of the define pass it
  accepted last. What a later step writes in this field changes nothing.

Trying it for real:

- AC3: the verify skill tells verify to try each outside thing for real or on real
  data, also one that the spec does not name, and to use a stand-in only where AC4
  leaves no other way. `verify.md` says for each how it was tried, with the version of
  the program or the kind and number of real samples.
- AC4: the skill sets the limits. Verify only reads real data. It causes no costs,
  uses up no limit, sends no message, and changes nothing outside the ticket's own test
  setup. So it sends no request that is billed or that counts against the usage limit of
  a plan, such as a prompt to a model. A free read, such as of a public page, is fine.
  It asks nobody for a way around this.
- AC5: the skill tells verify to compare every stand-in that a criterion rests on,
  those in the test suite included, with a real sample where one exists. A difference
  that makes our program behave differently is a finding, as severe as that effect.
- AC6: the skill tells verify to look at real data through commands that print only
  counts, versions, and the names of fields and record types. No secret and no content
  of real data is in the evidence, `verify.md`, a finding, a reason (AC7), or the pull
  request.

The record:

- AC7: verify writes for every criterion how it was proven, in `status.json` as
  `proofs`:

  ```json
  "proofs": {
    "AC1": {"how": "stand-in", "why": "Codex was replaced: a real stop would use up the limit"},
    "AC2": {"how": "real"}
  }
  ```

  `how` is `real`, `real-data`, or `stand-in`. A criterion that rests on several
  outside things gets the weakest. With a stand-in, `why` says in one sentence what was
  replaced and why it could not be tried, so that a person understands it without the
  spec. Where verify keeps an earlier verdict because the code did not change, the
  entry stays too.
- AC8: "with a stand-in only" is a pass and no finding when its reason holds. It fails
  neither verify nor review. A criterion without any proof is still a finding, as today.
- AC9 (the rule): these criteria count as proven with a stand-in only:

  | The list | What counts |
  | --- | --- |
  | names something outside | every criterion in the list or the record, unless verify says `real` or `real-data` for it and review does not say `stand-in` |
  | says that nothing is outside | only a criterion for which verify or review says `stand-in` |
  | is not said | the ticket as a whole, and each criterion for which verify or review says `stand-in` |

  A missing entry, another word for `how`, or a record in another form says nothing
  about how a criterion was proven. It does not make the status unreadable or stop the
  ticket before its merge.
- AC10: what counts is the record of the verify pass that covers the commit to be
  merged, weakened where the review pass after it says `stand-in`. Review cannot make a
  criterion stronger. A later verify pass replaces both, so a criterion that it proves
  for real no longer counts. What build or ship writes there changes nothing.

The merge:

- AC11 (main case): "Who approves a merge" has one more case, `stand-in`. It holds when
  anything counts under AC9. The ticket is then not merged without a person, also under
  "Merge it when it is proven": `factory merge` ends with exit code 3 and does not run
  the command. The case is listed beside every other one that holds, and an approval
  settles it as it settles them.
- AC12: a ticket whose list says that nothing is outside, and with no `stand-in` on
  record, is merged as today, also when verify wrote no record.

What a person sees:

- AC13: the question before the merge names each criterion that counts, with its
  reason. It says so when verify gave no reason, and when verify did not say how (these
  may share one line). When the list is not said, it says that it is not on record what
  the ticket rests on outside.
- AC14: the ticket's page shows the same lines as soon as the factory has accepted
  verify's pass, and after the merge as they were at the merge. Where nothing counts,
  and on tickets merged before this is installed, it shows none.
- AC15: `factory ship-check` lists the same lines, as text and with `--json`, also
  once a person has approved. The ship skill tells ship to put them in the pull request
  before it stops for a person or merges.
- AC16: events, queue items, the board, routes, and issue comments name the case in
  fixed words only. Ids of criteria and reasons are on the page, in `factory api`, and
  in what `ship-check` and `merge` print.

Review:

- AC17: the review skill tells review to check what verify recorded:
  - the list leaves out nothing outside that a criterion rests on. Where it does, and
    verify did not prove that criterion for real or on real data, review sets its entry
    to `stand-in`;
  - the evidence shows each `real` and `real-data`. Where it does not, review sets that
    entry to `stand-in`;
  - the reason of each stand-in holds, and it was compared (AC5). When the real thing
    could have been tried within AC4, review tries it itself if that is cheap. Otherwise
    that is a major finding;
  - a secret or private content in evidence is a blocker.

Documents and tests:

- AC18: every text that says when a person is asked before a merge names the new case:
  at least the setting on Projects, `README.md`, the contract and `factory-sdlc`
  skills, and `docs/DESIGN.md`. The contract skill describes both fields. The roles of
  define, verify, review, and ship, and the `review-team` handbook, agree with the
  skills. `docs/DESIGN.md` describes the fields, what the factory keeps, the rule, the
  case, where it is shown, and the limits below.
- AC19: Rust tests cover the forms in AC2 and AC7, each row of AC9 with no other case
  present, AC10 to AC12, the data behind AC13 to AC15, AC16, and S3. One test reads the
  example in the contract skill with the factory's own reader, and checks that the
  skills use the field names and words of the code. What they ask of an agent is proven
  by reading them. The repository's lint and test commands and
  `cargo run -- specs preview sdlc-factory` pass.

## Must stay the same

- S1: every other case, the choice, approvals, the merge step, and how a ticket is
  closed. Their tests keep what they assert. Only their made-up statuses get a list and
  a record.
- S2: what makes a ticket proven, and the routing. There is no new step or status.
- S3: statuses and records written before this still load. With the two fields in any
  form, a status stays as readable as without them.
- S4: the factory itself opens no real data and contacts nothing outside for this.

## Edge cases

- A ticket was past define when this is installed: its list is not said, so a person is
  asked once before its merge, also when a new verify proves all for real. `no-risk`
  works the same way.
- A team with its own skills that do not write the list: a person is asked before each
  of its merges until they do.
- Plan sends the ticket back to define: the new list replaces the old one.
- The record has a criterion that the list lacks: the same rule holds for it. Ids are
  compared as they are written.
- The base moves and is merged in cleanly: the passes still cover the code, and the same
  lines are shown.
- Verify runs again on the same code after a person approved: the approval still counts.

## Outside dependencies

| Outside | Criteria | How it can be tried for real |
| --- | --- | --- |
| Status files as agents write them | AC2, AC7, S3 | On real data: run the built factory with a home of its own on a clone of this repository. This ticket's branch has a real list since define, and verify adds the first real record. The 623 earlier statuses on 21 ticket branches have neither |
| A web browser | AC13, AC14 | For real: headless Chrome with a profile of its own, as in `docs/sdlc/t-22/evidence/page.mjs` |

No criterion claims that agents follow the changed skills, or that a pull request on
GitHub has the lines. Trying that in verify would use up a limit or change something
outside. The verify, review, and ship of this ticket are the first real use.

## Non-goals

- Accounts or sandboxes made for testing outside services (ticket).
- A check by the factory that a record is true or that evidence is clean. Verify does
  this and review checks it.
- A setting that turns the case off.
- New duties for triage, plan, or build.
- Checking production after a merge (GitHub issue 34).

## Findings on the base

Base `5fc9d07`. The first one was run through the CLI in a throwaway copy; the others
were read.

- With "Merge it when it is proven" on, a ticket of risk `low` had a list that names a
  service and a record with `stand-in`. `ship-check` said that no person is needed,
  `merge` ended with 0, the mark was `alone`, and nobody was asked. It was the same with
  both fields in another form, so define can write the list before this is installed.
- At least 9 of the 17 verify reports on the base say that something outside was replaced
  and not tried for real (T-8 to T-11, T-17, T-18, T-20, T-22, T-24), each in its own
  words.
- Later steps edit `status.json` in place. T-22's `risk` is in every status from define's
  pass to the end, 87 in all. So the file does not tell which step wrote an entry.
- After a fix, verify often judges only what changed and keeps the other verdicts (T-22).
- `ship-check` lists no case once an approval covers the commit (`Judged::open_cases`).
  The lines for the pull request (AC15) need a place of their own.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| The list and the record are fields in `status.json`, and the factory keeps what each pass wrote, as with `risk` | The factory cannot read prose, and later steps carry a field on | triage assumption, findings |
| The list has every criterion, not only those that rest on something outside | Otherwise nobody notices one that verify left out | ticket: a result that does not say counts as a stand-in |
| A list that is not said asks a person | Silence does not prove that there is nothing | triage assumption; `no-risk` in T-22 |
| `stand-in` counts also when the list says that nothing is outside | Define can overlook something | ticket |
| The weakest counts, among several outside things and between verify and review | It asks rather than misses, and a wrong entry needs no extra round | T-22's rule for risks |
| No request that counts against a plan's limit, however small | The same limit keeps the agents working | ticket; T-24 |
| Real data is looked at through counts and names only | What an agent reads also goes to its model's provider | factory default |
| An approval covers this case like the others | One rule for what an approval covers | T-22, A11 |
| One ticket, not split | The record, the rule, and the case are of no use alone | factory default |

For the person who approves this merge, what matters most: about every second ticket of
this repository would have had such a criterion, and a team whose skills do not write the
list is asked before every merge. This repository asks before every merge anyway.

## Open questions

None. The ticket is the person's written authority for the new case, for what counts when
verify does not say, and for what verify may not do. Where it leaves a detail open, this
spec takes the reading that asks a person more often.

## Follow-ups

Known limits to record in `docs/DESIGN.md`:

- The factory does not check that a record is true. An entry that verify should have
  changed and did not stands until review sees it.
- After going back to an older factory, the records of a merge with this case cannot be
  read there.

Later work, if it turns out to be needed:

- Refuse to complete a define or verify step whose list or record is missing, as is done
  today for a result that the router cannot follow. The agent then adds it, and no person
  is asked.
- Have build make its stand-ins after a real sample from the start. Verify's comparison
  finds a difference one round later.

## Note for plan and build

- `merging::record_risk` and `proof::record_verdict` are where a finished pass is taken
  in, and `merging::cases` is where a case is added. A typed field in `Status` would make
  the whole file unreadable when an agent writes another form. Read both from `extra`.
- The cases are also listed in `src/web/app.js` (`CASES`, and the text of the setting).
- Verify and review of this ticket follow the changed skills on the branch, not the
  installed ones, and write `proofs` for this ticket. That is the real sample for AC7.
- Test with a `FACTORY_HOME`, repository, and port of their own. Never change a choice,
  approve, or merge in the operator's running factory.
- T-35 is under way and may change `tests/cycle.rs` and `docs/DESIGN.md` too. Whichever
  lands second merges the base.
