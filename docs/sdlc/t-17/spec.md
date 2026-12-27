# T-17: Unlock the page and answer questions without a terminal

## Problem

A person who opens the dashboard by its address finds it locked. "Needs you"
then shows commands to copy where the answer field and buttons would be, so
they do not learn that buttons exist and must go to a terminal to continue. Once
unlocked, they can send the recommended answer only as it is, or write their
own from nothing.

## Outcome

One click on "Unlock" opens the unlocked page in this computer's default
browser, at the page the person was on. Question and proposal cards look the
same locked and unlocked, with their controls switched off while locked. The
recommendation can be loaded into the answer field, changed, and sent.

## Observed on the base (`2ca069f`)

Headless Chrome, the page's own files with made-up data, and the code:

- Locked, "Needs you" has no answer field; it shows one command for the
  question and two for the proposal. A ticket page shows the same question
  command and says nothing about unlocking.
- After another tab of the same browser stores the key, the first tab can read
  it but stays locked until it is loaded anew.
- The page opened as `localhost` stays locked when `127.0.0.1` is unlocked.
- A redraw while a person types a long answer keeps text, focus, and cursor, but
  scrolls the field from 300 px to 0 and shrinks a field dragged to 260 px back
  to 81 px.
- The page removes blank space at the ends of an answer before it sends it. The
  hub does the same when it records any answer.
- `factory open` also uses the default browser. For another browser the way is
  `factory open --print`, which prints the private file to open there.

## Terms

- **Locked**: this browser has no valid page key.
- **Place**: the part of the page's address from `#/`, such as `#/needs`.
- **Unlock request**: `POST /api/do/unlock` with `{"place": "#/needs"}`.
- **Opener**: the system command that opens a file (`open`, `xdg-open`).
- **Private file**: `state/open.html`, which carries the key to the browser.
- **Redraw**: the page drawing itself again, by its regular refresh or after an
  action. Loading the page anew is not a redraw.

## Acceptance criteria

Unlocking on the page:

- AC1 (repro): on a locked page in the default browser, one click on "Unlock"
  opens an unlocked page at the same place. This holds for Needs you, New ticket
  for one project, agent settings for one project, and a file on a ticket page.
  Afterwards the address and the history hold the place and not the key.
- AC2: "Unlock" is on every page that names `factory open` today. It is also on
  a ticket page that shows a locked question or proposal card, and on any page
  where an action was just refused as locked. The notice says that nothing can
  be changed until the browser is unlocked, and does not say that buttons are
  hidden. For a browser that is not the default one, it gives
  `factory open --print` to copy and says to open the file it prints there.
- AC3: after a click that worked, the page says that an unlocked page was opened
  in the default browser of the computer the factory runs on.
- AC4: when no browser can be opened, the page says so and names `factory open`.
  "Unlock" can be clicked again at once.
- AC5: when a browser gets the key, its other open pages at the same address
  unlock without being loaded anew. They keep their place and typed text.

The unlock request:

- AC6: it needs no key and otherwise passes the same guards as an action. Each
  of these is refused as it is for an action today: a foreign or `null`
  `Origin`, a foreign `Host`, a body not sent as JSON, a body that is too large,
  and a hub that listens beyond this machine. Another method opens nothing. A
  refused request starts no opener and does not write the private file.
- AC7: every other action without a valid key is still refused with 403
  `locked`, and so is an unknown action name.
- AC8: the key is in no response, hub log, event line, opener argument, or
  request address. The response also does not hold the path of the private file.
  What the opener prints does not reach the hub's log. The private file stays
  readable by its owner only.
- AC9: only a known page address is used as the place: `#/`, a page name the
  dashboard has, and further parts of letters, digits, `.`, `_`, `-`, `%`, `@`,
  and `/`, at most 512 characters. Any other place, or none, opens Home, and
  nothing of it is written to the private file. Test at least a quote, `<`, a
  backslash, a line break, and a second `#`.
- AC10: the opened address is the one the hub itself listens on. The request's
  `Host`, `Origin`, and body cannot change its name or port.
- AC11: within 30 seconds after an opening that worked, further requests start
  no opener and leave the private file as it is. The answer says that a page was
  just opened. 20 requests at the same time start the opener once.
- AC12: the request is answered within 10 seconds even when the opener does not
  return. An opener still running then counts as opened and is not stopped.

Cards:

- AC13: a locked question card shows the same answer field and buttons, in the
  same order and with the same words, as an unlocked one. All are switched off,
  and no command is shown. It holds on Needs you and on a ticket page.
- AC14: the same is true for Approve and Decline on a proposal card.
- AC15: where "Go with the recommendation" is offered, so is "Edit the
  recommendation". It puts the recommendation in the answer field, moves the
  focus there, and sends nothing. With one question, the text is the
  recommendation alone. With several, each question is followed by its own
  recommendation on the next line, in the card's order, with a blank line
  between questions.
