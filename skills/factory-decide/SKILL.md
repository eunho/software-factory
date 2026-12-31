---
name: factory-decide
description: >-
  Decide what is reversible and escalate what is not, in one batch with a
  recommendation. Use whenever a phase meets an open decision, ambiguity, or a
  step only a person can take.
allowed-tools: Bash(factory:*)
---

# Decide

Most choices do not need a person. Decide them from written authority, record
them, and continue. This skill exists to keep the rare human question sharp.

## Where authority lives

In order:

1. A person's answer: an answer file the task packet lists, `answers.md`, or
   the ticket thread (verbatim, newest wins).
2. The spec, an ADR, `GLOSSARY.md`, or repository instructions.
3. `docs/sdlc/config.json` (gates, limits, commands).
4. A safe, reversible default consistent with the spec. Record it as a factory
   assumption.

If these settle the question, decide and continue. Do not ask a person to
confirm a routine choice.

## Decide or escalate

**Decide** when the choice is reversible, local to the ticket, and consistent
with the spec: naming, internal structure, test data, an error message, a
library already used in the repo.

**Escalate** only when at least one is true:

- **Person-only:** a credential, account, login, payment, access, legal
  agreement, or an external message that must come from a person.
- **Important and uncertain:** the choice changes public behavior, scope, price,
  data, or architecture, and the written authority does not settle it and you
  cannot rate your confidence high.
- **High risk:** auth, payments, secrets, migrations, destructive changes, or
  the ticket is rated high risk, and no written authority answers the question.
- **Loop:** a phase reached its attempt cap or the same block repeated.

Never escalate a solvable technical failure as a human gate. Fix it or route it
to the right phase.

## Asking well

Put every question for the block in one batch in `status.json.questions`:

```json
{
  "id": "q1",
  "question": "Should old exports keep the CSV header?",
  "recommendation": "Keep the current header; new columns go at the end.",
  "why_human": "Public output format changes for existing users."
}
```

Rules:

- One decision per question. No compound questions.
- Each has a recommended answer and the consequence of the main alternatives.
- No issue text or secrets in the question sent to an event or attention item.
- The same block gets one attention item, not one per question or poll. The
  factory opens it. The lead leaves it to the person with a note and a
  recommended answer (`factory queue leave <item> --note-file <file>
  --recommend-file <file>`), and files a new one only when none is open.

## Recording the answer

- Factory answer (the lead seat only; any other seat blocks with the
  question): `factory answer <ticket> --factory --question <item>
  --author "<agent> <model>" "<what was decided and why>"`, where `<item>` is
  the attention item you read. If it is refused, read what is asked now. The factory records it as the factory's, for
  the operator, and the blocked phase reruns with it.
- Person answer: the person (or the operator) runs `factory answer <ticket>
  "<words>"`. A seat never records a person's answer. Never paraphrase.
- The phase that reads an answer copies it into `docs/sdlc/<id>/answers.md`
  with its source marker.
- Add a row to `decisions.tsv`: `date`, `phase`, `decision`, `why`, `authority`.
- A newer answer overrides an earlier assumption and resets the blocked phase's
  attempt counter.

## Verification

- [ ] Every decision names its authority.
- [ ] No routine choice was sent to a person.
- [ ] Every person-only or important-uncertain question has a recommendation.
- [ ] Answers are recorded with their author, not blended together.
