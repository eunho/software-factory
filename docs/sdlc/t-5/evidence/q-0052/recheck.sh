set -eu
unset FACTORY_HOME FACTORY_INSTANCE FACTORY_RUN FACTORY_RUN_SESSION FACTORY_SEAT GIT_CONFIG_GLOBAL GIT_EDITOR GIT_PAGER
base=docs/sdlc/t-5/evidence
out=$base/q-0052
run_check() {
    echo "$ $*"
    "$@" || { code=$?; echo "exit $code"; return "$code"; }
    echo 'exit 0'
}
run_check python3 -u "$out/check.py" > "$out/probe.log" 2>&1
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
{
    run_check target/debug/factory api --help
    run_check sed -n '142p;1396,1421p;1536,1537p;1662,1672p' docs/DESIGN.md
    export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
    export HOME="$scratch" FACTORY_HOME="$scratch/records"
    run_check cargo run -- specs preview sdlc-factory
} > "$out/ac14.log" 2>&1
