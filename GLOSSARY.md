# Glossary

The factory's own words. `docs/DESIGN.md` uses them; so do specs, tickets, tests and code.

## Operator
The person the factory works for: the GitHub user it runs as. Only the operator and
**Approvers** can answer a **Ticket**.
_Avoid_: engineer, user, human (except in "needs a human")

## Approver
A login, besides the **Operator**, whose comments count as answers on a project's tickets.

## Ticket
One issue in a project's tracker, worked through the cycle on its own branch, where its
`status.json` is the truth about it.
_Avoid_: job, task, page

## Map ticket
A **Ticket** that define split into child tickets. It stays open as the index of its
children and is never built itself.
_Avoid_: epic, parent issue

## Step
One unit of the cycle the factory dispatches: triage, define, plan, build, verify, review,
ship, retro or answer. Define to ship are the phases of the skills' contract.
_Avoid_: stage

## Run
One **Step** on one **Ticket** in one fresh **Agent** process.

## Agent
A coding-agent command the factory starts for a **Step**, such as Claude Code or Codex,
configured with its model family.
_Avoid_: worker, member

## Lead agent
The one durable agent in the factory app's chat pane. It talks with the **Operator**, files
ideas, reports, and relays the operator's answers in their own words. It never runs a
**Step** and never does a phase's work.
_Avoid_: assistant, orchestrator (that is the `sdlc-orchestrate` role), team lead

## Action
One operation of the factory, such as filing an idea, answering a ticket, pausing, or
changing a setting. It is defined once and reachable both from the app and as a tool of the
**Lead agent**, except an operator-only action, which no agent is offered.
_Avoid_: command (that is a CLI subcommand), endpoint

## Decisions queue
Everything that waits on the **Operator**, each item with its reason: spec approval, question,
attempt cap, budget, merge, error, or a triage that needs a human. It is derived from ticket
state and the tracker, and answering an item posts on its issue.
_Avoid_: asks, inbox, approvals

## Park
To leave a **Ticket** waiting on a person, with a reason, until an answer or a change arrives.
A parked ticket holds no slot and is an item in the **Decisions queue**.
_Avoid_: hold (a ticket is held when another run has it)

## Lock
A settings path the **Lead agent** may not change. Only the **Operator** can, from the app or
the config file. The list of locks is always locked.

## Cron prompt
A named prompt with a schedule that the **Lead agent** receives on repeat while the factory
runs.
_Avoid_: schedule, job (a job is one triage or advance in the daemon)

## Focus
The center of the factory app: one **Ticket**'s artifacts and the live log of its latest
**Run**.
_Avoid_: detail view

## Python factory
The factory as it runs today, the Python program behind `bin/factory`. Until the
**Node factory** takes over, it runs the cycle and is the reference for **Parity**.

## Node factory
The factory being rebuilt on Node beside the **Python factory**. It is reached through its
own entry point until it takes over `bin/factory`, and it works on the same factory home.
_Avoid_: new version, port (a port is the work, not the program)

## Parity
The **Node factory** behaving as the **Python factory** does for the same factory home,
config and arguments: the same standard output byte for byte, the same exit code, and files
that each reads back as the same values.
_Avoid_: compatibility, equivalence

## Ledger
The append-only record of every **Run**, gate, triage, answer and watchdog event, one line
each, per project. Budgets and costs are computed from it.
_Avoid_: log (a log is the output of one **Run**)

## Event
One line in the factory's own words about something that happened to a **Ticket** or to the
factory. It names the reference, the reason, counts and the link, and never carries issue
text.
_Avoid_: notification (that is the ping the **Notify hook** sends)

## Notify hook
The command the **Operator** configures to be pinged for chosen kinds of **Event**. A ping
only tells someone to look; questions are asked and answered on the issue.

## Family split
The rule that verify and review run on a different model family from build, at every risk
level and in every project. The config is checked against it when loaded, and every dispatch
of a judge is checked again.

## Escalation
Raising a **Step**'s effort, and from the third attempt its model, one place up its ladder
when the step runs again on the same **Ticket**.
