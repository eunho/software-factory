# Plan: T-34

## Approach

One new module, one new case, one new field in two outputs, the page, and the skills.
No new command, action, or dependency. The spec can be built as written. Checked by
reading the code on the base (`5fc9d07`), not by a prototype.

- **`src/outside.rs`** holds the forms of the two fields, the rule (AC9), and the lines
  a person reads. The rule is a pure function of three JSON values: the list, verify's
  record, and review's record. `merging.rs` only calls it.
- **The list is kept like a risk, but replaced.** When `advance` accepts a finished
  define pass (`checked.finished`, phase `define`, status `pass`), it writes
  `merges/<ticket>/outside.json`, also when the field is missing: a new define pass
  without a list makes it "not said" again.
- **The record is kept in the verdict.** `proof::Verdict` (`verdicts/<ticket>/verify.json`
  and `review.json`) gets two optional fields: `proofs`, as the judge pushed it, and, for
  review, `after`: the commit of the verify verdict it followed. `record_verdict` writes
  them with the verdict, so a pass and its record cannot come apart, and what build or
  ship writes is never read.
- **Everything shown comes from one function**, so the card, the page, `ship-check`, and
  `merge` cannot differ. The lines are the `about` of the case. `merged.json` already
  copies the cases, also when an approval settled them, so the lines "as they were at the
  merge" need no record of their own.

### The rule

Input: the list, verify's `proofs`, review's `proofs`. Output: the lines, none when
nothing counts.

- The list is said when it is an object and every value is an array of non-blank strings.
  Anything else, and no file, is "not said".
- `how` counts only when it is exactly `real`, `real-data`, or `stand-in`. Every key of an
  object is a criterion of the record, whatever its value. A record that is no object has
  none.
- Review counts only where it says `stand-in`, and only when its `after` is the commit of
  the verify verdict now on record.
