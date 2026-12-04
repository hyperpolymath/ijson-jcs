#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Proof gate for the Creusot harness in verification/creusot.
#
# The gate passes only if all of these hold:
#   1. the verifier image is pinned by digest (NAME[:TAG]@sha256:<64 hex>);
#   2. the production scope is not empty: every file in
#      verification/creusot/SCOPE exists and is included by the harness;
#   3. the tracked tree is clean, so the result describes one revision;
#   4. TRUE control: the verifier accepts the production scope and the true
#      controls;
#   5. FALSE control: with the `false-control` feature the verifier adapter
#      reports each false control in controls.rs as an unproved goal.
# It then writes a receipt that binds the result to the commit and to the
# sha256 of every input file. An accepted false control, or a refusal that
# does not name the false controls, fails the gate.
#
# The verifier invocation (PROOF_VERIFIER_CMD) has NOT been confirmed against
# a real Creusot image: none exists yet in hyperpolymath/prover-images. Until
# it has, this gate has only ever run against the stub in
# scripts/tests/proof-gate-test.sh, and a stub run is not evidence.
set -euo pipefail

gate=$(realpath "$0")
root=$(cd "$(dirname "$gate")/../.." && pwd)
harness=verification/creusot
receipt=target/proofs/creusot-receipt.json
image=${PROVER_IMAGE:-}
engine=${ENGINE:-podman}
verifier_cmd=${PROOF_VERIFIER_CMD:-}
stub=${PROOF_GATE_STUB:-}

while (($#)); do
  case $1 in
    --root) root=$(cd "$2" && pwd); shift 2 ;;
    --receipt) receipt=$2; shift 2 ;;
    *) echo "usage: gate.sh [--root DIR] [--receipt FILE]" >&2; exit 2 ;;
  esac
done
cd "$root"

fail() { echo "proof-gate: FAIL: $*" >&2; exit 1; }
rm -f -- "$receipt"
command -v jq >/dev/null || fail "jq is required to encode the receipt"

# 1. Pinned image. A stub run names itself instead and can never be mistaken
#    for a verifier run: the receipt records it.
if [[ -n $stub ]]; then
  [[ -x $stub ]] || fail "PROOF_GATE_STUB is not executable: $stub"
  image="stub:not-a-verifier"
  echo "proof-gate: STUB verifier in use; this run is not evidence" >&2
elif [[ ! $image =~ ^[a-z0-9][a-z0-9._/-]*(:[A-Za-z0-9._-]+)?@sha256:[0-9a-f]{64}$ ]]; then
  fail "PROVER_IMAGE must be pinned as NAME[:TAG]@sha256:<64 hex>, got '${image}'"
elif [[ -z $verifier_cmd ]]; then
  fail "PROOF_VERIFIER_CMD must select the prover image's diagnostic adapter"
fi

# 2. Non-empty production scope, included by path.
[[ -f $harness/SCOPE ]] || fail "$harness/SCOPE is missing"
mapfile -t scope < <(grep -v '^[[:space:]]*\(#\|$\)' "$harness/SCOPE")
((${#scope[@]} > 0)) || fail "production scope is empty"
for file in "${scope[@]}"; do
  [[ -f $file ]] || fail "scope file does not exist: $file"
  grep -qF "#[path = \"../../../$file\"]" "$harness/src/lib.rs" \
    || fail "harness does not include $file by path"
done

# The false controls the refusal must name.
mapfile -t false_controls < <(sed -n 's/^pub fn \(false_control_[a-z0-9_]*\)(.*/\1/p' "$harness/src/controls.rs")
((${#false_controls[@]} > 0)) || fail "no false control found in $harness/src/controls.rs"
grep -q '^pub fn true_control_' "$harness/src/controls.rs" || fail "no true control found"

# 3. One revision.
inputs=("${scope[@]}" "$harness/Cargo.toml" "$harness/Cargo.lock" "$harness/src/lib.rs" "$harness/src/controls.rs" "$harness/SCOPE" scripts/proofs/gate.sh)
commit=$(git rev-parse HEAD) || fail "not a git checkout"
[[ -z $(git status --porcelain --untracked-files=no) ]] || fail "inputs differ from commit $commit"
cmp -s "$gate" scripts/proofs/gate.sh || fail "running gate differs from commit $commit"

snapshot=$(mktemp -d)
trap 'rm -rf -- "$snapshot"' EXIT
git archive "$commit" | tar -x -C "$snapshot"
for config_dir in . verification "$harness"; do
  for config in Cargo.toml Cargo.lock rust-toolchain rust-toolchain.toml .cargo/config .cargo/config.toml; do
    file=${config_dir#./}/$config
    file=${file#./}
    if [[ -f $snapshot/$file && $file != "$harness/Cargo.toml" && $file != "$harness/Cargo.lock" ]]; then
      inputs+=("$file")
    fi
  done
done
for file in "${inputs[@]}"; do
  cmp -s "$file" "$snapshot/$file" || fail "input $file differs from commit $commit"
done

# Run the verifier in the harness directory. $1 is the control: true or false.
run_verifier() {
  if [[ -n $stub ]]; then
    (cd "$snapshot/$harness" && "$stub" "$1")
  else
    git archive "$commit" | "$engine" run --rm --interactive --network none "$image" sh -ec '
      work=$(mktemp -d)
      tar -x -C "$work"
      cd "$work/$1"
      export CARGO_TARGET_DIR="$work/target"
      export PROOF_CONTROL="$2"
      exec sh -c "$3"
    ' sh "$harness" "$1" "$verifier_cmd"
  fi
}

mkdir -p "$(dirname "$receipt")" target/proofs

# 4. TRUE control.
status=0
run_verifier true >target/proofs/true-control.log 2>&1 || status=$?
((status == 0)) || { tail -n 40 target/proofs/true-control.log >&2; fail "verifier refused the production scope (exit $status)"; }

# 5. FALSE control.
status=0
run_verifier false >target/proofs/false-control.log 2>&1 || status=$?
((status != 0)) || fail "verifier ACCEPTED the false controls; the check cannot fail, so it shows nothing"
((status == 1)) || fail "false-control run failed unexpectedly (exit $status)"
for control in "${false_controls[@]}"; do
  grep -qxF "error: $control: goal not proved" target/proofs/false-control.log \
    || fail "verifier refused, but not because of $control"
done

# Receipt: commit, image, invocation, and the digest of every input.
verifier=creusot
if [[ -n $stub ]]; then verifier=stub; fi
input_hashes=$(
  for file in "${inputs[@]}"; do
    digest=$(sha256sum <"$snapshot/$file")
    jq -cn --arg file "$file" --arg digest "${digest%% *}" '{($file): $digest}'
  done | jq -cs add
)
refused=$(printf '%s\n' "${false_controls[@]}" | jq -R . | jq -cs .)
encoded=$(jq -cnS --arg commit "$commit" --arg image "$image" --arg invocation "$verifier_cmd" \
  --arg verifier "$verifier" --argjson inputs "$input_hashes" --argjson refused "$refused" \
  '{commit: $commit, controls: {false_refused: $refused, true_accepted: true},
    gate: "creusot", image: $image, inputs: $inputs, invocation: $invocation, verifier: $verifier}')
printf '%s\n' "$encoded" >"$receipt"
echo "proof-gate: PASS at $commit with $image; receipt $receipt"
