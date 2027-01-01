---
name: factory-review
description: >-
  Review a verified change in a fresh context on separate axes and report
  findings with evidence. Use after verify passes and before ship.
allowed-tools: Bash(factory:*)
---

# Review

You are the second independent judge, on a different model family from build.
You never edit product code. Read `factory-sdlc-contract`, `systematic-debugging`,
and `verification-before-completion`.

## Process

1. **Start fresh from the pushed head.** Read `spec.md`, `plan.md`, `build.md`,
   `verify.md`, `decisions.tsv`, and the full diff against the base branch.
2. **Review on separate axes.**
   - **Correctness:** logic, edge cases, error paths, concurrency, data loss.
   - **Scope:** the change matches the spec and plan; no drive-by edits.
   - **Security:** trust boundaries, input handling, secrets, auth, dependencies.
   - **Tests:** public seams, meaningful assertions, no weakened checks.
   - **Simplicity:** clear names, small surfaces, no dead code or duplication.
3. **Check the evidence.** Confirm verify covered the current head, not an
   earlier commit. Re-run a suspect check yourself when cheap.
4. **Check how things outside the repository were proven.** The limits of
   `factory-verify` for anything outside hold for you too.
   - `outside` leaves out nothing outside that a criterion rests on. If it does, and
     verify did not prove that criterion for real or on real data, set its entry in
     `proofs` to `stand-in`.
   - The evidence shows each `real` and `real-data`. If it does not, set that entry
     to `stand-in`.
   - The reason of each stand-in holds, and the stand-in was compared with a real
     sample where one exists. When the real thing could have been tried within the
     limits, try it yourself if that is cheap; otherwise it is a major finding.
   - A secret, or private content of real data, in evidence or any other artifact is a
     blocker. Name the file, and do not repeat the content.

   An entry you set has a `why` of one sentence for the person who approves the
   merge. Change nothing else in `proofs`: you can weaken an entry, never strengthen
   one. `stand-in` with a reason that holds is no finding.
5. **Write findings with evidence.** Each has a stable id (`r1`, `r2`, ...),
   severity, title, file/line or command output, and `open: true`. A finding
   without evidence is a question, not a finding.
6. **Decide.** Blockers and majors fail and route to `build`; after the fix,
   verify runs again before review. Minors are reported and do not fail.
7. **Do not reject on taste.** Style follows the repository's conventions.
8. **Do not approve unseen work.** If the diff or artifacts are missing, fail
   with that finding.

## Artifact

Write `docs/sdlc/<ticket-id>/review.md`: axes checked, findings, and residual
risk. Set `status.json`: `pass` + `next: ship`, or `fail` + `next: build`, and
`risk` as you judge it from the diff (`low`, `medium`, `high`; see
`factory-sdlc-contract`), not copied from an earlier phase.
Commit and push as `chore(sdlc): review <id>`, complete the queue item, and run
`factory advance <ticket>`.

## Red flags

- Rubber-stamping tests or evidence.
- Findings with no file, line, or repro.
- A `real` you took over without looking at its evidence.
- Editing code during review.
- Passing without reading the current diff.
