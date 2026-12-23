#!/usr/bin/env bash
# Runs every fuzz test in CaveCAD with several seeds (spec: docs/superpowers/specs/2026-12-24-fuzz-suite-design.md).
#
#   tools/fuzz.sh                 the fixed default seed plus 4 random seeds (printed, so a failure can be replayed)
#   tools/fuzz.sh 1 987654321     exactly these seeds
#   FUZZ_RANDOM=10 tools/fuzz.sh  the default seed plus 10 random seeds
#
# A fuzz test reads its seed from FUZZ_SEED. Rust fuzz tests are found by grepping the crates for FUZZ_SEED; web ones
# are the apps/web/tests/*.check.ts files that read it. Exits non-zero if any run fails, and lists the seed to replay:
#   FUZZ_SEED=<seed> cargo test -p <crate> --test <name>      (or: FUZZ_SEED=<seed> node ... <file>)
set -uo pipefail
cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"

seeds=("$@")
if [ ${#seeds[@]} -eq 0 ]; then
  seeds=(default)
  n="${FUZZ_RANDOM:-4}"
  for _ in $(seq 1 "$n"); do seeds+=("$(( (RANDOM << 15 | RANDOM) ))"); done
fi
echo "seeds: ${seeds[*]}"

# Rust fuzz tests: integration tests (crates/<crate>/tests/<name>.rs) that read FUZZ_SEED. In-crate fuzz modules
# (src/**) are run by test-name filter instead.
# (bash 3.2 on macOS has no mapfile: plain loops)
rust_tests=(); while IFS= read -r f; do rust_tests+=("$f"); done < <(grep -rl FUZZ_SEED crates/*/tests/*.rs 2>/dev/null | sort)
rust_mods=(); while IFS= read -r f; do rust_mods+=("$f"); done < <(grep -rl FUZZ_SEED crates/*/src 2>/dev/null | sort)
web_tests=(); while IFS= read -r f; do web_tests+=("$f"); done < <(cd apps/web && grep -l FUZZ_SEED tests/*.check.ts 2>/dev/null | sort)

echo "building the Rust fuzz tests once…"
cargo test --no-run -q --workspace >/dev/null 2>&1 || { echo "build failed: run cargo test to see why"; exit 2; }

fail=()
run() { # label, command…
  local label="$1"; shift
  if out="$("$@" 2>&1)"; then
    echo "  ok    $label"
  else
    echo "  FAIL  $label"
    echo "$out" | grep -E "panicked|FAIL|assert|seed" | head -5 | sed 's/^/        /'
    fail+=("$label")
  fi
}

for seed in "${seeds[@]}"; do
  echo "seed $seed"
  if [ "$seed" = default ]; then unset FUZZ_SEED; else export FUZZ_SEED="$seed"; fi
  for f in ${rust_tests[@]+"${rust_tests[@]}"}; do
    crate="$(echo "$f" | cut -d/ -f2)"; name="$(basename "$f" .rs)"
    run "$crate/$name (seed $seed)" cargo test -q -p "$crate" --test "$name"
  done
  for f in ${rust_mods[@]+"${rust_mods[@]}"}; do
    crate="$(echo "$f" | cut -d/ -f2)"; name="$(basename "$f" .rs)"
    run "$crate::$name (seed $seed)" cargo test -q -p "$crate" --lib "$name"
  done
  for f in ${web_tests[@]+"${web_tests[@]}"}; do
    run "web/$(basename "$f") (seed $seed)" bash -c "cd apps/web && node --experimental-strip-types --import ./tests/ts-resolve.mjs '$f'"
  done
done

echo
if [ ${#fail[@]} -eq 0 ] 2>/dev/null || [ -z "${fail[*]-}" ]; then
  echo "all fuzz runs passed (${#seeds[@]} seeds)"
else
  echo "${#fail[@]} failing run(s):"
  printf '  %s\n' ${fail[@]+"${fail[@]}"}
  exit 1
fi
