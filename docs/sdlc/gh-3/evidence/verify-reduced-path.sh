#!/bin/bash
set -u
if [[ "$OSTYPE" = msys* || "$OSTYPE" = cygwin* ]]; then
  export PATH='/c/Program Files/nodejs:/mingw64/bin:/usr/bin'
else
  tools=$(mktemp -d /home/eunho/gh3-path-tools-XXXXXXXX)
  for name in bash sh git python3 env dirname head cat ln mkdir rm chmod cp realpath sed grep readlink mktemp sleep date pwd tee find xargs basename wc sort tr printf cut touch mv uname timeout which cmp diff tar ls tail awk seq true false; do
    target=$(command -v "$name")
    if [ -f "$target" ]; then ln -s "$target" "$tools/$name"; fi
  done
  ln -s /home/eunho/.local/node-v24/bin/node "$tools/node"
  export PATH="$tools"
fi
echo "PATH=$PATH"
for excluded in claude codex gh hc; do
  if command -v "$excluded"; then echo "unexpected tool: $excluded"; exit 3; fi
done
node --version
git --version
bash -c 'bash scripts/test.sh'
rc=$?
echo "exit_code=$rc"
exit "$rc"
