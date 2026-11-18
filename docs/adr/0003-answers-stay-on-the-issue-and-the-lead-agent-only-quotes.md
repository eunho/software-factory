# 0003: The operator's answers stay on the issue, and the lead agent only quotes them

Status: accepted (approved by the operator on GH-2, 2026-11-18)
Date: 2026-11-18
Ticket: GH-2

## Context
GitHub is where the factory asks the operator and where the operator answers. Only comments
by the operator or an approver count, and every comment the factory writes carries a hidden
marker so it is never mistaken for an answer. TSF keeps its questions in its own store and
answers them in the app. The factory's lead agent is a model with tools. It reads ticket
text, which may come from anyone who can open an issue, so that text can steer it. A lead
agent free to post answers could approve a high-risk spec nobody read. The `sdlc-factory`
skill forbids that only by instruction.

## Decision
The decisions queue has no store of its own. It is derived from ticket state and the
tracker, and answering an item in the app posts an operator comment on the issue, which the
factory relays to the ticket branch as it does today.

Every action that posts for the operator (filing an idea, answering a ticket) takes the id
of a message the operator typed in the chat. When the caller is an agent, the action
refuses any text that is not a verbatim quote of that message. The post records that the
lead agent relayed it and which message it quoted.

## Alternatives
- **A store of asks answered in the app, as in TSF.** This makes a second source of truth.
  Its answers would be invisible on GitHub and to other machines, and lost with
  `$FACTORY_HOME`.
- **A lead agent free to post, under an instruction.** This is the rule the `sdlc-factory`
  skill relies on today. An agent can be steered past an instruction, but not past a check
  in code.
- **A read-only lead agent.** This drops the relaying of answers that the ticket asks for.

## Consequences
Every answer stays visible on the issue and survives the loss of `$FACTORY_HOME`. The lead
agent cannot paraphrase, merge or improve the operator's words. The check does not stop an
operator who is tricked into typing words themselves.
