//! SPDX-License-Identifier: MPL-2.0
//! Copyright (c) 2026 Hyperpolymath Estate
//!
//! First-party gate logic: verdict aggregation, the exit-code mapping, and the
//! name rules (JSONC carve-out, pruned directories, which files are scanned).
//
// Like `framing_core.rs`, this file is compiled by this crate and, from the
// same bytes, by the Creusot harness in `verification/creusot`. It depends on
// nothing but `core`, and every contract is behind `cfg(creusot)`.
//
// The contract this implements is JSON-POLICY section 3 (the gate) in
// metadatastician/standards; this file does not redefine it. Names are matched
// on bytes, so a file name that is not UTF-8 is handled like any other.
//
// STATUS: the contracts have NOT been run through Creusot; the rows are
// `OPEN` in `verification/PROOF-STATUS.adoc`. The behaviour is `TESTED` by
// the tests at the end of this file and by `tests/gate.rs`.

#[cfg(creusot)]
use creusot_std::prelude::*;

/// What the gate concluded about one scanned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verdict {
    /// Valid and exactly canonical.
    Canonical,
    /// Valid but not canonical.
    NotCanonical,
    /// Unparseable, not I-JSON, unreadable, or the checker itself failed.
    Invalid,
}

impl Verdict {
    /// The severity rank: invalid outranks not canonical outranks canonical.
    #[cfg_attr(creusot, check(terminates))]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Canonical => 0,
            Self::NotCanonical => 1,
            Self::Invalid => 2,
        }
    }

    /// The worse of two verdicts.
    #[cfg_attr(creusot, check(terminates))]
    #[cfg_attr(creusot, ensures(result.rank() >= self.rank() && result.rank() >= other.rank()))]
    #[cfg_attr(creusot, ensures(result == self || result == other))]
    pub const fn worse(self, other: Self) -> Self {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

/// The counts the summary line reports. Counters saturate, so counting can
/// never panic; a gate that cannot count must still not report a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Files scanned and classified (carve-outs excluded).
    pub total: u64,
    /// Files classified canonical.
    pub canonical: u64,
    /// Files classified not canonical.
    pub noncanonical: u64,
    /// Files classified invalid.
    pub invalid: u64,
    /// Tool-demanded JSONC files skipped.
    pub skipped: u64,
}

impl Tally {
    /// Count one classified file.
    #[cfg_attr(creusot, check(terminates))]
    pub fn add(&mut self, verdict: Verdict) {
        self.total = self.total.saturating_add(1);
        match verdict {
            Verdict::Canonical => self.canonical = self.canonical.saturating_add(1),
            Verdict::NotCanonical => self.noncanonical = self.noncanonical.saturating_add(1),
            Verdict::Invalid => self.invalid = self.invalid.saturating_add(1),
        }
    }

    /// Count one skipped JSONC carve-out.
    #[cfg_attr(creusot, check(terminates))]
    pub fn skip(&mut self) {
        self.skipped = self.skipped.saturating_add(1);
    }

    /// Whether any scanned file was not canonical or was invalid.
    #[cfg_attr(creusot, check(terminates))]
    pub const fn has_findings(&self) -> bool {
        self.noncanonical > 0 || self.invalid > 0
    }
}

/// The gate's exit status once it could look at everything: 1 when `enforce`
/// is set and there is any finding, else 0. Exit 2 ("could not look") is not
/// produced here; the caller returns it before any verdict exists.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == 0u8 || result == 1u8))]
#[cfg_attr(creusot, ensures((result == 1u8) == (enforce && tally.has_findings())))]
pub const fn exit_code(enforce: bool, tally: &Tally) -> u8 {
    if enforce && tally.has_findings() {
        1
    } else {
        0
    }
}

/// Directory names the walk never enters: VCS metadata and regenerable build
/// trees. Matched against one path component.
#[cfg_attr(creusot, check(terminates))]
pub fn is_pruned_name(name: &[u8]) -> bool {
    name == b".git" || name == b"node_modules" || name == b"target" || name == b"_build"
}

/// Which gate checker a file name selects, or `None` when it is not scanned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `*.json`: one JSON document, estate file profile.
    Json,
    /// `*.jsonl`: JSON Lines, one canonical record per line.
    JsonLines,
}

/// Whether `bytes` ends with `suffix`.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == (bytes@.len() >= suffix@.len()
    && forall<j> 0 <= j && j < suffix@.len() ==>
        bytes@[bytes@.len() - suffix@.len() + j] == suffix@[j])))]
