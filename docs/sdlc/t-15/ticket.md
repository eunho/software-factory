# T-15

## Ticket (quoted data)

> Make the agent settings page usable: clear lock, full model list
>
> From https://github.com/eunho/software-factory/issues/18
> 
> On the agent settings page a person could not change anything and did not see why: the browser was not unlocked, but the fields looked usable and the notice spoke only of buttons.
> 
> **Wanted**
> 
> - While the page is locked, the notice says that settings cannot be changed until it is unlocked, and the fields look switched off.
> - **Model** is a list with every known model of the chosen harness, "its default", and "Other…", which opens a field for a name that is not in the list. Today the field suggests only names that match what it already holds.
> 
> **Done when**
> 
> - Locked: the notice names the settings, and disabled lists and fields differ visibly from usable ones on every page that has them.
> - Unlocked: each model of the harness can be chosen whatever is set now. A set model that is not in the list is shown and kept.
> - Changing the harness offers the models of the new one.
> - Unsaved choices, "Other…" included, survive the page's refreshes.
> - What is saved, and the server's checks, stay as they are.
> - `docs/DESIGN.md` is updated where it describes the page.
> 
> **Not now:** new settings.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: on a locked dashboard, the notice also says that settings cannot be changed, and disabled fields and lists look switched off on every page. On the agent settings page, Model becomes a list of the harness's known models, "its default", and "Other…" with a free-text field.
- Verified on base `1ddbd95`, by reading the code and the live output of `factory api /api/agents` (no browser run):
  - The notice is shared by all pages and says only "The buttons are locked in this browser". The settings page already disables its fields and lists while locked.
  - The styles dim the text of a disabled input. They have no rule for a disabled select or text area.
  - Model and the second-try model are free-text inputs with a suggestion list (`datalist`), which browsers narrow to names matching the current text. That matches the report.
  - The page already receives the known models per harness. Here that is four aliases for Claude Code (`fable`, `opus`, `sonnet`, `haiku`) and nine names for Codex, read from Codex's local model cache.
  - A set model outside the list is the normal case: five of the eight roles here use `claude-opus-5-6`, which is not one of the four aliases.
  - Changing the harness already clears both model fields and switches the suggestions. Typed values are kept by field name across redraws; "Other…" would be new state that needs the same.
  - No other local ticket, GitHub issue, or pull request covers or rejects this. Issue 19 (use the other harness when a role's own cannot run) is separate.
- Where it lives: the embedded dashboard's script and styles, and `docs/DESIGN.md` (agent settings, and the hub's `/api/agents` row, which says "model names to suggest").
- Blocked by: none. T-14 is open but concerns the router.
- Not checked: how disabled fields look in a real browser; what the list shows on a machine without the Codex model cache (by code, no Codex names, so only the default and "Other…").
- Assumptions:
  - "Every known model" means the names the server already sends. Adding full Claude model names is not part of this ticket.
  - The second-try model gets the same list, with "same" in place of "its default", since it has the same problem.
  - A set model that is not in the list appears as its own entry, selected, so saving other changes keeps it.
  - "Other…" with an empty name must not silently save as the default; define settles what it does.
  - The page has no script tests in this repository; verify should drive it in a browser, locked and unlocked.
