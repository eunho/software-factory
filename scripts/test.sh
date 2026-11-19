#!/usr/bin/env bash
# The gate's test command: the Node suite everywhere, the Python suite where Python can run it.
cd "$(dirname "$0")/.." || exit 1
status=0
node --test "tests/node/**/*.test.js" || status=1
if python3 -c 'import fcntl' >/dev/null 2>&1; then
  python3 -m unittest discover -s tests -v || status=1
else
  echo "Python suite skipped: python3 is missing or cannot import fcntl (it runs on macOS and Linux)"
fi
exit $status
