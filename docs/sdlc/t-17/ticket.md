# T-17

## Ticket (quoted data)

> Unlock the page and answer questions without a terminal
>
> From https://github.com/eunho/software-factory/issues/22
> 
> On "Needs you", a browser that is not unlocked shows terminal commands where the answer buttons would be. A person who opened the page by its address does not learn that buttons exist, and has to leave the browser to go on.
> 
> **Wanted**
> 
> - **An "Unlock" button** wherever the page now says to run `factory open`. It asks the hub to do what `factory open` does: open the unlocked page in this computer's default browser, at the page the person was on. The command stays as the second way, for a browser that is not the default one.
> - **Locked cards look like unlocked ones**, with the answer field and buttons switched off, instead of commands to copy.
> - **The recommended answer can be edited**: a button puts it in the answer field, to change and send. "Go with the recommendation" still sends it as it is.
> 
> **Done when**
> 
> - One click in a locked default browser leads to an unlocked page at the same place, without a terminal.
> - The key is never in a response, a log, a command line, or an address sent to the server. Asking to unlock gives the asker nothing: it only opens a page for the person at the computer.
> - The request has the same guards as an action except for the key (loopback only, `Host`, `Origin`, JSON). Repeated requests do not open a row of windows. When no browser can be opened, the page says so and names the command.
> - An edited answer survives the page's refreshes and is sent exactly as written. Loading the recommendation does not silently replace text the person already wrote.
> - With several questions on one ticket, the loaded text says which answer belongs to which question.
> - Approving and declining proposals follows the same rule: buttons, not commands.
> - Tests cover the guards and that the key is not given out. `docs/DESIGN.md` is updated.
> 
> **Not now:** sign-in, and unlocking from another computer.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a locked dashboard gets an "Unlock" button that makes the hub open the unlocked page, at the same place, in this computer's default browser. Question and proposal cards look the same locked and unlocked, with their controls switched off while locked. The recommended answer can be loaded into the answer field and edited before it is sent.
- Verified on base `2ca069f`, by reading the code and with three harmless requests to the running hub (no browser run):
  - The lock notice is one shared card and offers only `factory open` to copy. It shows on Needs you (when something waits), New ticket, Add a repository, Machines, and Agents.
  - Locked question cards show a `factory ... answer` command. Locked proposal cards show two `factory ... ticket state` commands. Unlocked, they show the answer field and buttons, and Approve and Decline.
  - A question without a ticket shows a `queue show` command even when unlocked, since there is no button for it.
  - `factory open` writes a private file that sends the browser to the page with the key in the address fragment, then starts the system opener on that file. The page stores the key and always goes to Home, so the place the person was on is not carried today.
  - `factory open` is refused in a seat session. The hub already drops the seat variables from its environment.
  - Action guards as they are: `POST /api/do/open` without a key gives 403 `locked`; with a foreign `Origin`, 403; with a foreign `Host`, 403. A missing `Origin` is accepted. A hub that listens beyond this machine refuses every action.
  - "Go with the recommendation" sends generated text at once. With several questions it puts each question before its recommendation. Nothing loads a recommendation into the field.
  - Typed answers are already kept by field name across redraws. The page trims the text before it sends it.
  - No other local ticket, GitHub issue, or pull request covers or rejects this. T-15 (merged) changed the lock notice and the look of disabled fields, which this builds on.
- Where it lives: the embedded dashboard's script and styles, the hub's actions (guards, page key, the private file), the `open` command, and `docs/DESIGN.md` (Agent settings "On the page", Actions, The same from the command line, `open`).
- Blocked by: none.
- Not checked: how the opener behaves when started by the hub instead of a terminal; what browsers do with the tab that asked; Linux and a machine without a browser.
- For define to settle:
  - The place comes from the request and would end up in a script beside the key. It must be held to a known page address, or it could leak the key or run code.
  - The tab that asked read its lock state when it loaded, so it stays locked after another tab stores the key, until something makes it look again.
  - The page may be open as `localhost` while the opened page uses the configured address. Browsers keep the stored key per address, so the two do not share it.
  - The keyless request must not loosen the key check of any other action. Whether `factory api --do` offers it needs a decision.
- Assumptions:
  - The ticket is the written authority for one request that needs no key. It names the guards that stay.
  - Buttons that are hidden while locked elsewhere (project controls, cancel a ticket, GitHub issues, updates, machines, saving agent settings) stay as they are. The ticket names question and proposal cards.
  - A question without a ticket keeps its command.
  - "Exactly as written" means no rewording or added text. Define decides whether spaces and line breaks at the ends are kept too.
  - When the field already holds the person's text, loading the recommendation asks first or adds to it; define picks one.
  - The page has no script tests in this repository. Rust tests can cover the guards and the key; verify should drive the page in a browser.
