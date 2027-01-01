---
name: factory-human
description: >-
  Decide when to involve a person and how to deliver a clear attention item.
  The default is auto-continue; a person is reached only when the factory is
  stuck or a decision truly needs one.
allowed-tools: Bash(factory:*)
---

# Human in the loop

A person is a limited attention surface, not a step in every ticket. Autonomy
means knowing when judgment is needed and making that handoff crisp. The clean
path continues without a person.

## Classify the next step

| Class | When | Action |
| --- | --- | --- |
| **auto-continue** | clean pass, next phase named, work is authorized | hand off to the next seat; no human |
| **auto-answer** | question answered by spec, ADR, glossary, config, or a safe reversible default | record the factory's answer, continue |
| **human attention** | person-only action; important and uncertain decision; high-risk ticket with no written authority; attempt cap; unrepairable merge or environment failure | leave the question that is open with a note, or file one when none is open |
| **park** | intentionally stopped, waiting on an external event | record the reason and resumption path |

Do not manufacture a human gate for a clean closeout. Do not send an approval
request just because a gate exists in a hand-run skill; the factory answers
routine gates for the operator by default.

## What a person is actually needed for

- a credential, account, payment, access, or legal agreement;
- a product call that changes public behavior, scope, price, or data and cannot
  be answered with high confidence from written authority;
- a high-risk ticket where no written authority settles the choice;
- a phase at its attempt cap with unresolved blockers;
- an irreversible action outside the configured gate or authority;
- an environment failure the factory cannot repair;
- a merge the factory asks about: it creates that item itself and shows the
  reasons and the proof. Only a person approves it, with **Merge it** on the page
  or `factory api --do approve-merge`. Do not create such an item, and do not
  answer it: `factory answer --factory` is refused there, and a person's words
  reach ship but approve nothing.

A solvable technical failure is never a human gate. A status update is not a
human gate.

## Delivering an attention item

Use the durable queue, not chat. The factory opens a question itself when a
step blocks, uses up its tries, or cannot go on. The lead leaves **that**
question to the person, with what it found and the answer it recommends:

```bash
factory queue list --destination human
factory queue leave <item> --note-file <note-file> --recommend-file <answer-file>
```

The card on the page shows the reason, the note, and the recommended answer,
and the person can send that answer with one button. So write the recommended
answer as the words the person would send, alone in its file. It answers
everything the question asks. Leaving the question again replaces both texts.

File a new question only when none is open:

```bash
factory queue create --destination human@<instance> \
  --summary "<short subject, no issue text>" \
  --body-file <brief-file> --ticket <ticket-id>
factory queue list --destination human
```

With `--ticket`, the item is listed as `T-<n> <phase>` and your summary moves
into its body, so issue text never reaches the board.

The note, or the brief file of a new question, is for the person reading on a
phone, who sees it as it is written. Aim for 100–150 words, at most 8,000
characters:

1. What is blocked, and why it matters now.
2. The question, or the action only they can take.
3. The recommendation and the main tradeoff. In a note, the recommended answer
   itself goes into its own file.
4. What happens after they approve or answer.
5. The exact ticket, phase, and artifact path for continuation.

Keep technical detail in the ticket artifacts. A local file path is not a link
for a remote person; give the issue or pull request reference.

## After the answer

Record the person's words verbatim with `factory answer <ticket> "<words>"`
(a person runs it, or the operator for them; a seat cannot record a person's
answer). The factory keeps them in its answer inbox, numbered, and lists them
in the next task packet; the phase copies them into `docs/sdlc/<id>/answers.md`
and acknowledges them with `answers_consumed`. The blocked phase reruns
without further steps. An answer resumes the blocked phase; it does
not restart the whole cycle. If the person overrules the factory, their answer
wins.

## Failure modes

1. A needed decision lives only in chat or in a seat's memory.
2. An attention item lacks context, a recommendation, or the next step.
3. A reply edits a file but does not hand the work back to an owner.
4. The dashboard hides the attention queue behind raw seat state.
5. A clean closeout parks on a person even though the next safe step is known.

## Verification

- [ ] Every attention item names one decision or action and a recommendation.
- [ ] The open question was left with a note; no second one was filed for it.
- [ ] No clean closeout waited on a person.
- [ ] Every person answer is recorded verbatim and resumes the right phase.
- [ ] No event, queue summary, or ping repeats issue text.
