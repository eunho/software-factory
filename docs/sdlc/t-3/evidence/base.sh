set -eu
d=$(mktemp -d)
env -u GIT_CONFIG_GLOBAL git archive 405ec6307f7b32ebc1a3d6372990b0e433572950 | tar -x -C "$d"
(
 cd "$d"
 env -i HOME="$HOME" PATH="$PATH" cargo test --offline --locked -- --list
)
rm -rf "$d"
