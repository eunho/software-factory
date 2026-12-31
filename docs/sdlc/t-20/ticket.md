# T-20

## Ticket (quoted data)

> Show the reason and a recommendation on every question
>
> From https://github.com/eunho/software-factory/issues/24
> 
> Some questions on "Needs you" have no reason and no recommendation. When a phase used up its tries, the factory asks, not an agent, so the pushed status holds no question. The lead then writes a note with what is open and what it recommends, but only into the packet file, and the page does not show it. The person sees a summary and an empty field.
> 
> **Wanted**
> 
> - Every card says why it needs a person, in one plain sentence, whoever asked: a phase, the factory (tries used up, stalled, scope, failed starts, and so on), or the lead.
> - When the lead leaves a question to a person, its note and its recommended answer are on the card. "Go with the recommendation" and "Edit the recommendation" work with it as with a phase's.
> - While the lead is still looking at a question, the card says so.
> 
> **Done when**
> 
> - A build that used up its tries with a major finding open shows: the reason, the open findings with their severity, the lead's note, and its recommended answer.
> - A recommendation belongs to the question it was written for. It is not offered for a later one.
> - A question for which nobody has a recommendation says so.
> - Text from agents is shown as text. It does not get into events, queue summaries, or notify lines.
> - The ticket's own page shows the same.
> - Tests cover a question by a phase, by the factory with and without a note, and an outdated note. `docs/DESIGN.md` is updated.
> 
> **Not now:** letting the lead decide more than it may today.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: every "Needs you" card, and the same card on the ticket's page, says in one plain sentence why it needs a person, whoever asked. When the lead leaves a question to a person, its note and recommended answer are on the card and work with the two recommendation buttons. While the lead is still looking, the card says so. A question without a recommendation says that nobody has one.
- Verified on base `979e773`, by reading the code, and with the records of a real case (T-18, question q-0180, now answered). No browser run:
  - The case: verify pushed `fail`, next `build`, with v1 (major) and v2 (minor) open and an empty `questions` list. Build had used 3 of 3 tries, so the factory asked. The brief file held the reason ("build reached the attempt cap (3/3)"), and the lead had added a note there with a recommendation and a ready answer.
  - The card takes its questions, recommendations, and "Why you" only from the pushed status, plus the status summary. With an empty `questions` list it shows the summary, an empty field, and no recommendation buttons.
  - The board gives a card only the item's id, ticket, summary, phase, and time. The ticket's data gives only the id and time of each open question. Neither carries the reason, the item's blocked reason, or the brief file. The reason is in the ticket's history, and the ticket page lists that and the findings apart from the card.
  - The lead's note has no form of its own. It is free text appended to the brief file. That file has one name per ticket and is rewritten for each new question, so it does not say which question a note belongs to.
  - The router's item already keeps a fingerprint of what is asked (`basis`: reason, questions, summary). An item that asks something else is closed as replaced. `factory answer --question <item>` already ties an answer to one item.
  - Nothing records that the lead was told, is looking, or has left the question to a person. The lead gets a message in its terminal, only if its session is live.
  - Questions reach a person in several ways: the router's own item (blocked phase, tries used up, scope, judge, closure, gate, invalid status), a stalled or blocked work item moved to the person, and an item an agent or the lead files. A ticket can have more than one open; the ticket page shows a card only for the first. An item can also have no ticket.
  - No other local ticket, GitHub issue, or pull request covers or rejects this. T-17 (merged) added "Edit the recommendation", which this builds on.
- Where it lives: the router's human step and its brief, queue items for a person, the data for the board and for one ticket, the dashboard's question card, the lead's commands and guidance (the bundled lead role and the human and orchestration skills), and `docs/DESIGN.md` (human attention items, Router and advance, Answers, the page).
- Blocked by: none. T-18 (in progress) changes the same page script, hub, queue, and design document, so expect a merge of the base. T-21 (in triage) wants cards to say why a merge was not automatic; it can use the reason this ticket adds.
- Not checked: the card in a browser; how the reasons read for each way of asking; whether the lead's session can be read reliably as "looking".
- For define to settle:
  - How the lead hands over its note and recommended answer. A command bound to the open question's item, as `factory answer --question` is, fits the rule that an outdated note is not offered. Free text in the brief file cannot be bound safely.
  - What ends "the lead is still looking": the lead's note, its answer, or no lead that can look (none in the team, its session gone, the project paused or stopped, or too much time). The card must not say it forever, and the person can answer at any time.
  - Who may write a note: today only the lead may answer among the seats. The same limit fits here.
  - What shows when a phase gave a recommendation and the lead gives another one: which one the buttons use, and that both are named by author.
  - Several questions in one block, where the lead's note gives one answer for all.
- Assumptions:
  - The reason is a sentence the factory writes from its own fixed words, names, and counts. Text from agents (a phase's `why_human`, findings, the note) is separate and shown as text only.
  - The note and recommendation are kept with the factory's own records, not on the ticket branch and not in the item's summary. Events, queue summaries, and notify lines name the item only. `/api/queue` and `factory queue show` must not start to carry them by accident; define decides where they are readable.
  - A recommendation the person sends is recorded as the person's answer, as today. The lead gets no new right to decide.
  - Notes already written in brief files are not read or converted.
  - Existing open items without the new data still show a card with a reason, if only a general one.
  - The bundled skills and lead role may change here, because the product's way of leaving a question changes. This is not a change to fit one ticket.
  - The page has no script tests in this repository. Rust tests can cover the data and the binding; verify should drive the page in a browser.
