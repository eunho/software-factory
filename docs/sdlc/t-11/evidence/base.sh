set -ex
for key in $(env | cut -d= -f1 | grep -E '^(FACTORY_|GIT_)'); do unset "$key"; done
base=$(mktemp -d)
git archive 69d8d1d | tar -x -C "$base"
cp tests/machines.rs "$base/tests/"
cd "$base"
cargo test --locked --offline --test machines timed_out
