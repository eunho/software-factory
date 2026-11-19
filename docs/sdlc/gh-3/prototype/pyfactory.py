"""Throwaway probe from the gh-3 define run. Nothing imports it.

Question: can the Python factory's output be the parity reference on Windows,
where `factory.ledger` fails to import (`No module named 'fcntl'`)?
Would change the plan if: the M1 commands still failed with fcntl stubbed.
Answer (evidence/define-probes.txt, section 1): yes. `steps`, `ledger`,
`events`, `pause`, `resume`, `project add` and `project list` never take a
lock, so they run with an empty `fcntl` module and print the reference output.
Never use it for a command that appends to the ledger.

Usage: python -I pyfactory.py <repo root> <factory args...>
"""
import sys
import types

sys.path.insert(0, sys.argv[1])
sys.modules["fcntl"] = types.ModuleType("fcntl")
from factory import cli  # noqa: E402

sys.exit(cli.main(sys.argv[2:]))
