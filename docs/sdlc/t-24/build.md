# T-24 Build

## Takeover

Run q-0312-r1 took over from q-0307-r1 at a1d2913. The pushed branch already
contained the base f47765e and all seven slices. There were no open findings,
answers or earlier build report. This run checked the pushed changes against
the spec, corrected the Codex lookup and repeated the final checks.

## Pushed work and proof

The tests below run as part of the locked suite. The cycle tests use private
homes, tmux and stand-ins writing invented session records.

| Commit | Change | Evidence |
| --- | --- | --- |
| 4f4ca78 | Match Claude Code refusals, persist a shared pause, release the item and retire its session before replacement | Five-hour and weekly cycle tests, late reset, quoted records, unreadable files and damaged pause state |
| 3f49154 | Match Codex launch prompts and structured stops, select the later full window | Codex reader tests and cycle tests for full windows and missing windows |
| 1986e98 | Recognise completed wrap-up turns and grow unknown waits from 5 to 120 minutes | Wrap-up, release, delay cap, concurrent stops and recovery tests |
| 67a2223 | Exclude limit outcomes from attempts and retry selection while retaining run history | Three stops with a cap of two, pushed running counts, packet correction and two real take-backs |
| 53ebc5b | Select an eligible fallback or wait | Fallback and judge tests, including both harnesses paused |
| 24f96ca, a1d2913 | Keep the on-demand session and notify it once after the pause | Lead cycle tests and handled-stop reader test |
| b732842 | Show pauses and waiting work and let a person resume a harness | Board, ticket, page key, agent refusal and resume cycle checks |
| 14fa718 | Exclude runs starting later than the stopped run from the Codex lookup and pass the session as one argument to remove a lint suppression | Regression and targeted results below |

## AC4 correction

The lookup excluded the current run but accepted newer runs. Before the fix,
`cargo test --locked --test cycle limits_codex_does_not_borrow` failed with
`known: true` and a five-hour window from a later run. After the fix,
`cargo test --locked --test cycle limits_codex` passed all three tests.
Run start times have second precision, so runs starting in the same recorded
second can supply windows to each other. DESIGN documents this boundary.

## Verification scope

Build used stand-ins. Independent Verify owns the live poll timing, hub
restart and browser walkthrough. No provider request was made to check usage.
The original ticket quotation retains its trailing spaces.

## Final Build checks at 14fa718

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` exited 0.
- `cargo test --locked` exited 0 with 348 passed (174 library, 12 CLI, 144 cycle, 18 machine), 0 failed, 0 ignored.

Build passes. The factory gate and independent Verify remain due.
