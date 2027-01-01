# T-22

## Ticket (quoted data)

> Let a person choose which merges need them
>
> Split from T-21, part A. This part comes first.
> 
> A person chooses per project, on the page or with `factory api --do`, what happens when a ticket is ready to merge: "Ask me first" or "Merge it when it is proven". Without a choice the project's file counts. The factory enforces the choice in the step that merges, not only in the ship agent's guidance.
> 
> Also with "Merge it when it is proven" a person is asked first when the ticket's risk is kept for people or was not recorded, when the change touches a protected path, the policy file, or what defines the factory's checks, when a phase used up its tries since a person last answered, and when the factory cannot decide one of these. The card says which. "Merge it" on the card approves exactly the change it shows.
> 
> Going back to "Ask me first" stops every merge that has not started. Tickets merged without a person are marked with their proof and listed on Home.
> 
> For the factory's own repository "Merge it when it is proven" is refused until part B has landed.
> 
> The full criteria are part A (A1 to A24) of `docs/sdlc/t-21/spec.md` on the branch `t-21`:
> 
>     git show origin/t-21:docs/sdlc/t-21/spec.md
> 
> They were settled in define of T-21 and can be taken over as they are, with their terms, edge cases, non-goals, and decisions. The change is high risk.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a person chooses per project, on the page or with `factory api --do`, whether a proven ticket merges by itself or waits for them. The factory enforces the choice in the step that merges. Named cases still ask a person, and the card says which. "Merge it" approves exactly the change shown. Merges without a person are marked with their proof and listed on Home.
- Criteria: part A (A1 to A24) of the T-21 spec, read at `ca41eec` on `origin/t-21`. It matches this ticket. T-21's define passed with no open question.
- Verified on base `979e773`, by reading the code (nothing was run):
  - `factory ship-check` checks the run, the gate, and the proof, and never reads `gates.merge`. In code only adding a project and the self-update read that setting. The hold for a person rests on the ship skill's text.
  - The page offers "Merge it" or "Ask me first" only while adding a project that has no policy file. Nothing changes it later.
  - `autonomy.human_risks` is only a config field; no code acts on it, and no code reads a risk from `status.json`.
  - There is no `factory merge` command, no approval tied to a commit, and no mark for a merge without a person.
  - The self-update is refused unless `gates.merge` is `human` on the base. It does not look at who approved the merges, so refusing "Merge it when it is proven" for the factory's own repository until part B is needed.
  - Not a duplicate: T-21 is the parent and holds no code. T-23 is part B. No merged pull request or other GitHub issue covers or rejects this; the request is issue 25.
- Where it lives: ship's clearance and a new merge step, the router's checks and question cards, attempt counting, the project's records outside the repository, the hub's actions and page data, the dashboard (project settings, question card, ticket page, Home), the bundled skills and seat roles that name merging or risk, `README.md`, and `docs/DESIGN.md`.
- Blocked by: none. T-18 (at verify) and T-20 (at build) change the same areas: the router, proof, tries, question cards, and the page. Expect merges of the base. T-23 waits for this ticket.
- Not checked: the page in a browser; what GitHub's own merge settings do to the merge step; the harness and tries rules as T-18 leaves them.
- For define:
  - Copy part A with its terms, edge cases, "must stay the same", non-goals, decisions, and verification notes into this ticket's spec. The branch `t-21` may be deleted after T-21 closes; the commit above names the text.
  - Take the criteria over as settled. Check them only against what has landed on the base since `979e773`.
  - Record `risk: high` in `status.json`, as T-21 did.
- Assumptions:
  - The ticket is the written authority for the choice, its default, and the cases that ask. Without a person's choice the project's file counts.
  - This repository keeps `gates.merge` at `human`, so a person approves this ticket's own merge.
  - The bundled skills may change, because the product's way of merging changes. This is not a change to fit one ticket.
  - 24 criteria are one cycle's work with several slices. Define may split again if it cannot be built and judged as one.
