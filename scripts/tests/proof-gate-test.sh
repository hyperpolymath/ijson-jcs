#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
#
# Firing and silence fixtures for scripts/proofs/gate.sh, run against STUB
# verifiers. This tests the gate's own logic: that it passes on an honest
# verifier and fails on each way a proof gate can be empty or dishonest. It
# runs no prover and is not proof evidence.
set -euo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0

# A throwaway repository holding the gate's inputs at one commit.
fixture() {
  local dir=$work/$1
  mkdir -p "$dir/src" "$dir/verification" "$dir/scripts/proofs" "$dir/.cargo"
  cp scripts/proofs/gate.sh "$dir/scripts/proofs/"
  cp rust-toolchain.toml "$dir/"
  printf '[build]\n' >"$dir/.cargo/config.toml"
  cp src/jcs_core.rs src/ijson_core.rs src/framing_core.rs src/gate_core.rs "$dir/src/"
  cp -r verification/creusot "$dir/verification/"
  rm -rf "$dir/verification/creusot/target"
  git -C "$dir" init -q
  git -C "$dir" -c user.name=fixture -c user.email=fixture@example.invalid \
    -c commit.gpgsign=false add -A
  git -C "$dir" -c user.name=fixture -c user.email=fixture@example.invalid \
    -c commit.gpgsign=false commit -q -m fixture
  echo "$dir"
}

# Stub verifiers. $1 is "true" or "false" (which control is being run).
stub() {
  local path=$work/stub-$1
  printf '#!/usr/bin/env bash\n%s\n' "$2" >"$path"
  chmod +x "$path"
  echo "$path"
}
honest=$(stub honest 'if [[ $1 == false ]]; then echo "error: false_control_ordering: goal not proved"; echo "error: false_control_literal: goal not proved"; echo "error: false_control_noncharacter: goal not proved"; echo "error: false_control_framing: goal not proved"; exit 1; fi')
accepts_all=$(stub accepts-all 'exit 0')
refuses_all=$(stub refuses-all 'echo "error: toolchain missing"; exit 1')
wrong_reason=$(stub wrong-reason 'if [[ $1 == false ]]; then echo "error: could not compile"; exit 1; fi')
progress_only=$(stub progress-only 'if [[ $1 == false ]]; then
  for control in ordering literal noncharacter framing; do echo "checking false_control_$control"; done
  echo "error: solver crashed"; exit 1
fi')
one_control=$(stub one-control 'if [[ $1 == false ]]; then echo "error: false_control_ordering: goal not proved"; exit 1; fi')

# case NAME WANT_EXIT WANT_PHRASE ENV... (run in a fresh fixture, after an
# optional mutation given as MUTATE='shell command run in the fixture').
case_() {
  local name=$1 want=$2 phrase=$3 dir got out
  shift 3
  dir=$(fixture "$name")
  if [[ -n ${MUTATE:-} ]]; then (cd "$dir" && eval "$MUTATE"); fi
  set +e
  out=$(env "$@" bash "$dir/scripts/proofs/gate.sh" --receipt "$dir/target/receipt.json" 2>&1)
  got=$?
  set -e
  if [[ $got != "$want" || $out != *"$phrase"* ]]; then
    echo "FAIL $name: exit $got (want $want), output: $out" >&2
    fail=1
  elif [[ $want == 0 && ! -s $dir/target/receipt.json ]]; then
    echo "FAIL $name: passed without a receipt" >&2
    fail=1
  elif [[ $want != 0 && -e $dir/target/receipt.json ]]; then
    echo "FAIL $name: failed but left a receipt" >&2
    fail=1
  else
    echo "ok $name"
  fi
}

# Silence: an honest verifier passes, and the receipt binds commit and inputs.
invocation=$'adapter "quoted" \\path\nnext line'
case_ honest 0 "proof-gate: PASS" PROOF_GATE_STUB="$honest" PROOF_VERIFIER_CMD="$invocation"
receipt=$work/honest/target/receipt.json
commit=$(git -C "$work/honest" rev-parse HEAD)
digest=$(sha256sum "$work/honest/src/jcs_core.rs" | cut -d' ' -f1)
for want in "\"commit\":\"$commit\"" "\"src/jcs_core.rs\":\"$digest\"" '"verifier":"stub"' \
  '"false_refused":["false_control_ordering","false_control_literal","false_control_noncharacter","false_control_framing"]'; do
  grep -qF "$want" "$receipt" || { echo "FAIL receipt lacks $want" >&2; fail=1; }
done
jq -e --arg invocation "$invocation" '.invocation == $invocation and
  (.inputs | has("scripts/proofs/gate.sh") and has("rust-toolchain.toml") and has(".cargo/config.toml"))' \
  "$receipt" >/dev/null || { echo "FAIL receipt invocation or configuration" >&2; fail=1; }
if env -u PROVER_IMAGE -u PROOF_GATE_STUB bash "$work/honest/scripts/proofs/gate.sh" --receipt "$receipt" 2>/dev/null ||
   [[ -e $receipt ]]; then
  echo "FAIL preflight failure left a stale receipt" >&2
  fail=1
fi

# Firing: each way the gate could be empty or dishonest.
case_ false-control-accepted 1 "ACCEPTED the false controls" PROOF_GATE_STUB="$accepts_all"
case_ true-control-refused 1 "refused the production scope" PROOF_GATE_STUB="$refuses_all"
case_ refused-for-another-reason 1 "but not because of false_control_ordering" PROOF_GATE_STUB="$wrong_reason"
case_ progress-is-not-a-refusal 1 "but not because of false_control_ordering" PROOF_GATE_STUB="$progress_only"
case_ one-false-control-not-refused 1 "but not because of false_control_literal" PROOF_GATE_STUB="$one_control"
case_ image-not-pinned 1 "must be pinned" PROVER_IMAGE="ghcr.io/hyperpolymath/prover-images/creusot:latest"
case_ image-missing 1 "must be pinned"
MUTATE=': >verification/creusot/SCOPE' \
  case_ empty-scope 1 "production scope is empty" PROOF_GATE_STUB="$honest"
MUTATE='sed -i "/jcs_core/d" verification/creusot/src/lib.rs' \
  case_ scope-not-included 1 "does not include src/jcs_core.rs by path" PROOF_GATE_STUB="$honest"
MUTATE='echo "// edit" >>src/jcs_core.rs' \
  case_ dirty-inputs 1 "inputs differ from commit" PROOF_GATE_STUB="$honest"
MUTATE='echo "# edit" >>scripts/proofs/gate.sh' \
  case_ dirty-gate 1 "inputs differ from commit" PROOF_GATE_STUB="$honest"
MUTATE='sed -i "s/^pub fn false_control_/pub fn renamed_/" verification/creusot/src/controls.rs; git -c user.name=f -c user.email=f@example.invalid -c commit.gpgsign=false commit -qam no-controls' \
  case_ no-false-control 1 "no false control found" PROOF_GATE_STUB="$honest"

exit "$fail"