fn ends_with(bytes: &[u8], suffix: &[u8]) -> bool {
    if bytes.len() < suffix.len() {
        return false;
    }
    let start = bytes.len() - suffix.len();
    let mut i = 0;
    #[cfg_attr(creusot, variant(suffix@.len() - i@))]
    #[cfg_attr(creusot, invariant(i@ <= suffix@.len()))]
    #[cfg_attr(creusot, invariant(forall<j> 0 <= j && j < i@ ==> bytes@[start@ + j] == suffix@[j]))]
    while i < suffix.len() {
        if bytes[start + i] != suffix[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `bytes` starts with `prefix`.
#[cfg_attr(creusot, check(terminates))]
fn starts_with(bytes: &[u8], prefix: &[u8]) -> bool {
    if bytes.len() < prefix.len() {
        return false;
    }
    let mut i = 0;
    #[cfg_attr(creusot, variant(prefix@.len() - i@))]
    #[cfg_attr(creusot, invariant(i@ <= prefix@.len()))]
    while i < prefix.len() {
        if bytes[i] != prefix[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The kind of a file name: `*.jsonl` is JSON Lines, any other `*.json` is a
/// JSON document, anything else is not scanned. A bare `.json` is a document.
#[cfg_attr(creusot, check(terminates))]
pub fn kind_of(name: &[u8]) -> Option<Kind> {
    if ends_with(name, b".jsonl") {
        Some(Kind::JsonLines)
    } else if ends_with(name, b".json") {
        Some(Kind::Json)
    } else {
        None
    }
}

/// Whether `path` is tool-demanded JSONC the policy carves out: a
/// `devcontainer.json` or a `.json` file under a `.vscode` directory.
///
/// This is the shell `case` rule the first gate used, so `*` may span `/`:
/// `*/devcontainer.json`, `devcontainer.json`, `*/.vscode/*.json` and
/// `.vscode/*.json`. A leading `./` must already be stripped.
#[cfg_attr(creusot, check(terminates))]
pub fn is_jsonc_carve_out(path: &[u8]) -> bool {
    const DEVCONTAINER: &[u8] = b"devcontainer.json";
    const VSCODE: &[u8] = b".vscode/";
    const JSON: &[u8] = b".json";
    if path == DEVCONTAINER {
        return true;
    }
    if ends_with(path, DEVCONTAINER)
        && path.len() > DEVCONTAINER.len()
        && path[path.len() - DEVCONTAINER.len() - 1] == b'/'
    {
        return true;
    }
    if !ends_with(path, JSON) {
        return false;
    }
    // `.vscode/*.json` at the start, or `*/.vscode/*.json` anywhere: the
    // directory marker must leave room for the `.json` that ends the path.
    let mut at = 0;
    while at + VSCODE.len() + JSON.len() <= path.len() {
        if starts_with(&path[at..], VSCODE) && (at == 0 || path[at - 1] == b'/') {
            return true;
        }
        at += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_outranks_not_canonical_outranks_canonical() {
        use Verdict::{Canonical, Invalid, NotCanonical};
        let all = [Canonical, NotCanonical, Invalid];
        for a in all {
            for b in all {
                let w = a.worse(b);
                assert!(w.rank() >= a.rank() && w.rank() >= b.rank());
                assert!(w == a || w == b);
                assert_eq!(w, b.worse(a), "worse is symmetric");
            }
        }
        assert_eq!(Canonical.worse(Invalid), Invalid);
        assert_eq!(NotCanonical.worse(Invalid), Invalid);
        assert_eq!(Invalid.worse(NotCanonical), Invalid);
        assert_eq!(Canonical.worse(NotCanonical), NotCanonical);
    }

    #[test]
    fn exit_code_is_one_only_when_enforcing_with_findings() {
        let mut t = Tally::default();
        assert_eq!(exit_code(true, &t), 0);
        assert_eq!(exit_code(false, &t), 0);
        t.add(Verdict::Canonical);
        assert_eq!(exit_code(true, &t), 0);
        t.add(Verdict::NotCanonical);
        assert_eq!(exit_code(true, &t), 1);
        assert_eq!(
            exit_code(false, &t),
            0,
            "report-only never fails on findings"
        );
        let mut t = Tally::default();
        t.add(Verdict::Invalid);
        assert_eq!(exit_code(true, &t), 1);
        t.skip();
        assert_eq!((t.total, t.invalid, t.skipped), (1, 1, 1));
    }

    #[test]
    fn counters_saturate_instead_of_panicking() {
        let mut t = Tally {
            total: u64::MAX,
            invalid: u64::MAX,
            ..Tally::default()
        };
        t.add(Verdict::Invalid);
        t.skip();
        assert_eq!((t.total, t.invalid), (u64::MAX, u64::MAX));
        assert!(t.has_findings());
    }

    #[test]
    fn carve_out_matches_the_shell_case_rule() {
        for yes in [
            "devcontainer.json",
            "a/devcontainer.json",
            ".devcontainer/devcontainer.json",
            ".vscode/settings.json",
            ".vscode/.json",
            "a/.vscode/settings.json",
            "a/b/.vscode/deeper/x.json",
            ".vscode/sub/x.json",
        ] {
            assert!(is_jsonc_carve_out(yes.as_bytes()), "{yes}");
        }
        for no in [
            "xdevcontainer.json",
            "a/xdevcontainer.json",
            "devcontainer.jsonl",
            "vscode/settings.json",
            "a.vscode/settings.json",
            ".vscode/settings.jsonl",
            ".vscode/",
            ".vscode",
            "a/.vscode/x.txt",
            "plain.json",
        ] {
            assert!(!is_jsonc_carve_out(no.as_bytes()), "{no}");
        }
    }

    #[test]
    fn names_select_the_checker() {
        assert_eq!(kind_of(b"a.json"), Some(Kind::Json));
        assert_eq!(kind_of(b".json"), Some(Kind::Json));
        assert_eq!(kind_of(b"a.jsonl"), Some(Kind::JsonLines));
        assert_eq!(kind_of(b"a.json5"), None);
        assert_eq!(kind_of(b"json"), None);
        assert!(is_pruned_name(b".git") && is_pruned_name(b"target"));
        assert!(is_pruned_name(b"node_modules") && is_pruned_name(b"_build"));
        assert!(!is_pruned_name(b".github") && !is_pruned_name(b"targets"));
    }
}
