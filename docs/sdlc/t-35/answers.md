# T-35 answers

Source: the factory's answer inbox, answer 1 (question of q-0396).

## Answer 1: a person, 2027-01-01T17:18:33Z

Yes. Allow one more build that fixes only r6, r7 and r8, each with a regression test. r6: once the ticket has moved on from triage, a triage item left over from an error is withdrawn and never starts again, and two phases of one ticket never run at the same time. New tickets, a reporter's reply and a triage retry that is still due work as before. r7: the brief names the error as the card does. r8: for work without a ticket in the factory, the person is told to hand the item back, not to answer. If main has moved by then, for example because T-34 was merged, the build first merges origin/main and resolves the conflicts, keeping what both sides do and test. Nothing else is added. If main moves again before T-35 is merged and that needs a build, one further build may do only that merge.
The verify and the review that follow each of these builds judge only these fixes, the merge of main, and what they changed, and rely on the earlier verdicts for the rest. Stopping rule for this ticket: a further finding is major only when two agents can work on the same ticket at once, work can be lost, a run is started again without end, a ticket stands still without a person being asked, a judge runs on the harness that built the code, or security or privacy gets weaker, for example when a program's message text is shown or stored. Everything else is minor and stays in the ticket's record or becomes one line under Known limits in docs/DESIGN.md.
