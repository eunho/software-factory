# T-3 independent verification

Candidate `ed9bf8575708a7de155fcfe8f5ad09006fd5e368` against
`405ec6307f7b32ebc1a3d6372990b0e433572950` on macOS. The claim changed only
ticket status. No answers were supplied.

Run `python3 docs/sdlc/t-3/evidence/run.py` from the repository root to
recreate the temporary Git filter and environments and run the checks in order.
Logs under `evidence/` include commands, exits and output. Local paths are
represented by $PWD, $HOME and $d. Test parallelism was unchanged.

| Criterion | Verdict | Observation and evidence |
|---|---|---|
| AC1 | pass | Seat identifiers and required clean-only filter, 109 library, 6 CLI and 61 cycle passed. See ac1.log. |
| AC2 | pass | Same counts with all ten other overrides and an extra prefix probe. See ac2.log. |
| AC3 | pass | find exited 0 with no entries in any inherited directory. See ac3.log. |
| AC4 | pass | The exact probe passed once per binary. It re-executes with a made-up name and checks both the test environment and child env output with a positive marker. See ac4.log. |
| AC5 | pass | The YOLO default and hub page tests each ran alone with the AC2 settings. See ac5-lib.log and ac5-cycle.log. |
| AC6 | pass | Clean locked run passed 109/6/61 with zero ignored. See ac6.log, base.log and compare.log. |
| AC7 | pass | Formatting exited 0 with no diagnostics. See ac7.log. |

The default cargo test also passed (default.log). The base inventory from
`sh docs/sdlc/t-3/evidence/base.sh` lists 108/5/60. The archive step unsets
GIT_CONFIG_GLOBAL because the inherited required filter rejected extraction.
`python3 docs/sdlc/t-3/evidence/compare.py` matched every base test by name
across all four full runs. The new probe accounts for all three additions.
The plan's forecast of 62 cycle tests assumed one extra base test. The
candidate meets the spec's explicit 61 and preserves all base tests.

## Findings and limits

No findings. The diff adds test-only setup, including skill installation before
hub startup, and retains the existing assertions and timeout. tmux was present
and the private-notes test passed with its own Git configuration. This run
covers macOS only. Linux constructor execution was not tested.
