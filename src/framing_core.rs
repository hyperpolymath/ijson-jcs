//! SPDX-License-Identifier: MPL-2.0
//! Copyright (c) 2026 Hyperpolymath Estate
//!
//! First-party byte framing: canonical-form comparison and line splitting.
//
// Like `jcs_core.rs`, this file is compiled by this crate and, from the same
// bytes, by the Creusot harness in `verification/creusot`. It depends on
// nothing but `core`, and every contract is behind `cfg(creusot)`.
//
// STATUS: the contracts have NOT been run through Creusot; the rows are
// `OPEN` in `verification/PROOF-STATUS.adoc`. The behaviour is `TESTED` by
// the tests at the end of this file.

#[cfg(creusot)]
use creusot_std::prelude::*;

/// The line feed that ends an estate file and every JSON Lines record.
pub(crate) const LINE_FEED: u8 = b'\n';

/// Whether the first `n` bytes of `a` and of `b` are the same.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, requires(n@ <= a@.len() && n@ <= b@.len()))]
#[cfg_attr(creusot, ensures(result == (forall<j> 0 <= j && j < n@ ==> a@[j] == b@[j])))]
fn prefix_equal(a: &[u8], b: &[u8], n: usize) -> bool {
    let mut i = 0;
    #[cfg_attr(creusot, variant(n@ - i@))]
    #[cfg_attr(creusot, invariant(i@ <= n@))]
    #[cfg_attr(creusot, invariant(forall<j> 0 <= j && j < i@ ==> a@[j] == b@[j]))]
    while i < n {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `input` is exactly `canonical`, or, when `allow_final_lf` is set,
/// `canonical` followed by exactly one line feed.
///
/// With `allow_final_lf` false and `canonical` the JCS bytes this is the
/// library profile; with `canonical` already ending in its line feed it is
/// the estate file profile; with `allow_final_lf` true it is the tolerant
/// rule `ijson-jcs check` has always applied.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == (input@ == canonical@
    || (allow_final_lf && input@ == canonical@.snoc(0x0Au8)))))]
pub(crate) fn matches_canonical(input: &[u8], canonical: &[u8], allow_final_lf: bool) -> bool {
    let n = canonical.len();
    if input.len() == n {
        return prefix_equal(input, canonical, n);
    }
    allow_final_lf
        && input.len() > n
        && input.len() - 1 == n
        && input[n] == LINE_FEED
        && prefix_equal(input, canonical, n)
}

/// The end of the line that starts at `start`: the index of the first line
/// feed at or after `start`, or the length of `input` if there is none.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, requires(start@ <= input@.len()))]
#[cfg_attr(creusot, ensures(start@ <= result@ && result@ <= input@.len()))]
#[cfg_attr(creusot, ensures(forall<j> start@ <= j && j < result@ ==> input@[j]@ != 0x0A))]
#[cfg_attr(creusot, ensures(result@ < input@.len() ==> input@[result@]@ == 0x0A))]
pub(crate) fn line_end(input: &[u8], start: usize) -> usize {
    let mut i = start;
    #[cfg_attr(creusot, variant(input@.len() - i@))]
    #[cfg_attr(creusot, invariant(start@ <= i@ && i@ <= input@.len()))]
    #[cfg_attr(creusot, invariant(forall<j> start@ <= j && j < i@ ==> input@[j]@ != 0x0A))]
    while i < input.len() {
        if input[i] == LINE_FEED {
            return i;
        }
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule this module replaces, as `profile.rs` wrote it.
    fn reference_matches(input: &[u8], canonical: &[u8], allow_final_lf: bool) -> bool {
        input == canonical
            || (allow_final_lf
                && input
                    .strip_suffix(&[LINE_FEED])
                    .is_some_and(|stripped| stripped == canonical))
    }

    /// Every byte string of length up to 5 over `{a, b, LF}`.
    fn short_strings() -> Vec<Vec<u8>> {
        let mut all = vec![Vec::new()];
        let mut last = all.clone();
        for _ in 0..5 {
            let mut next = Vec::new();
            for prefix in &last {
                for byte in [b'a', b'b', LINE_FEED] {
                    let mut s = prefix.clone();
                    s.push(byte);
                    next.push(s);
                }
            }
            all.extend(next.iter().cloned());
            last = next;
        }
        assert_eq!(all.len(), 1 + 3 + 9 + 27 + 81 + 243);
        all
    }

    /// All pairs of short strings, both settings: 364 x 364 x 2 comparisons
    /// against the previous rule.
    #[test]
    fn matches_canonical_as_before() {
        let strings = short_strings();
        for input in &strings {
            for canonical in &strings {
                for allow in [false, true] {
                    assert_eq!(
                        matches_canonical(input, canonical, allow),
                        reference_matches(input, canonical, allow),
                        "{input:?} vs {canonical:?}, allow {allow}"
                    );
                }
            }
        }
        // Exactly one line feed: two are refused, and so is CR LF.
        assert!(matches_canonical(b"{}\n", b"{}", true));
        assert!(!matches_canonical(b"{}\n\n", b"{}", true));
        assert!(!matches_canonical(b"{}\r\n", b"{}", true));
        assert!(!matches_canonical(b"{}\n", b"{}", false));
        assert!(!matches_canonical(b"", b"{}", true));
    }

    /// `line_end` finds the first line feed at or after every start.
    #[test]
    fn line_end_is_the_first_line_feed() {
        for input in short_strings() {
            for start in 0..=input.len() {
                let want = input[start..]
                    .iter()
                    .position(|byte| *byte == LINE_FEED)
                    .map_or(input.len(), |offset| start + offset);
                assert_eq!(line_end(&input, start), want, "{input:?} from {start}");
            }
        }
    }
}
