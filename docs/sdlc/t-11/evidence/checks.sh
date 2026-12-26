set -ex
for key in $(env | cut -d= -f1 | grep -E '^(FACTORY_|GIT_)'); do unset "$key"; done
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings || exit 1
cargo test --locked
sed -n '1673,1680p' docs/DESIGN.md
