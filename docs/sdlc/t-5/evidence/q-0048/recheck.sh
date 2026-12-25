set -eu
unset FACTORY_HOME FACTORY_INSTANCE FACTORY_RUN FACTORY_RUN_SESSION FACTORY_SEAT GIT_CONFIG_GLOBAL GIT_EDITOR GIT_PAGER
base=docs/sdlc/t-5/evidence
out=$base/q-0048
run_check() {
    echo "$ $*"
    "$@" || { code=$?; echo "exit $code"; return "$code"; }
    echo 'exit 0'
}
for probe in probe.py q-0038/team.py q-0040/manifest.py q-0044/projects.py q-0046/links.py; do
    run_check python3 -u "$base/$probe" > "$out/$(basename "$probe" .py).log" 2>&1
done
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
{
    run_check target/debug/factory api --help
    run_check sed -n '1397,1421p;1537,1538p;1663,1669p' docs/DESIGN.md
    export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
    export HOME="$scratch" FACTORY_HOME="$scratch/records"
    run_check cargo run -- specs preview sdlc-factory
} > "$out/ac14.log" 2>&1
