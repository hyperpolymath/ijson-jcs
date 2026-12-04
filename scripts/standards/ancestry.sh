#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# SPDX-FileCopyrightText: 2026 Hyperpolymath Estate
#
# ancestry.sh — refuse a candidate that is not a descendant of the pin.
#
# WHY: a manual dispatch can name any SHA, and codeload serves commits that are
# only reachable from a fork of the standards repository. A proposal has to be
# a fast-forward on the tracked repository's history, or the pin could roll
# back or move onto a revision no maintainer ever merged.
#
# USAGE   ancestry.sh PIN CANDIDATE
# ENVIRONMENT
#   GH_TOKEN                 token for gh api
#   STANDARDS_REPOSITORY     default metadatastician/standards
# EXIT  0 the candidate is ahead of the pin; 2 it is not, or cannot be checked.
set -euo pipefail
IS_PROGRAM=ancestry.sh
here="$(cd -- "${0%/*}" && pwd)"
# shellcheck source=scripts/standards/lib.sh
. "$here/lib.sh"

[ "$#" -eq 2 ] || ijson_die "$IS_EXIT_CANNOT" "usage: ancestry.sh PIN CANDIDATE"
pin="$1"
candidate="$2"
ijson_is_revision "$pin" || ijson_die "$IS_EXIT_CANNOT" "the pin is not a full commit: $pin"
ijson_is_revision "$candidate" || ijson_die "$IS_EXIT_CANNOT" "the candidate is not a full commit: $candidate"
ijson_require gh "ancestry is checked against the standards repository"

repository="${STANDARDS_REPOSITORY:-metadatastician/standards}"
status="$(gh api "repos/$repository/compare/$pin...$candidate" --jq .status 2>&1)" ||
  ijson_die "$IS_EXIT_CANNOT" "cannot compare $pin...$candidate in $repository: ${status##*$'\n'}"
case "$status" in
  ahead) printf 'ancestry: %s is ahead of %s in %s\n' "${candidate:0:12}" "${pin:0:12}" "$repository" ;;
  *) ijson_die "$IS_EXIT_CANNOT" "$candidate is '$status' relative to $pin in $repository; a proposal must be a fast-forward" ;;
esac