- AC16: when the field holds other text than the one to be loaded, the page asks
  before it replaces it. Refusing leaves the field as it was. A field that is
  empty or holds only blank space is filled without asking.
- AC17: a redraw keeps the answer's text, focus, cursor or selection, scroll
  position, and the height the person gave the field.
- AC18: "Send my answer" sends the field's text unchanged, blank space and line
  breaks at the ends included. A field with only blank space is not sent, and
  the page says to write an answer first. "Go with the recommendation" sends the
  same text as today, whatever the field holds.

Tests and documents:

- AC19: Rust tests cover AC6 to AC12 with a stand-in opener.
- AC20: `docs/DESIGN.md` describes the unlock request, its guards, and its 30
  seconds; the lock notice; the cards; and that `factory api --do` does not
  offer it.
- AC21: the repository's lint and test commands pass.

## Edge cases

- A question without a ticket keeps its `queue show` command, locked and
  unlocked: there is no button for it.
- The page is open as `localhost` and the hub listens on `127.0.0.1`: the opened
  page is unlocked, the asking one stays locked. The message of AC3 tells the
  person where to go on.
- The key becomes invalid while an answer is written: the text stays visible in
  the switched-off field and can be sent once the page is unlocked again.
- No key exists yet: the first unlock request makes it.
- An opening that failed does not start the 30 seconds.
- `factory serve --port` differs from the configured port: AC10 decides.

## Must stay the same

- `factory open`: it starts the daemon if needed, opens Home, has `--print`, and
  is refused for a seat.
- The bodies and results of all other actions, and how answers are recorded.
- Controls that are hidden while locked elsewhere stay hidden: project controls,
  Cancel ticket and Reopen, GitHub issues, updates, machines, saving agent
  settings, and the forms for a ticket or a repository.
- The look of unlocked cards, apart from the new button.
- The page stays plain JavaScript without a library or a build step, puts text
  on the page only as text nodes, and has no inline script. Its security headers
  stay.

## Non-goals

- Sign-in, and unlocking from another computer.
- Choosing a browser on the page.
- Keeping an unsent answer when the page is loaded anew.
- Editing a recommendation when only some of the questions have one. "Go with
  the recommendation" is not offered then either.
- A test framework for the page's script.

## Known limits

- The opener follows the system's setting for HTML files. Where that is not the
  browser, the file opens elsewhere, as with `factory open`.
- Seen through an SSH tunnel, "Unlock" opens the page on the computer that runs
  the hub, not on the one in front of the person.
- A program on this machine can make a page open every 30 seconds. It learns
  nothing from it.
- A hub on `::1` gets an address without brackets, as with `factory open`.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| One request needs no key; all other guards stay | The ticket asks for it and names the guards | `ticket.md` |
| A missing `Origin` stays accepted, as for actions | "The same guards". A browser always sends it here, and another program can write any value | `ticket.md` |
| The hub's own address, not the one the person used | Another account can listen on another port, or on `[::1]` behind the name `localhost`, and would receive the key | factory default |
| An unknown place opens Home instead of failing | The page itself shows Home for an address it does not know | code |
| One opening per 30 seconds for the whole hub | Stops a row of windows. Unlocked pages follow by themselves (AC5), so a second click is rarely needed | factory default |
| An opener that keeps running counts as opened | `xdg-open` can stay until the browser closes; stopping it could close the browser | factory default |
| `factory open --print` is the second way in the notice | The ticket wants the command for a browser that is not the default one, and plain `factory open` uses the default one | `ticket.md`, code |
| `factory open` is named when opening failed | From the person's terminal it may work, and it prints the file if it does not | code |
| `factory api --do unlock` answers `not found` | `factory open` is that command, and the 30 seconds live in the hub | factory default |
| Loaded text leaves out "Go with the recommendation:" | Changed text under those words would contradict them | factory default |
| Ask before replacing, instead of adding below | The page already asks this way, and a second click cannot double the text | factory default |
| "As written" includes the ends of the text as sent | It is the plain reading. The record still drops blank space at the ends, for every answer | `ticket.md`, code |
| Scroll and height survive a redraw | Loaded recommendations are long, and the loss was measured | factory default |

## Verification notes

- Never click "Unlock" on the operator's running hub: it opens a window on their
  screen. Use a hub with its own temporary `FACTORY_HOME` and port, and a
  stand-in `open` or `xdg-open` first on its `PATH` that records its arguments.
- For AC1 and AC5, let a headless browser with one profile open the private
  file, as the opener would.
- For AC17, make sure a redraw took place: the field must be a new element. A
  tab in the background refreshes only every 15 seconds.
- For AC8, search responses, the hub's log, events, and recorded arguments for
  the key's value.
- The page header shows the computer's name. Keep it, home folders, and the key
  out of saved evidence.

## Open questions

None.

## Follow-ups

Noted, not filed: the page stores any key found in an address, so a link on
another site can replace a valid key with a wrong one and lock the browser. This
is so today. It gives nothing away, and "Unlock" repairs it.
