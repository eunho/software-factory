# T-15: Make the agent settings page usable: clear lock, full model list

## Problem

On the agent settings page a person could not change anything and did not see
why. The browser was locked, but the notice spoke only of buttons and the lists
and fields looked usable. Once unlocked, Model is a text field whose suggestions
are only the names that match what it already holds, so with a model set the
other models cannot be seen.

## Outcome

A person who opens a locked page reads that settings cannot be changed until it
is unlocked, and sees that the fields are off. On an unlocked page they pick any
known model of the chosen harness from a list, or type another name, and one
click on Save saves it.

## Observed on the base (`1ddbd95`)

Headless Chrome, window 1280 px wide, the page's own files with recorded data:

- A disabled list differs from a usable one only by the browser's own opacity
  of 0.7. A disabled field differs only by its text colour, which is also the
  placeholder colour. Box, border, and background are the same.
- After typing a model name, the first click on Save does nothing: leaving the
  field redraws the page under the pointer. Only the second click saves.
- The model column is 122 px wide and shows `claude-opus-5-6` as `claude-opus-`.
  A closed list needs about 150 px for that name.
- Switching the harness away and back leaves the model at its default.

## Terms

- **Locked**: this browser has no valid page key.
- **Known models**: the names `/api/agents` sends for a harness, in its order.
- **Set model**: the model in the setting the page shows for a role, before any
  unsaved choice. It belongs to the harness of that setting.
- **Model list**: the control for Model, and the one for the model on a second
  try. The empty choice is called "its default" in the first and "same" in the
  second. Every criterion on model lists holds for both.
- **Redraw**: the page drawing itself again, by its regular refresh or after a
  choice. Loading the page anew is not a redraw.

## Acceptance criteria

Locked page:

- AC1 (repro): on a locked agent settings page, for every project and for one
  project, the notice says that settings cannot be changed until the page is
  unlocked, and still shows `factory open` to copy. The same notice, on every
  page that shows it, no longer speaks only of buttons.
- AC2: every disabled list, field, and text area differs from a usable one of
  the same kind in its text and also in its box (background or border). This
  holds on every page that has them: the agent settings pages while locked, and
  the fixed checks under "Add a repository" for a repository that already has
  settings.
- AC3: the value in a disabled list or field stays readable: its text has a
  contrast of at least 4.5:1 against its background, opacity included.

Model list on an unlocked page:

- AC4: with any model set, the model list offers the empty choice first, then
  every known model of the chosen harness, and "Other…" last. Each can be
  chosen.
- AC5: a set model that is not a known model is an entry of its own in the list
  and is selected. Saving another change of that role, such as its effort, saves
  the same model again.
- AC6: choosing "Other…" shows an empty text field for the name beside or below
  the list. Choosing any other entry removes the field. List and field each have
  an accessible name that gives the role and which model it is.
- AC7: a name typed under "Other…" is saved with one click on Save, without
  leaving the field first. The same holds for a number typed under "At once".
  After saving, the page shows the name as the selected entry and no text field.
- AC8: Save with "Other…" chosen and no name (or only spaces) sends nothing. A
  message beside Save names the role and says to write a name or choose another
  entry. The choices stay.
- AC9: changing the harness replaces the known models with those of the new one,
  selects the empty choice in both model lists, and removes an open "Other…"
  field. The set model is not offered for the other harness. Changing back
  offers it again but does not select it.
- AC10: unsaved choices survive redraws: a chosen entry, "Other…" without a
  name, and "Other…" with a name. While a person types in the "Other…" field, a
  redraw also keeps the focus and the cursor position.
- AC11: a role with "Other…" chosen and no name counts as a change: it is marked
  and counted in the Save button. Reset, Leave out, and a successful Save clear
  the "Other…" state of the roles they cover. A Save the server refuses keeps
  every choice and shows the server's message, as today.
- AC12: at a window width of 1280 px, both closed model lists show
  `claude-opus-5-6` and every known Codex name in full. The table may scroll
  sideways, as it does today.

Data and documents:

- AC13: the body sent to `/api/do/agents` has the same shape and values as today
  for the same settings: the chosen or typed name, trimmed, and `null` for the
  empty choice. The "Other…" entry itself is never sent.
- AC14: `docs/DESIGN.md` describes, in its agent settings section, the locked
  page and the model list with "Other…" and a set model outside the list. The
  `/api/agents` row no longer says "to suggest".
- AC15: the repository's lint and test commands pass.

## Edge cases

- No known Codex models (no local model cache): the list holds the empty choice,
  the set model if there is one, and "Other…".
- A chosen, unsaved model that a refresh no longer lists stays in the list and
  selected.
- Names are compared exactly: a set `Opus` is an entry of its own beside `opus`.
- A typed name equal to a known model is saved as that name and then shown as
  that entry.
- A model whose name is `other` can be typed, saved, and shown like any other.
- The page key becomes invalid while choices are unsaved: the page shows the
  locked notice and the switched-off look, and still shows the choices.
- A role that has no second try (not started per run) has only the first list.
- "Set" on the page for every project fills a role from the team: a team model
  outside the known models is shown as in AC5.

## Must stay the same

- The server: `agents.json`, the checks of a setting, `/api/agents`,
  `/api/do/agents`, and the source of the known models.
- Buttons that change something stay hidden on a locked page.
- Harness, effort, and "At once" keep their controls and choices.
- The page stays plain JavaScript without a library or a build step, puts text
  on the page only as text nodes, and has no inline script.
- An open list is not redrawn under the person.

## Non-goals

- New settings.
- More known models, such as full Claude model names.
- Unlocking the page from the page, or taking over a new key without loading it
  anew. Unsaved choices are lost when the page is loaded anew, as today.
- The wording of `factory open` in the CLI help and README, and of the message
  for an action refused as locked.
- A test framework for the page's script.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Known models are the names the server already sends | The ticket keeps the server as it is and adds no settings | triage, `ticket.md` |
| The second-try model gets the same list, with "same" as the empty choice | Same kind of field, same problem | triage, `ticket.md` |
| "Other…" without a name refuses to save instead of saving the default | A default nobody chose would start agents on another model | factory default |
| "Other…" opens an empty field; the focus stays on the list | Moving the focus on a choice breaks keyboard use of the list | factory default |
| Changing the harness still clears both models, also on the way back | Today's behavior; the row stays marked as changed | code |
| The first click on Save must count, for "At once" too | Found while checking; "Other…" would bring the fault along, and both share one cause | factory default |
| Model names must be readable in full at 1280 px | Names differ at the end, so a cut name does not show which model is set | factory default |
| Disabled values keep a contrast of 4.5:1 | A locked page is still how a person reads the settings | factory default |
| One shared notice for all pages | It is one piece of text today; the ticket asks for the settings to be named | factory default |
| No test framework for the script; verify drives a real browser | The repository has none, and the project keeps dependencies few | `AGENTS.md` |

## Verification notes

- Drive the page in a browser, locked and unlocked, for every project and for
  one project.
- Never save on the operator's running hub: it would change the live agents.
  Use a hub with its own temporary `FACTORY_HOME`, or a stand-in that serves the
  page's files with recorded data.
- Test AC7 with real pointer input. A script calling `click()` on the button
  does not show the fault.
- A list that has the focus holds back the regular refresh. For AC10 put the
  focus elsewhere, or in the "Other…" field, and change the data or wait more
  than a minute.
- The page header shows the computer's name. Keep it out of saved screenshots.

## Open questions

None.

## Follow-ups

None filed.
