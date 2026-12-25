# T-5: `factory api` reads and acts on this factory from the command line

## Problem

The hub's read paths and actions are reachable only over its HTTP port, and
actions also need the page key. Another machine's page will later need to read
and act on this factory over SSH, without a port or a shared key. Today
`factory api` does not exist (exit 2, unrecognized subcommand).

## Outcome

A person, or a program acting for that person, can run `factory api <path>` to
get what the hub answers for that `GET` path, and `factory api --do <action>` to
do what the page does. Both work from the records on disk, with or without a
running hub, through the hub's own code.

## Terms

- **Read paths**: `/api/status`, `/api/board`, `/api/queue`, `/api/events`,
  `/api/artifact`, `/api/work`, `/api/ticket`, `/api/agents`, `/api/projects`,
  `/api/terminal`, with their query strings (`docs/DESIGN.md` section 11).
- **Actions**: the names in the Actions table of the same section (`inspect`,
  `add-project`, `project`, `add-ticket`, `answer`, `issues`, `update`,
  `agents`, `ticket`).
- **Refusal**: any answer for which the hub's HTTP status is not 2xx.

## Acceptance criteria

- AC1: With no hub running, `factory api /api/board` exits 0 and prints the
  board JSON for the records under `FACTORY_HOME`.
- AC2: For every read path, against the same records, the command's standard
  output and the hub's response body are the same JSON. Only values that depend
  on the moment of the call (such as `generated_at`) may differ. A test covers
  each path in the list, including one with query parameters. This holds for an
  absolute `FACTORY_HOME`; a relative one is refused with an error that asks for
  an absolute path. Another spelling of the same path is a known limit. Records written
  by an earlier version with a relative team file path are not covered.
- AC3: `/api/artifact` is the one read path whose success answer is text, not
  JSON. The command prints exactly the hub's body bytes and adds nothing.
- AC4: A read that the hub refuses (unknown path, missing or repeated parameter,
  unknown instance, ticket, seat, or artifact) prints the hub's error JSON on
  standard output and exits 1. Paths outside the read paths, including `/`,
  `/app.js`, `/healthz`, `/api/do/<action>`, and a path without the leading
  slash, answer as an unknown path (`{"error": "not found"}`) and change
  nothing.
- AC5: `factory api --do <action>` reads a JSON body from standard input, does
  what `POST /api/do/<action>` does with that body as the person at the
  keyboard, prints the hub's answer JSON, and exits 0. It needs no page key and
  does not create one. Tests show the same effect on the records as the hub's
  action for at least `add-ticket`, `ticket`, `answer`, and `project`
  (`pause`/`resume`).
- AC6: An action refused by its own checks (for example an unfinished body, an
  unknown project, or a ticket move made for a state the ticket has left)
  prints the same error JSON as the page receives, exits 1, and has the same
  effect on the records as the refusal from the page.
- AC7: An unknown action name prints `{"error": "not found"}`, exits 1, and
  changes nothing.
- AC8: A body longer than the hub's limit (262144 bytes) is refused with
  `{"error": "too long"}`, exit 1, and no change. A body of exactly the limit is
  not refused for its size. Both doors use the one limit constant. The command
  does not buffer input without bound.
- AC9: With `FACTORY_SEAT` or `FACTORY_RUN` set to a non-blank value, including
  through `--run`, `factory api --do` prints an error JSON that says actions are
  for a person, exits 1, and changes nothing. Reads still work there.
- AC10: An action that the command runs is treated as the person's even when
  the shell has `FACTORY_INSTANCE` or `FACTORY_RUN_SESSION` set, as the hub
  does: the result is the same as with them unset.
- AC11: Standard output holds only the answer (one JSON document, or the
  artifact text). Notices and warnings, if any, go to standard error. The
  command returns when its answer is complete; a process an action leaves
  behind (an update, a dispatcher) does not keep the command's standard output
  open.
- AC12: A read does not start a hub, install skills, create the page key, or do
  anything the hub's own `GET` for that path does not do.
- AC13: With an absolute `FACTORY_HOME`, the answers do not depend on the
  directory the command is run from,
  except for records written by an earlier version with a relative team file
  path.
- AC14: `docs/DESIGN.md` describes the command in the hub and CLI sections
  (both forms, exit codes, the agent refusal, the size limit), and
  `factory api --help` names both forms.
- AC15: The repository's `lint` and `test` commands from
  `docs/sdlc/config.json` pass.

## Must stay the same

- The hub's HTTP behavior: paths, bodies, status codes, headers, token and page
  key checks, the loopback-only rule for actions, and the body size limit.
- The shape of every read answer and action body; the page works unchanged.
- Existing commands, their output, and their exit codes.
- One copy of the rules: the command calls the code that answers the hub. It has
  no second list of paths' or actions' behavior, and no HTTP call to a hub.

## Non-goals

- SSH, other machines, and reading or merging another factory.
- A new port, key, token, or permission model.
- New read paths or actions, or changes to what they return.
- Telling a running hub at once about an action made by the command.
- Stopping an agent that clears its own environment variables.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Reads are the `/api/` `GET` paths only; pages and `/healthz` are unknown paths | the ticket names the paths the page reads data from | factory default |
| Success is exit 0; every refusal is exit 1; a malformed command line (no path and no `--do`, or both) is the usual usage error | the CLI contract uses 1 for errors | `docs/DESIGN.md` section 12 |
| JSON may end with a newline the HTTP body lacks; artifact text is exact | "same JSON" for JSON, exact bytes for files | factory default |
| The HTTP-only checks (token, `Host`, origin, content type, page key, non-loopback refusal) do not apply; action checks and the size limit do | they guard the port; the ticket says the caller is already the person | ticket |
| `--run` and `FACTORY_RUN` count the same; a blank value counts as unset | matches `factory open` | factory default |
| Reads are allowed to agents | the ticket refuses only `--do`; agents can already read these records | ticket |
| The agent refusal is a guard against mistakes, not a security boundary | same limit as the page key | `docs/DESIGN.md` Known limits |
| A relative `FACTORY_HOME` is refused; AC2 and AC13 cover an absolute home. Earlier records with a relative team path stay a known limit | no relative home to resolve | person (answer 3, q-0049; replaces answer 1, q-0041, where they differ) |
| `--do` takes the bare action name (`ticket`, not `/api/do/ticket`) | ticket form `--do <action>` | ticket |
| A running hub sees an action at its next poll | the wake flag is inside the hub's process | factory default |
| A relative folder in `inspect` or `add-project` resolves as the shared function resolves it for the calling process | the page's hub does the same from its own directory; AC13 covers reads | factory default |

## Open questions

None.

## Follow-ups

- Reaching this command from another machine over SSH (the later tickets).
- Decide whether reads that carry ticket text (`/api/work`, `/api/ticket`,
  `/api/terminal`) should be refused to agent sessions; today an agent can read
  the same records from disk.