- Lines, criteria in natural order (`AC2` before `AC10`):
  1. list not said: `It is not on record what the ticket rests on outside`
  2. per `stand-in`: `AC1: <reason>`, or `AC1: proven with a stand-in only, and no reason was given`.
     Review's reason is taken when review says `stand-in` and gives one, otherwise verify's
  3. one line for all that were not said: `AC3, AC4: verify did not say how they were proven`
     (only when the list names something outside; criteria of the list and of verify's record)
- An id or a reason is put on one line: control characters and runs of white space become
  one space. Ids are cut at 40 characters, reasons at 300. A reason that is no string, or
  blank, is none.

### Traps found in the code

- `Status` must get no typed field for either: another form would make the whole file
  unreadable. Read both from `extra`.
- `record_verdict` returns early when the verdict on record has the same commit. That stays:
  the text at one commit cannot change.
- Times on record have whole seconds, so "the review pass after it" must be decided by
  `after`, not by comparing `at`.
- A new verify pass on the same code leaves the old `review.json` in place, because it still
  covers the code. Do not delete it (S2); `after` is what makes it not count.
- `judge` is also called at closure (`mark_closed`). Compare the verify verdict with the
  commit through `proof::covers`, which handles a base that has the ticket. A missing verdict, or
  one that does not cover the commit, is an empty record. One that cannot be read or compared
  is `cannot-tell`, as is an `outside.json` that cannot be read.
- `merge_brief` writes `Case::line()` into the body file of the human queue item. For
  this case it gets the fixed words and "listed on the ticket's page" (AC16).
- `Judged::open_cases` is empty once approved, so `ShipCheck` needs a field of its own.
- The page joins `about` with commas. Reasons contain commas, so this case is a nested list,
  on the card and in what `ship-check` and `merge` print.
- `docs/sdlc/t-22/evidence/page.mjs` belongs to another ticket: do not change it. Its part
  with a real hub has statuses without a list, so with this change it meets one more case.
  Its part with made-up data must still pass.

### Words

| Where | Text |
| --- | --- |
| `Kind::StandIn` (`stand-in`), `words()` | `outside dependencies not proven for real` |
| `CASES` on the page | `Not everything it rests on outside is on record as tried for real` |
| JSON of `/api/ticket` and `ship-check` | `stand_ins`: an array of lines |

The fixed words are also true when the list is not said.

## Slices

Each slice changes its part of `docs/DESIGN.md` in the same commit.

### Slice 1: a stand-in on record stops a merge without a person

- Criteria: AC2, AC7 (forms), AC9 to AC12, AC16 (events, routes, queue), S1 to S4.
- Changes:
  - `src/outside.rs` (new, in `src/lib.rs`): the forms, the rule, the lines, `record_list`.
  - `src/proof.rs`: the two fields of `Verdict`, filled in `record_verdict`.
  - `src/sdlc.rs`: call `record_list` beside `record_risk`; the brief.
  - `src/merging.rs`: `Kind::StandIn` after `NoRisk`, and its case in `cases`.
  - Tests there: `Desk::new` records the list `{}`. In `tests/cycle.rs`, the define status of
    `at_ship` and of `merging_asks_again_when_the_code_changed_after_an_approval` gets
    `"outside": {}`. No assertion changes.
  - `docs/DESIGN.md`: home layout, `status.json` fields, verdicts, the table of cases, the rule.
- Tests first:
  - `outside_` unit tests: each form of the list and the record, each row of AC9, the weakest of
    verify and review, an `after` that does not match, an id only the record has, the order, and
    long, blank, and many-line reasons.
  - `merging_` unit tests: the case alone for rows 1 to 3; none for an empty list without a record;
    `cannot-tell` for an unreadable file; old `verify.json` and `merged.json` texts still load.
  - `merging_stand_in_…` in `tests/cycle.rs`, with "Merge it when it is proven" on: exit code 3 and
    the command did not run; both fields changed by plan, build, and ship change nothing; an
    approval settles it; verify again for real ends it; verify again on the same code keeps the
    approval; no reason or id in `events.jsonl`, queue items with their body files, or `/api/board`.
- Check: `cargo test --locked outside_ && cargo test --locked merging_` -> all pass.
- Risk / rollback: the riskiest seam, so first. An error could let a ticket merge without a person,
  or ask about every ticket. Revert the commit; the files it wrote are ignored by the base version,
  except a `merged.json` or `step.json` with the new case (known limit in the spec).

### Slice 2: ship-check and merge print the lines

- Criteria: AC15 (command), AC16 (what may print them).
- Changes: `ShipCheck.stand_ins` in `src/sdlc.rs`, filled from the judged cases whether or not an
  approval covers the commit, and when the code is merged already from `merged.json`;
  `src/cli.rs`: `print_cases` with the nested list, a part "for the pull request" in `ship-check`,
  and `stand_ins` with `--json`; `docs/DESIGN.md`, CLI contract.
- Check: `cargo test --locked merging_stand_in` -> passes, with the text and the JSON of
  `ship-check` before and after an approval, and exactly the output of today when nothing counts
  (apart from `"stand_ins": []`).
- Risk / rollback: low. Revert the commit.

### Slice 3: the card and the ticket's page show the lines

- Criteria: AC13, AC14, AC18 (setting on Projects).
- Changes:
  - `src/dashboard.rs`: `stand_ins` in `/api/ticket`. Before a merge: the lines once a verify verdict
    is on record. After it: those in `merged.json`, unless verify passed again later. A closed
    ticket without `merged.json`: none.
  - `src/web/app.js`: `CASES`; the nested list on the merge card; a card "Not tried for real" on the
    ticket's overview when there are lines; the text of the setting. Text goes in as text nodes
    through `h`, never as HTML.
  - `docs/sdlc/t-34/evidence/page.mjs`: headless Chrome with a profile, home, hub, and remote of its
    own, taking what it needs from T-22's script.
  - `docs/DESIGN.md`: the page and the API table.
- Check:
  - `cargo test --locked merging_stand_in` -> passes, with `/api/ticket` after verify's pass, while
    the question is open, after the merge, and for a ticket merged earlier.
  - `cargo build && node docs/sdlc/t-34/evidence/page.mjs src/web target/debug/factory` -> exit code
    0: card, page before and after the merge, a reason with HTML in it shown as text, none when
    nothing counts.
  - `node docs/sdlc/t-22/evidence/page.mjs src/web` -> exit code 0.
- Risk / rollback: low. Revert the commit.

### Slice 4: the skills ask for the list, the real thing, and the record

- Criteria: AC1, AC3 to AC8, AC15 (ship), AC17, AC18, and the contract test of AC19.
- Changes:
  - `factory-sdlc-contract`: both fields in the `status.json` example and described; the case in
    "Human gates"; who may write what, and that later steps carry the fields on unchanged.
  - `factory-define`: the section **Outside dependencies** in the process and the template, and
    `outside` with every criterion, `[]` included.
  - `factory-verify`: AC3 to AC8. The limits of AC4 stand in one list, before the step that runs
    the proofs.
  - `factory-review`: AC17. Review changes only entries it sets to `stand-in`, with a reason.
  - `factory-ship`: after `ship-check`, put its lines in the pull request, before stopping or merging.
  - `factory-sdlc`, `review-team`, and the roles of define, verify, review, and ship
    (`specs/agents/*/guidance/role.md`): agree with the above. The line "Inconclusive is not a pass"
    stays; "with a stand-in only" and a reason is a pass.
  - `README.md`, "When a ticket is ready to merge".
  - `docs/DESIGN.md`: tests and the two known limits from the spec.
  - Test `outside_skills_use_the_words_of_the_code`: takes the JSON example out of the bundled
    contract skill, reads it with the functions of slice 1, expects a said list and known `how`
    words, and looks for the field names and the three words in the define, verify, and review skills.
- Check:
  - `cargo test --locked outside_` and `cargo test --locked skills` -> pass.
  - `cargo run -- specs preview sdlc-factory` -> exit code 0.
  - `grep -rniE "in any case|risk kept|kept for people|protected path" README.md skills specs docs/DESIGN.md src/web/app.js`
    -> every text that lists when a person is asked names the new case.
- Risk / rollback: a skill that is unclear makes verify spend a limit or leave private data in
  evidence. Keep the limits short and absolute. Revert the commit.

### Slice 5: the whole on real status files

- Criteria: AC2, AC7, S3 on real data, AC19.
- Changes: `docs/sdlc/t-34/evidence/statuses.*`, a script that clones this repository into a temporary
  folder, makes a home of its own, and runs `factory route` from the base build and from this
  branch's build on every earlier `status.json`, as it is and with both fields added in a good and in
  a wrong form. It prints counts only. Fixes, if it finds any.
- Check: the script -> the same route from both builds for every file, and a said list read from
  this ticket's own status. Then the gate commands.
- Risk / rollback: none for the product.

## How verify can prove it

- Read and follow the changed skills **on the branch** (`skills/factory-*/SKILL.md`), not what
  `factory skills show` of the installed version prints. Write `proofs` for AC1 to AC19 and S1 to S4
  in this ticket's `status.json`: that is the real sample for AC7.
- CLI and merges: the built `target/debug/factory` with a `FACTORY_HOME`, remote, and project of its
  own. Never choose, approve, or merge in the operator's running factory.
- Page: `docs/sdlc/t-34/evidence/page.mjs` with the built binary, and real Chrome.
- Status files: the script of slice 5, with the record verify itself pushed as one more sample.
- AC1, AC3 to AC6, AC8, AC17, AC18: by reading the texts. That agents follow them is not claimed.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`
- `cargo run -- specs preview sdlc-factory`

## Follow-ups

- The two under "Later work" in the spec: refuse to complete a define or verify step without its list
  or record, and have build make stand-ins after a real sample. Ship files them if verify or review of
  this ticket shows the need.
- T-35 may change `tests/cycle.rs` and `docs/DESIGN.md` too. Whichever lands second merges the base.
