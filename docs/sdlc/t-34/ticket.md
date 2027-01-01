# T-34

## Ticket (quoted data)

> Verify against the real outside programs and data, and say where that was not possible
>
> From https://github.com/eunho/software-factory/issues/33
> 
> Verify proves each criterion on our own real program, but its rules say nothing about the outside programs and data ours depends on. On T-24 the first verify passed with a stand-in for Codex. With real session files the feature matched 0 of 130 runs. Only the review noticed.
> 
> **Wanted:** verify uses the real outside program, service, or data where it can. Where it cannot, the ticket says so, and a person decides about the merge.
> 
> **Done when**
> 
> - The spec names each outside program, service, file format, or data source the change depends on, and how it can be tried for real.
> - Verify tries each of them for real, or on real data that is already there. It only reads such data. It never causes costs, uses up a limit, sends messages, or changes anything outside the ticket's own test setup to do so.
> - For each criterion verify records how it was proven: for real, on real data, or with a stand-in only, and in the last case why.
> - A stand-in is compared with a real sample where one exists. A difference that matters is a finding.
> - "With a stand-in only" does not fail the ticket. It is shown on the ticket's page, in the question before the merge, and in the pull request.
> - A ticket with such a criterion is not merged without a person, also when "Merge it when it is proven" is on. It is one more case in "Who approves a merge", with the criteria named.
> - A verify result that does not say how a criterion was proven counts as "with a stand-in only". A ticket without outside dependencies is not affected.
> - Evidence holds no secrets and no private content of the real data.
> - Review checks what verify recorded. Tests cover each point. The bundled skills and `docs/DESIGN.md` are updated.
> 
> Depends on T-22, which adds the cases.
> 
> **Not now:** accounts or sandboxes made for testing outside services.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: define names each outside program, service, file format, and data source a change depends on; verify tries them for real or on existing real data, read only, and records per criterion how it was proven. A criterion proven with a stand-in only does not fail the ticket, but is shown on the ticket's page, in the merge question, and in the pull request, and needs a person's approval to merge.
- Verified on base `5fc9d07`:
  - The T-24 account is true. Its first verify (`500d962`, `docs/sdlc/t-24/verify.md`) passed and says "All proofs used stand-ins for both programs" and "no real session file was read". The first review (`5d4df24`, `docs/sdlc/t-24/review.md`) found as blocker r1 that 0 of 130 past Codex runs were matched to their session file.
  - That verify did name the stand-ins, in prose under "Not proven". Nothing read it: the gap is that the record has no fixed form and no effect on the merge.
  - Not there yet: the verify skill asks for proof "on the real artifact" and never mentions outside programs or data, stand-ins, or a read-only rule. The define, review, and ship skills do not mention them either.
  - The merge cases in `docs/DESIGN.md`, "Who approves a merge", are `every-merge`, `human-risk`, `no-risk`, `protected-path`, `policy-file`, `tries`, `changed`, and `cannot-tell`. None is about how a criterion was proven. `status.json` has no typed field for it; unknown fields are kept.
  - No other ticket or open issue asks for this, and no recorded decision against it was found. GitHub issue 34 (checking production after a merge) is a different step.
- Where it lives: the bundled skills for the phase contract, define, verify, review, and ship; the merge decision and its recorded facts (the recorded risk is the nearest example: a phase pushes it, the factory keeps it, a case reads it); the merge question's card and the ticket page; `docs/DESIGN.md`.
- Blocked by: none. T-22, which adds the merge cases, is merged (pull request 37).
- Not checked:
  - How tickets already past verify when this is installed should behave.
  - The other bundled skills and specs for text that repeats the verify rules.
  - The full test suite was not run; this triage changes no code.
- Assumptions:
  - The per-criterion record is structured data on the ticket branch that the factory reads, not prose it has to interpret. Define picks the shape.
  - "Without outside dependencies is not affected" needs an explicit statement in the spec that there are none. A spec that says nothing about it does not prove there are none. Define settles how the factory tells these apart, erring towards asking a person.
  - The case follows the latest verify result for the commit: a later verify that proves the criterion for real ends it.
  - The new case is reported beside `every-merge`, also in this program's own repository, where a person is always asked.
  - Comparing a stand-in with a real sample, and keeping secrets and private content out of evidence, are duties in the skills that review checks. The factory does not detect violations itself.
  - Skill changes here are the ticket's own subject, so the rule against changing skills to fit one ticket does not apply.
