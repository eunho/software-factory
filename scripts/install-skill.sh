#!/usr/bin/env bash
# Link this repo's skills/sdlc-factory into ~/.claude/skills/sdlc-factory.
# Refuses to replace anything there that is not a symlink.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
src="$here/skills/sdlc-factory"
dest_dir="$HOME/.claude/skills"
dest="$dest_dir/sdlc-factory"

if [ ! -f "$src/SKILL.md" ]; then
  echo "install-skill: $src/SKILL.md not found" >&2
  exit 1
fi
mkdir -p "$dest_dir"
if [ -L "$dest" ]; then
  current="$(readlink "$dest")"
  if [ "$current" = "$src" ]; then
    echo "already linked: $dest -> $src"
    exit 0
  fi
  ln -sfn "$src" "$dest"
  echo "relinked: $dest -> $src (was $current)"
  exit 0
fi
if [ -e "$dest" ]; then
  echo "install-skill: $dest exists and is not a symlink; move it away first" >&2
  exit 1
fi
ln -s "$src" "$dest"
echo "linked: $dest -> $src"
