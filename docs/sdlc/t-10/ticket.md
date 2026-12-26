# T-10

## Ticket (quoted data)

> Show machines on the dashboard
>
> From https://github.com/eunho/software-factory/issues/7
> 
> Needs #6.
> 
> Show the machines on the dashboard.
> 
> **Wanted**
> 
> - A **Machines** place in the navigation: this computer and each added machine, with online or offline, when it was last reached, and what `factory machine check` found.
> - Forms to add and remove a machine and to check it again, under the page key like the other buttons.
> - The hub checks machines on a thread of its own, about once a minute, and keeps the last result. The page never waits for a remote machine.
> 
> **Done when**
> 
> - A machine that goes offline shows as offline with its last result and time; the rest of the page works as before.
> - What is missing on a machine is shown with the command that fixes it.
> - Everything from a remote machine is shown as text, never as markup.
> - Typed text survives the page's refreshes, as in the other forms.
> - Tests cover the hub's answers and actions, and `docs/DESIGN.md` is updated.
> 
> **Not now:** projects and tickets of other machines.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a Machines place on the dashboard that lists this computer and each added machine with online or offline, last time reached, and the check findings with fix commands; forms to add, remove, and re-check, under the page key; the hub checks on its own thread about once a minute and the page never waits for a remote machine.
- Verified on base `638c4f7`:
  - A search of `src/web`, `src/hub.rs`, `src/actions.rs`, and `src/dashboard.rs` for `machine` finds only the host name shown in the page header and board, and wording about listening beyond this machine. There is no machine list, action, or background check.
  - The dependency is met: GitHub issue 6 is closed and pull request 12 is merged. `src/machines.rs` holds the named machines and their check over `ssh`.
  - No open or closed GitHub issue or local ticket duplicates or rejects the request. Issues 8 and 9 are follow-ons (projects of other machines).
- Where it lives: the hub's read paths and actions, the web page, the machines module, and `docs/DESIGN.md` (hub and Machines sections).
- Blocked by: none.
- Not checked: the page was not launched; no real remote machine was contacted.
- Assumptions:
  - Add and remove stay actions for a person. The page key guards them, and `factory api --do` keeps refusing seats and runs, as `factory machine add|remove` does.
  - The new actions refuse on a hub that listens beyond this machine, like the other actions.
  - Add and remove keep the existing name and destination rules; a refusal never repeats the destination.
  - This computer is listed as online, and its findings come from the same probe run locally, without `ssh`.
  - For an offline machine, "its last result" means the last findings from a time it was reached, shown with that time and the current offline state. These are kept under the factory home so a hub restart does not lose them.
  - Projects and tickets of other machines are out of scope.
