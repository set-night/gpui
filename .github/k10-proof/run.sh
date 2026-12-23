#!/bin/bash
set -euo pipefail
proof="$PWD/.github/k10-proof"
base=7f73dec971bfbb0be7742f8819d113a6368c4b44
scratch=$(mktemp -d "$RUNNER_TEMP/gpui-k10.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
evidence="$RUNNER_TEMP/k10-evidence"
mkdir -p "$evidence" "$scratch/src" "$scratch/tmp"
git log -2 --format='%H %s' > "$evidence/revisions.log"
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
test "$(git rev-parse HEAD^)" = "$base"
git diff --name-only "$base" HEAD | tee "$evidence/proof-paths.log"
test -z "$(git diff --name-only "$base" HEAD -- . ':!.github/k10-proof' ':!.github/workflows/k10-baseline.yml')"
(cd "$proof" && sha256sum Cargo.toml probe.rs build.sh run.sh) > "$evidence/inputs.sha256"
test "$(sha256sum "$proof/probe.rs" | cut -d' ' -f1)" = 7c275b835c7cefb2aec113270e9cb6e449f7cb612faaa112c7046d955a6b002a
{
    uname -a
    cat /etc/os-release
    lscpu
    grep Cpus_allowed_list /proc/self/status
    cat /proc/sys/kernel/perf_event_paranoid
    df -h "$scratch"
    rustc -Vv
    cargo -V
    printf 'ImageOS=%s ImageVersion=%s\n' "${ImageOS:-}" "${ImageVersion:-}"
} > "$evidence/runner.log"
git archive "$base" | tar -xf - -C "$scratch/src"
cd "$scratch/src"
cp Cargo.lock "$scratch/original.lock"
mkdir -p crates/k10_probe/src
sed -i '/^members = \[/a\    "crates/k10_probe",' Cargo.toml
cp "$proof/Cargo.toml" crates/k10_probe/Cargo.toml
cp "$proof/probe.rs" crates/k10_probe/src/main.rs
cargo tree -p k10_probe -e normal,build,dev,features --target "$(rustc -vV | awk '/^host:/{print $2}')" > "$evidence/features-linux.log" 2> "$evidence/prefetch.log"
python3 - "$scratch/original.lock" Cargo.lock <<'PY'
import sys
import tomllib

def load(path):
    with open(path, 'rb') as handle:
        return tomllib.load(handle)

original = load(sys.argv[1])
bench = load(sys.argv[2])
probe = [entry for entry in bench['package'] if entry['name'] == 'k10_probe']
assert probe == [{'name': 'k10_probe', 'version': '0.0.0', 'dependencies': ['gpui']}], probe
bench['package'].remove(probe[0])
assert original == bench, 'baseline dependency lock changed'
print('Baseline Cargo.lock unchanged apart from k10_probe')
PY
timeout -k 5s 1000s bash "$proof/build.sh" "$scratch" "$evidence" 2>&1 | tee "$evidence/build.log"
if rg -F 'feature "test-support"' "$evidence/features-linux.log" "$evidence/features.log"; then exit 1; fi
binary="$scratch/target/release/k10_probe"
sha256sum "$binary" > "$evidence/binary.sha256"
unset BENCH_MEASUREMENT K10_SWITCH_FIRST K10_OMIT_LOCAL DISPLAY WAYLAND_DISPLAY
cd "$scratch"
timeout -k 5s 20s "$binary" --test 2>&1 | tee "$evidence/smoke.log"
set +e
K10_OMIT_LOCAL=1 timeout -k 5s 20s "$binary" --test '/stay/2' > "$evidence/mutation.log" 2>&1
mutation_status=$?
set -e
printf '%s\n' "$mutation_status" > "$evidence/mutation-exit.log"
test "$mutation_status" -eq 101
grep -F 'assertion `left == right` failed' "$evidence/mutation.log"
CRITERION_HOME="$evidence/criterion-quick" timeout -k 5s 45s "$binary" --bench --quick 2>&1 | tee "$evidence/quick.log"
for run in 1 2 3; do
    unset K10_SWITCH_FIRST
    if [[ "$run" == 2 ]]; then export K10_SWITCH_FIRST=1; fi
    CRITERION_HOME="$evidence/criterion-$run" timeout -k 5s 90s "$binary" --bench 2>&1 | tee "$evidence/run-$run.log"
    test "$(find "$evidence/criterion-$run" -path '*/new/sample.json' | wc -l)" -eq 4
done
