# T-19

## Ticket (quoted data)

> Use the bound hub address for factory open
>
> Follow up T-17: factory open still derives the destination from the configured host. Use the actual listening socket, format IPv6 correctly, and verify destination selection when localhost resolves to both loopback families.

## Brief

Triage: ready for an agent.
- Category: bug
- What is asked: `factory open` sends the browser, with the page key, to the address the hub really listens on, not to one built from the configured host name. IPv6 addresses are written with brackets. A check covers `localhost` resolving to both `127.0.0.1` and `::1`.
- Verified on base `2ca069f`, macOS, with the installed `factory` 0.1.0, in disposable homes (`factory --json daemon start`, then the hub's socket from `lsof` and a GET of the reported address). `localhost` resolved to `::1`, then `127.0.0.1`:

  | Configured host | Other listener, same port | Hub socket | Reported address | Who answers it |
  | --- | --- | --- | --- | --- |
  | `localhost` | `::1` | `127.0.0.1` | `http://localhost:PORT/` | **the other listener** |
  | `localhost` | `127.0.0.1` | `[::1]` | `http://localhost:PORT/` | the hub |
  | `localhost` | none | `[::1]` | `http://localhost:PORT/` | the hub |
  | `::1` | none | `[::1]` | `http://::1:PORT/` | not a valid address: Node's `new URL` rejects it, and accepts `http://[::1]:PORT/` |

  - By code, `factory open` puts exactly this reported address, plus the page key, in the private file it opens. In the first row the key would reach a page served by the other listener, whose script can read it.
  - The same row reported `reachable: true`: the check connects to the first address of the name, whoever listens there.
  - With the default host, `127.0.0.1`, the address is right. The fault needs `localhost` or an IPv6 host in the factory's config.
  - Not a duplicate: T-17 fixes this only for the page's Unlock button (its finding r1), and its build and review notes leave `factory open` as this follow-up. No other ticket, pull request, or issue title covers it.
- Where it lives: the background hub's start and status (which build the address), the hub's bind, the `open` command, and `docs/DESIGN.md` where it describes `factory open`.
- Blocked by: T-17 (pull request 23, open, waiting for a person to merge). It changes the same code, makes the hub read its bound socket, and adds tests with two loopback listeners that this work can reuse. Define can start now; build should start from a base that has T-17.
- Not checked: `factory open` itself, because it refuses to run from a seat; a real browser; Linux.
- Assumptions:
  - The command and the hub are separate processes, so the running hub has to make its bound address known to the command. Define or plan picks how. A stale record from an earlier hub must not be used.
  - When the bound address cannot be learned, for example from a hub started by an older version, `factory open` must not send the key to a guessed name. Define settles what it says instead.
  - The address `factory open` prints, and the one `factory daemon start` and `factory daemon status` report, should match the bound address too, since they share one source.
  - The reachable check should test the hub's own address. If that grows the change, it can be a follow-up.
  - A hub bound to every interface (`0.0.0.0` or `::`) has no single address to open, needs a token, and refuses page actions. Define states what `factory open` does there; today's behavior may stay.
  - The page keeps its key per origin. A browser unlocked at `localhost` will be locked at the numeric address until `factory open` runs once more. That is acceptable.
