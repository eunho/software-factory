# T-5

## Ticket (quoted data)

> From https://github.com/eunho/software-factory/issues/5
> > 
> > First step towards running projects on other machines. Another machine's page needs a way to read this factory and act on it over SSH, without a port or a shared key.
> > 
> > **Wanted**
> > 
> > - `factory api <path>` prints the JSON that the hub answers for that `GET` path (`/api/board`, `/api/work`, `/api/ticket?...`, and the others the page uses). It works from the records on disk, also when no hub runs.
> > - `factory api --do <action>` reads a JSON body from standard input and does what `POST /api/do/<action>` does, as the person at the keyboard. It needs no page key: whoever can run the command already is that person.
> > - Both use the hub's own code for answers and actions. There is no second copy of the rules.
> > 
> > **Done when**
> > 
> > - For each read path, the command and the hub give the same JSON for the same records.
> > - An action through the command has the same effect, checks, and refusals as from the page. The exit code is 0 for success and not 0 for a refusal, with the hub's error JSON on standard output.
> > - `--do` is refused for an agent's session (`FACTORY_SEAT` or `FACTORY_RUN` set).
> > - A body over the hub's size limit, an unknown path, and an unknown action are refused.
> > - `docs/DESIGN.md` describes the command, and tests cover the points above.
> > 
> > **Not now:** anything about SSH or other machines.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: a `factory api` command that answers the hub's read paths, and with `--do` runs the hub's actions, from the records on disk, using the hub's own code.
- Verified on base `ed39fc5`: `factory api /api/board` exits 2 with `error: unrecognized subcommand 'api'`, and `factory --help` lists no such command.
- Where it lives: the command line, the hub's read responses, the hub's action dispatch, and the hub API section of `docs/DESIGN.md`.
- Already done or decided: not on the base, and no earlier ticket covers it. The open GitHub issues 6 to 9 (other machines) are later steps, not duplicates. No recorded decision rejects it.
- Blocked by: none
- Not checked: whether every read path can be answered without a running hub (for example the terminal view, which reads from a live session). Nothing was built or run beyond the repro above.
- Assumptions:
  - The read paths are the `/api/` `GET` paths listed in `docs/DESIGN.md`. `/`, the page files, and `/healthz` are not part of the command.
  - `--do` skips only the checks that guard HTTP access (page key, origin, content type, non-loopback hub). The action's own checks and refusals, and the size limit, stay.
  - The agent-session refusal reads `FACTORY_SEAT` and `FACTORY_RUN` as `factory open` does. It is not a defense against an agent that clears them; that matches the page key's documented limit.
  - A running hub may see an action made by the command at its next poll, not at once.
  - SSH and other machines are out of scope.
