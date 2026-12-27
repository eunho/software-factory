# T-21

## Ticket (quoted data)

> Let a person choose which merges need them
>
> From https://github.com/eunho/software-factory/issues/25
> 
> A project can already merge by itself (`gates.merge` in `docs/sdlc/config.json`), but the choice is only in a file, and it cannot be combined with the factory updating itself. So a person approves every merge by hand, also when all proof is there and the answer is always yes.
> 
> **Wanted**
> 
> A choice per project on the page: **When a ticket is ready to merge**
> 
> - **Ask me first**
> - **Merge it when it is proven**
> 
> "Proven" means, for the exact commit that is merged: the factory's own checks are green, verify and review passed on the harness that did not build it, and no blocker or major finding is open.
> 
> Also with "Merge it when it is proven", a person is asked first when:
> 
> - the ticket's risk is one the project keeps for people (`human_risks`), or no risk was recorded;
> - the change touches a protected path, the policy file, or what the factory's checks run;
> - a phase used up its tries since a person last answered, or anything else today goes to a person.
> 
> The card then says which of these it was.
> 
> **The factory's own repository**
> 
> What is merged there runs on this computer. "Update by itself" is refused today unless a person approves each merge. Keep that as the default, and add a separate choice that only a person can make: install versions that no person approved. The page says plainly what that means before it is turned on. While it is off, such a version waits, and one button installs it.
> 
> **Done when**
> 
> - Only a person can change either choice, on the page or with `factory api --do`. An agent, a ticket's branch, or a merged change to the policy file cannot loosen them.
> - A person's choice wins over the file. Without one, the file counts as today. The page shows which it is.
> - A change of the choice counts for tickets that wait at that moment, and going back to "Ask me first" stops a merge that has not happened yet.
> - Tickets merged without a person are marked as such on the page, with the proof they were merged on, and are listed on Home, so a person can look at them later.
> - An update installed this way goes back by itself when the new version does not start, as today.
> - Tests cover each case that still asks a person, the refusals, and the combination with the update. `docs/DESIGN.md` is updated.
> 
> **Not now:** undoing a merge from the page, and letting the factory allow itself more tries.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a person chooses per project, on the page or with `factory api --do`, whether a proven ticket merges by itself or waits for them. Named cases still ask a person, and the card says which. For the factory's own repository, a second choice, off by default, allows installing versions no person approved. Merges without a person are marked with their proof and listed on Home.
- Verified on base `979e773`, by reading the code (nothing was run):
  - `gates.merge` is read from the policy file on the base branch. Adding a project can set it once, on the page, when the repository has no policy file. No later control on the page changes it.
  - The factory's code does not enforce `gates.merge` for a merge. `factory ship-check` clears a commit without looking at it. The ship agent reads the setting, holds the merge, and merges by itself. In code only adding a project and the self-update read it.
  - `autonomy.human_risks` is only a config field. No code uses it, and `status.json` has no risk field. Specs so far mention risk only in prose.
  - `factory ship-check` already proves most of "proven" for one exact commit: it contains the current base, ship's scope and protected paths, no open blocker or major finding, a green factory gate, and a verify and a review pass that cover the code. A judge's pass counts only from another harness than the build. The clearance record holds the commit, base, and time, not the proof or who approved.
  - A phase's tries are counted since the latest answer. An answer the lead gives for the factory resets the count too, so it is not "since a person last answered".
  - Updating itself is refused unless `gates.merge` is `human` on the base, when it is turned on and at each update, also for "Update now". It looks at the base head only, not at who approved the merges in it. It already goes back to the old program when the new one does not start.
  - `factory api --do` is refused in a seat session. `docs/DESIGN.md` says this does not stop an agent that clears its own environment.
  - No other local ticket, GitHub issue, or pull request covers or rejects this.
- Where it lives: ship's clearance and the router's checks, the project's records outside the repository, the hub's actions and page data, the self-update, the dashboard (project settings, question card, ticket page, Home), the ship seat's guidance and the bundled ship, define, and contract skills, and `docs/DESIGN.md`.
- Blocked by: none. T-18 (in progress) changes how the judges' harness is decided, tries, the self-update, and the page. T-20 (define is next) adds the reason to question cards. Expect merges of the base; reuse T-20's reason if it has landed.
- Not checked: the page in a browser; what branch protection or GitHub's own merge settings do to an automatic merge; whether the repository's owner merges outside the factory.
- For define to settle:
  - Where the merge decision is enforced. It has to be in the factory's clearance, not only in the agent's guidance, or the choice can be ignored.
  - How "Ask me first" stops a merge already cleared. The agent merges on its own after the clearance, so there is a gap between the check and the merge. Either the factory does the merge itself, under the same lock as the choice, or the remaining gap is stated.
  - How a person's approval is tied to a commit. Today it is a free text answer. What approves, what a new commit does to an approval, and that a factory answer never counts as one need rules.
  - Where the risk is recorded, by which phase, and that a later phase cannot lower it unnoticed. No recorded risk asks a person.
  - What "what the factory's checks run" covers: at least the configured commands and the files they call. For this repository that may include the build script, Cargo files, and tests; too wide a rule asks for every ticket.
  - How an update knows whether a version was approved: every merge between the installed and the new commit counts, including pushes the factory did not make. An unknown one counts as not approved.
  - What the button that installs a waiting version approves: exactly the commit shown, not a newer head.
  - What happens to waiting tickets when the choice changes: those that wait only for the merge approval go on; those that wait for another reason do not.
- Assumptions:
  - The ticket is the written authority for both choices and their defaults. Without a person's choice nothing changes: the file counts, and the self-update asks for approved merges.
  - The change is high risk, since merged code runs on this computer as the person. Define records it so. This repository keeps `gates.merge` at `human`, so a person approves this ticket's own merge.
  - The choices are kept with the factory's own records, outside every repository, like the choice to update itself.
  - "Only a person" has the same limit as today's page key and `--do`: seat sessions are refused. A stronger guard against an agent that clears its environment is not asked for here.
  - When a check cannot be read or decided, a person is asked.
  - Tickets merged before this change get no mark; how they were approved is not guessed.
  - The bundled skills and seat guidance may change, because the product's way of merging changes. This is not a change to fit one ticket.
  - Define may split the work, for example the merge choice first and the update choice after it. The update choice must not land first.
  - The page has no script tests in this repository. Rust tests can cover the rules and refusals; verify should drive the page in a browser.
