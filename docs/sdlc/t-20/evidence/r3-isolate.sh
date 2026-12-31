set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for name in gh codex claude; do
  printf '#!/bin/sh\necho "%s" >> "%s/calls"\n' "$name" "$tmp" > "$tmp/$name"
done
printf '#!/bin/sh\ncase "$*" in *"exec sh -s"*) echo login >> "%s/calls"; exit 1;; esac\nexec /bin/sh "$@"\n' "$tmp" > "$tmp/shell"
chmod +x "$tmp"/*
export PATH="$tmp:$PATH" SHELL="$tmp/shell"
claude
grep -qx claude "$tmp/calls"
echo "Recorder control passed"
: > "$tmp/calls"
if [ "$1" = cycle ]; then
  cargo test --locked --test cycle card_text_of_agents_is_on_the_card_alone -- --exact
else
  PART="$1" node docs/sdlc/t-20/evidence/page.mjs src/web target/debug/factory
fi
cat "$tmp/calls"
test ! -s "$tmp/calls"
echo "Zero recorded calls"
