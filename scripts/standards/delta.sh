#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# SPDX-FileCopyrightText: 2026 Hyperpolymath Estate
#
# delta.sh — carry a verified proposal from the job that ran candidate code to
# the job that holds the credentials, and refuse anything that is not exactly
# a proposal.
#
# WHY: the verify job builds and tests the candidate, so it executes code the
# upstream revision influences. That job must hold no secret. The publish job
# holds the token and key, so it must never execute anything the candidate
# touched. The only thing that crosses is a small tarball, and `accept` is the
# one place that decides whether it is a proposal: a bounded set of paths, the
# pin moved by exactly one line, an append-only log, one new accepted receipt.
# .ci/pins.sh is sourced by the other scripts, so it is checked line by line
# rather than trusted.
#
# USAGE
#   delta.sh export --root DIR --rev SHA OUT.tgz
#   delta.sh accept --root DIR --rev SHA IN.tgz
#
#   export   collect the proposal from a verified working tree
#   accept   validate IN.tgz against the trusted checkout at DIR and, only if
#            every rule holds, write it into DIR
#
# EXIT  0 done; 2 cannot run or the delta is not a proposal.
set -euo pipefail
IS_PROGRAM=delta.sh
here="$(cd -- "${0%/*}" && pwd)"
# shellcheck source=scripts/standards/lib.sh
. "$here/lib.sh"

mode="${1:-}"
[ -n "$mode" ] || ijson_die "$IS_EXIT_CANNOT" "usage: delta.sh export|accept --root DIR --rev SHA FILE"
shift
root="$(ijson_standards_root)"
rev=""
file=""
while [ $# -gt 0 ]; do
  case "$1" in
    --root) root="${2:?--root needs a directory}"; shift 2 ;;
    --rev) rev="${2:?--rev needs a commit}"; shift 2 ;;
    -*) ijson_die "$IS_EXIT_CANNOT" "unknown option $1" ;;
    *)
      [ -z "$file" ] || ijson_die "$IS_EXIT_CANNOT" "unexpected argument: $1"
      file="$1"
      shift
      ;;
  esac
done
ijson_is_revision "$rev" || ijson_die "$IS_EXIT_CANNOT" "--rev must be a full 40-hex commit"
[ -n "$file" ] || ijson_die "$IS_EXIT_CANNOT" "no tarball given"
root="$(cd -- "$root" && pwd)"
ijson_require tar
ijson_require jq "the receipt is checked as JSON"

proposal_text_limit=60000

reject() {
  ijson_die "$IS_EXIT_CANNOT" "not a proposal: $*"
}

case "$mode" in
  export)
    stage="$(mktemp -d)"
    trap 'rm -rf -- "$stage"' EXIT
    mkdir -p "$stage/.ci/receipts" "$stage/target/ci"
    for f in .ci/pins.sh .ci/standards.sha256 .ci/standards-revisions.tsv; do
      [ -f "$root/$f" ] || ijson_die "$IS_EXIT_CANNOT" "missing $f"
      cp -- "$root/$f" "$stage/$f"
    done
    shopt -s nullglob
    receipts=("$root"/.ci/receipts/*"$rev"*.json)
    [ "${#receipts[@]}" -gt 0 ] || ijson_die "$IS_EXIT_CANNOT" "no receipt for $rev"
    cp -- "${receipts[${#receipts[@]}-1]}" "$stage/.ci/receipts/"
    if [ -f "$root/target/ci/proposal.txt" ]; then
      head -c "$proposal_text_limit" "$root/target/ci/proposal.txt" >"$stage/target/ci/proposal.txt"
    fi
    tar -czf "$file" -C "$stage" .ci target
    printf 'delta: exported %s for %s\n' "$file" "$rev"
    ;;
  accept)
    [ -f "$file" ] || ijson_die "$IS_EXIT_CANNOT" "no such tarball: $file"
    stage="$(mktemp -d)"
    trap 'rm -rf -- "$stage"' EXIT

    # 1. Entry names first, before anything is extracted.
    names="$(tar -tzf "$file")" || reject "the tarball is unreadable"
    while IFS= read -r name; do
      name="${name%/}"
      case "$name" in
        .ci | .ci/receipts | target | target/ci) ;;
        .ci/pins.sh | .ci/standards.sha256 | .ci/standards-revisions.tsv | target/ci/proposal.txt) ;;
        .ci/receipts/*)
          base="${name#.ci/receipts/}"
          [[ "$base" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{6}Z-[0-9a-f]{40}\.json$ ]] ||
            reject "unexpected receipt name: $name"
          ;;
        *) reject "unexpected path: $name" ;;
      esac
    done <<<"$names"
    # Regular files and directories only: no links, devices or fifos.
    # The listing is captured whole, then inspected: a reader that exits early
    # (grep -q) would SIGPIPE the producer, and under pipefail that would skip
    # the rejection instead of failing it.
    listing="$(tar -tvzf "$file")" || reject "the tarball listing failed"
    types="$(printf '%s\n' "$listing" | cut -c1 | sort -u)"
    case "$types" in
      "-" | "d" | "-"$'\n'"d" | "d"$'\n'"-") ;;
      *) reject "the tarball holds something other than plain files" ;;
    esac
    tar -xzf "$file" -C "$stage" --no-same-owner --no-same-permissions

    # 2. The pin moves by exactly one line. pins.sh is sourced later, so the
    #    only acceptable difference from the trusted copy is that line.
    old_pins="$root/.ci/pins.sh"
    new_pins="$stage/.ci/pins.sh"
    [ -f "$new_pins" ] || reject "no pins.sh"
    diff_out="$(diff <(grep -v '^readonly STANDARDS_REV=' "$old_pins") \
      <(grep -v '^readonly STANDARDS_REV=' "$new_pins") || true)"
    [ -z "$diff_out" ] || reject "pins.sh changes more than STANDARDS_REV"
    [ "$(grep -c '^readonly STANDARDS_REV=' "$new_pins")" = 1 ] ||
      reject "pins.sh must declare STANDARDS_REV exactly once"
    grep -qxF "readonly STANDARDS_REV='$rev'" "$new_pins" ||
      reject "pins.sh does not pin $rev"
    [ "$(wc -l <"$new_pins")" = "$(wc -l <"$old_pins")" ] ||
      reject "pins.sh changed length"

    # 3. The manifest is a plain sha256sum file: no other content.
    [ -f "$stage/.ci/standards.sha256" ] || reject "no standards.sha256"
    if grep -Env '^[0-9a-f]{64}  [A-Za-z0-9._/-]+$|^$' "$stage/.ci/standards.sha256" >/dev/null; then
      reject "standards.sha256 has a line that is not '<sha256>  <path>'"
    fi
    # The path is the field after the two spaces, so a leading '..' is a
    # component of its own and is caught as well as an embedded one.
    if cut -c67- "$stage/.ci/standards.sha256" | grep -E '^/|(^|/)\.\.(/|$)|(^|/)\.(/|$)|//' >/dev/null; then
      reject "standards.sha256 names a path outside the tree"
    fi
    # A proposal may change hashes and add inputs, never drop one: removing a
    # pinned input needs a human ruling, so every trusted path must survive.
    old_paths="$(cut -c67- "$root/.ci/standards.sha256" | LC_ALL=C sort -u)"
    new_paths="$(cut -c67- "$stage/.ci/standards.sha256" | LC_ALL=C sort -u)"
    dropped="$(comm -23 <(printf '%s\n' "$old_paths") <(printf '%s\n' "$new_paths"))"
    [ -z "$dropped" ] || reject "the manifest drops pinned inputs: ${dropped%%$'\n'*}"

    # 4. The revision log is append-only: the trusted log is a prefix, and every
    #    new line is a five-field record that links back to the old pin.
    old_log="$root/.ci/standards-revisions.tsv"
    new_log="$stage/.ci/standards-revisions.tsv"
    [ -f "$new_log" ] || reject "no revision log"
    old_bytes="$(wc -c <"$old_log" | tr -d ' ')"
    cmp -s <(head -c "$old_bytes" "$new_log") "$old_log" ||
      reject "the revision log rewrote an earlier line"
    old_pin="$(ijson_pin "$root" STANDARDS_REV)"
    manifest_sha="$(ijson_sha256 "$stage/.ci/standards.sha256")"
    added="$(tail -c +"$((old_bytes + 1))" "$new_log")"
    [ -n "$added" ] || reject "the revision log gained no record"
    count=0
    while IFS= read -r record; do
      count=$((count + 1))
      [[ "$record" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]{8}Z$'\t'[0-9a-f]{40}$'\t'[0-9a-f]{40}$'\t'[0-9a-f]{64}$'\t'[A-Za-z0-9._/:-]+$ ]] ||
        reject "malformed revision record: $record"
    done <<<"$added"
    [ "$count" = 1 ] || reject "the revision log gained $count records, not one"
    printf '%s\n' "$added" | awk -F '\t' -v rev="$rev" -v prev="$old_pin" -v sha="$manifest_sha" \
      '$2 == rev && $3 == prev && $4 == sha { ok = 1 } END { exit ok ? 0 : 1 }' ||
      reject "the new record is not $old_pin -> $rev for this manifest"

    # 5. Exactly one new receipt: accepted, for this revision and this manifest.
    shopt -s nullglob
    new_receipts=("$stage"/.ci/receipts/*.json)
    [ "${#new_receipts[@]}" = 1 ] || reject "expected exactly one receipt"
    receipt="${new_receipts[0]}"
    [ ! -e "$root/.ci/receipts/${receipt##*/}" ] || reject "the receipt already exists"
    # Exactly one JSON document, in the canonical bytes the suite requires
    # (sorted keys, no spaces, one final LF); anything else would be copied in
    # and then fail the next ordinary test run.
    printf '%s\n' "$(jq -cS . "$receipt")" | cmp -s - "$receipt" ||
      reject "the receipt is not one canonical JSON document with a single final LF"
    jq -e -s --arg rev "$rev" --arg sha "$manifest_sha" '
      length == 1 and (.[0] |
      .schema == "ijson-jcs/standards-receipt/1"
      and .verdict == "accepted"
      and .standards.revision == $rev
      and .standards.manifest_sha256 == $sha
      and ((.checks | type) == "array") and ((.checks | length) > 0))
    ' "$receipt" >/dev/null ||
      reject "the receipt is not an accepted receipt for $rev and this manifest"

    # 6. Everything held; only now write into the trusted checkout.
    cp -- "$new_pins" "$old_pins"
    cp -- "$stage/.ci/standards.sha256" "$root/.ci/standards.sha256"
    cp -- "$new_log" "$old_log"
    mkdir -p "$root/.ci/receipts" "$root/target/ci"
    cp -- "$receipt" "$root/.ci/receipts/"
    if [ -f "$stage/target/ci/proposal.txt" ]; then
      cp -- "$stage/target/ci/proposal.txt" "$root/target/ci/proposal.txt"
    fi
    printf 'delta: accepted a proposal for %s\n' "$rev"
    ;;
  *) ijson_die "$IS_EXIT_CANNOT" "unknown mode: $mode" ;;
esac
