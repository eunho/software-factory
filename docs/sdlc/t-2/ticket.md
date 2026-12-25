# T-2

## Ticket (quoted data)

> Add clippy to the gate
>
> Add cargo clippy --all-targets --locked -- -D warnings to the factory gate commands on the base branch so warnings do not return

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: make the factory gate run `cargo clippy --all-targets --locked -- -D warnings`, set in the gate commands on the base branch, so new warnings fail the gate.
- Verified: `docs/sdlc/config.json` on base `405ec63` has only `lint` (`cargo fmt --check`) and `test` (`cargo test --locked`). The requested clippy command, run on a clean export of that commit with clippy 0.1.100, exits 0.
- Where it lives: the project's factory gate configuration.
- Already done or decided: the gate does not run clippy yet. T-1 cleared the warnings, left the gate unchanged by scope, and recorded this as its follow-up. The other local tickets (T-1, T-3) do not cover it.
- Blocked by: none
- Not checked: `cargo test --locked` was not run. Clippy availability in the gate's own environment (including any isolation wrapper) was not checked.
- Assumptions:
  - The ticket is written authority to add this check under `commands`. It raises the bar; `gates` and `limits` stay as they are.
  - Using the empty `typecheck` slot or extending `lint` are both acceptable.
  - The gate reads its policy from the base branch, so the new check applies only after this ticket merges. Verify has to run the command itself on the ticket head.
  - The merge gate is `human`, so a person merges.
