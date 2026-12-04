//! SPDX-License-Identifier: MPL-2.0
//! Copyright (c) 2026 Hyperpolymath Estate
//!
//! First-party byte-level core of JCS: key ordering and string escaping.
//
// This file is compiled twice from the same bytes: by this crate, and by the
// Creusot harness in `verification/creusot`, which includes it by path. It
// therefore depends on nothing but `core` and `Vec`, and every contract is
// behind `cfg(creusot)`, so an ordinary build sees plain Rust.
//
// STATUS: the contracts below have NOT been run through Creusot. They are
// written against creusot-std 0.15.0 and are `OPEN` in
// `verification/PROOF-STATUS.adoc` until the pinned prover image discharges
// them. The behaviour is `TESTED` by the differential tests at the end of
// this file.
//
// Both functions work on the UTF-8 bytes of a Rust `str`. That the bytes are
// well-formed UTF-8 is a Rust invariant of `str`, not something proved here.

use core::cmp::Ordering;

#[cfg(creusot)]
use creusot_std::prelude::*;

// ---------------------------------------------------------------------------
// Key ordering (RFC 8785 §3.2.3: UTF-16 code-unit order)
// ---------------------------------------------------------------------------
//
// UTF-8 byte order is code-point order. UTF-16 code-unit order differs from
// it in exactly one way: a supplementary-plane character (lead surrogate
// D800..DBFF) sorts *before* U+E000..U+FFFF. In UTF-8 the supplementary
// characters have lead bytes F0..F4 and U+E000..U+FFFF have lead bytes EE and
// EF, and no continuation byte is that large. So UTF-16 order is plain
// lexicographic byte order after one permutation of the byte values EE..F4,
// which moves F0..F4 below EE and EF.

/// The sort key of one UTF-8 byte: a permutation of `u8` that moves the
/// supplementary-plane lead bytes `F0..=F4` below `EE` and `EF`.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result@ == order_key(b)))]
pub(crate) fn utf16_order_key(b: u8) -> u8 {
    if b < 0xEE {
        b
    } else if b < 0xF0 {
        b + 5
    } else if b < 0xF5 {
        b - 2
    } else {
        b
    }
}

/// Compare two UTF-8 byte strings in UTF-16 code-unit order.
///
/// Returns `Equal` only for identical byte strings, so distinct keys are
/// never tied and a sort by this comparison has exactly one result.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == Ordering::Equal ==> a@ == b@))]
#[cfg_attr(creusot, ensures(result == Ordering::Less ==> key_less(a@, b@)))]
#[cfg_attr(creusot, ensures(result == Ordering::Greater ==> key_less(b@, a@)))]
pub(crate) fn cmp_utf16(a: &[u8], b: &[u8]) -> Ordering {
    let shorter = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i = 0;
    #[cfg_attr(creusot, variant(shorter@ - i@))]
    #[cfg_attr(creusot, invariant(i@ <= shorter@))]
    #[cfg_attr(creusot, invariant(forall<j> 0 <= j && j < i@ ==> a@[j] == b@[j]))]
    while i < shorter {
        let x = utf16_order_key(a[i]);
        let y = utf16_order_key(b[i]);
        if x < y {
            return Ordering::Less;
        }
        if x > y {
            return Ordering::Greater;
        }
        i += 1;
    }
    // One is a prefix of the other: the shorter sorts first.
    a.len().cmp(&b.len())
}

/// Whether the keys of `members` are strictly increasing in UTF-16 order.
///
/// This is the check that makes member order a proved property instead of a
/// trusted one: the caller sorts with the standard library, then refuses to
/// write unless this returns `true`. Strictly increasing also means no key
/// occurs twice.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result ==> forall<i> 0 < i && i < members@.len()
    ==> key_less((members@[i - 1].0)@, (members@[i].0)@)))]
pub(crate) fn strictly_increasing<V>(members: &[(&[u8], V)]) -> bool {
    let mut i = 1;
    #[cfg_attr(creusot, variant(members@.len() - i@))]
    #[cfg_attr(creusot, invariant(1 <= i@))]
    #[cfg_attr(creusot, invariant(forall<j> 0 < j && j < i@ && j < members@.len()
        ==> key_less((members@[j - 1].0)@, (members@[j].0)@)))]
    while i < members.len() {
        match cmp_utf16(members[i - 1].0, members[i].0) {
            Ordering::Less => {}
            _ => return false,
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------------------
// String escaping (RFC 8785 §3.2.2.2)
// ---------------------------------------------------------------------------

/// The lower-case hexadecimal digit for `d`, which must be below 16.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, requires(d@ < 16))]
#[cfg_attr(creusot, ensures(result == hex_digit(d@)))]
fn hex_digit_byte(d: u8) -> u8 {
    if d < 10 { b'0' + d } else { b'a' + (d - 10) }
}

/// Append the JCS serialisation of one string byte to `out`.
///
/// `"` and `\` get a backslash; U+0008, U+0009, U+000A, U+000C and U+000D
/// use their two-character escapes; every other byte below 0x20 is written
/// as `\u00xx` in lower-case hexadecimal; all other bytes, including every
/// byte of a multi-byte UTF-8 sequence, are copied unchanged.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures((^out)@ == out@.concat(escaped_byte(b))))]
fn write_escaped_byte(b: u8, out: &mut Vec<u8>) {
    if b == b'"' {
        out.push(b'\\');
        out.push(b'"');
    } else if b == b'\\' {
        out.push(b'\\');
        out.push(b'\\');
    } else if b >= 0x20 {
        out.push(b);
    } else if b == 0x08 {
        out.push(b'\\');
        out.push(b'b');
    } else if b == 0x09 {
        out.push(b'\\');
        out.push(b't');
    } else if b == 0x0A {
        out.push(b'\\');
        out.push(b'n');
    } else if b == 0x0C {
        out.push(b'\\');
        out.push(b'f');
    } else if b == 0x0D {
        out.push(b'\\');
        out.push(b'r');
    } else {
        out.push(b'\\');
        out.push(b'u');
        out.push(b'0');
        out.push(b'0');
        if b < 0x10 {
            out.push(b'0');
            out.push(hex_digit_byte(b));
        } else {
            out.push(b'1');
            out.push(hex_digit_byte(b - 0x10));
        }
    }
}

/// Append `s` to `out` as a JCS string literal, quotes included.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures((^out)@ == out@.concat(string_literal(s@))))]
pub(crate) fn write_string_literal(s: &[u8], out: &mut Vec<u8>) {
    #[cfg(creusot)]
    let before = snapshot!(out@);
    out.push(b'"');
    let mut i = 0;
    #[cfg_attr(creusot, variant(s@.len() - i@))]
    #[cfg_attr(creusot, invariant(i@ <= s@.len()))]
    #[cfg_attr(creusot, invariant(
        out@ == before.snoc(0x22u8).concat(escaped_bytes(s@.subsequence(0, i@)))
    ))]
    while i < s.len() {
        #[cfg(creusot)]
        proof_assert!(s@.subsequence(0, i@ + 1) == s@.subsequence(0, i@).snoc(s@[i@]));
        write_escaped_byte(s[i], out);
        i += 1;
    }
    #[cfg(creusot)]
    proof_assert!(s@.subsequence(0, i@) == s@);
    out.push(b'"');
}

// ---------------------------------------------------------------------------
// Pearlite specification (only compiled by Creusot)
// ---------------------------------------------------------------------------

/// Specification of [`utf16_order_key`]: a permutation of the byte values.
#[cfg(creusot)]
#[logic(open)]
pub fn order_key(b: u8) -> Int {
    pearlite! {
        if b@ == 0xEE || b@ == 0xEF {
            b@ + 5
        } else if 0xF0 <= b@ && b@ <= 0xF4 {
            b@ - 2
        } else {
            b@
        }
    }
}

/// `a` is below `b` in lexicographic order of [`order_key`]: they agree on a
/// prefix of length `k`, and then `a` ends first or has the smaller key.
#[cfg(creusot)]
#[logic(open)]
pub fn key_less_at(a: Seq<u8>, b: Seq<u8>, k: Int) -> bool {
    pearlite! {
        0 <= k && k <= a.len() && k <= b.len()
        && (forall<j> 0 <= j && j < k ==> a[j] == b[j])
        && ((k == a.len() && k < b.len())
            || (k < a.len() && k < b.len() && order_key(a[k]) < order_key(b[k])))
    }
}

/// The strict order [`cmp_utf16`] decides.
#[cfg(creusot)]
#[logic(open)]
pub fn key_less(a: Seq<u8>, b: Seq<u8>) -> bool {
    pearlite! { exists<k> key_less_at(a, b, k) }
}

/// [`order_key`] is injective, so equal keys mean equal bytes.
#[cfg(creusot)]
#[logic]
#[ensures(forall<x: u8, y: u8> order_key(x) == order_key(y) ==> x == y)]
pub fn order_key_injective() {}

/// The order is irreflexive: no byte string is below itself.
#[cfg(creusot)]
#[logic]
#[ensures(!key_less(a, a))]
pub fn key_less_irreflexive(a: Seq<u8>) {}

/// The order is asymmetric, so `cmp_utf16` cannot answer both ways.
#[cfg(creusot)]
#[logic]
#[ensures(!(key_less(a, b) && key_less(b, a)))]
pub fn key_less_asymmetric(a: Seq<u8>, b: Seq<u8>) {}

/// The order is transitive.
#[cfg(creusot)]
#[logic]
#[requires(key_less(a, b) && key_less(b, c))]
#[ensures(key_less(a, c))]
pub fn key_less_transitive(a: Seq<u8>, b: Seq<u8>, c: Seq<u8>) {}

/// The order is total on distinct byte strings. With the three lemmas above
/// this makes it a strict total order, so a sequence of distinct keys has
/// exactly one sorted arrangement: the canonical member order is unique.
#[cfg(creusot)]
#[logic]
#[ensures(a == b || key_less(a, b) || key_less(b, a))]
pub fn key_less_total(a: Seq<u8>, b: Seq<u8>) {}

/// Lower-case hexadecimal digit of a value below 16, as its ASCII byte.
/// Written out by cases so the specification needs no machine arithmetic
/// and no uninterpreted function.
#[cfg(creusot)]
#[logic(open)]
pub fn hex_digit(d: Int) -> u8 {
    pearlite! {
        if d == 0 { 0x30u8 } else if d == 1 { 0x31u8 } else if d == 2 { 0x32u8 }
        else if d == 3 { 0x33u8 } else if d == 4 { 0x34u8 } else if d == 5 { 0x35u8 }
        else if d == 6 { 0x36u8 } else if d == 7 { 0x37u8 } else if d == 8 { 0x38u8 }
        else if d == 9 { 0x39u8 } else if d == 10 { 0x61u8 } else if d == 11 { 0x62u8 }
        else if d == 12 { 0x63u8 } else if d == 13 { 0x64u8 } else if d == 14 { 0x65u8 }
        else { 0x66u8 }
    }
}

/// The JCS serialisation of one string byte (RFC 8785 §3.2.2.2).
#[cfg(creusot)]
#[logic(open)]
pub fn escaped_byte(b: u8) -> Seq<u8> {
    pearlite! {
        if b@ == 0x22 {
            Seq::singleton(0x5Cu8).snoc(0x22u8)
        } else if b@ == 0x5C {
            Seq::singleton(0x5Cu8).snoc(0x5Cu8)
        } else if b@ >= 0x20 {
            Seq::singleton(b)
        } else if b@ == 0x08 {
            Seq::singleton(0x5Cu8).snoc(0x62u8)
        } else if b@ == 0x09 {
            Seq::singleton(0x5Cu8).snoc(0x74u8)
        } else if b@ == 0x0A {
            Seq::singleton(0x5Cu8).snoc(0x6Eu8)
        } else if b@ == 0x0C {
            Seq::singleton(0x5Cu8).snoc(0x66u8)
        } else if b@ == 0x0D {
            Seq::singleton(0x5Cu8).snoc(0x72u8)
        } else {
            unicode_escape(b)
        }
    }
}

/// `\u00xx` for a control byte with no two-character escape: the value is
/// below 0x20, so the first hexadecimal digit is `0` or `1`.
#[cfg(creusot)]
#[logic(open)]
pub fn unicode_escape(b: u8) -> Seq<u8> {
    pearlite! {
        Seq::singleton(0x5Cu8).snoc(0x75u8).snoc(0x30u8).snoc(0x30u8)
            .snoc(if b@ < 0x10 { 0x30u8 } else { 0x31u8 })
            .snoc(hex_digit(if b@ < 0x10 { b@ } else { b@ - 0x10 }))
    }
}

/// The escaped bytes of a string body, without the quotes.
#[cfg(creusot)]
#[logic(open)]
pub fn escaped_bytes(s: Seq<u8>) -> Seq<u8> {
    pearlite! { s.flat_map(|b: u8| escaped_byte(b)) }
}

/// A JCS string literal: quote, escaped body, quote.
#[cfg(creusot)]
#[logic(open)]
pub fn string_literal(s: Seq<u8>) -> Seq<u8> {
    pearlite! { Seq::singleton(0x22u8).concat(escaped_bytes(s)).snoc(0x22u8) }
}

/// The literal is a function of the string alone, and no escaped body
/// contains a raw quote that is not preceded by a backslash, a raw control
/// byte, or a lone backslash. Stated here as the two facts the framing of
/// the output relies on.
#[cfg(creusot)]
#[logic]
#[ensures(forall<i> 0 <= i && i < escaped_byte(b).len() ==> escaped_byte(b)[i]@ >= 0x20)]
#[ensures(escaped_byte(b).len() == 1 ==> escaped_byte(b)[0]@ != 0x22 && escaped_byte(b)[0]@ != 0x5C)]
pub fn escaped_byte_is_framed(b: u8) {}

// ---------------------------------------------------------------------------
// Differential tests against the previous implementation
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The definition this module replaces: compare the UTF-16 encodings.
    fn reference_cmp(a: &str, b: &str) -> Ordering {
        a.encode_utf16().cmp(b.encode_utf16())
    }

    /// The definition this module replaces: serde_json's string serialiser.
    fn reference_literal(s: &str) -> Vec<u8> {
        serde_json::to_string(s).unwrap().into_bytes()
    }

    fn literal(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        write_string_literal(s.as_bytes(), &mut out);
        out
    }

    /// Every Unicode scalar value, each as a one-character string, escapes
    /// exactly as serde_json escapes it. Exhaustive over 1,112,064 values.
    #[test]
    fn every_scalar_value_escapes_as_before() {
        let mut checked = 0u32;
        let mut buffer = [0u8; 4];
        for code in 0..=0x10FFFFu32 {
            let Some(ch) = char::from_u32(code) else {
                continue;
            };
            let s: &str = ch.encode_utf8(&mut buffer);
            assert_eq!(literal(s), reference_literal(s), "U+{code:04X}");
            checked += 1;
        }
        assert_eq!(checked, 0x110000 - 0x800);
    }

    /// Escaping is per byte, so a string escapes as its characters do, in
    /// order, inside one pair of quotes.
    #[test]
    fn strings_escape_as_before() {
        for s in [
            "",
            "plain",
            "a\"b\\c\nd",
            "\u{0}\u{1f}\u{20}\u{7f}\u{80}",
            "\u{8}\u{9}\u{a}\u{b}\u{c}\u{d}\u{e}\u{f}\u{10}\u{1b}",
            "\u{20ac}$\u{f}\nA'B\"\\\\\"/",
            "\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
            "</script>\u{2028}\u{2029}",
        ] {
            assert_eq!(literal(s), reference_literal(s), "{s:?}");
        }
        let mut out = b"prefix".to_vec();
        write_string_literal(b"x", &mut out);
        assert_eq!(out, b"prefix\"x\"");
    }

    /// The order key is a permutation of the byte values that keeps every
    /// byte outside `EE..=F4` where it is.
    #[test]
    fn order_key_is_a_permutation() {
        let mut seen = [false; 256];
        for b in 0..=255u8 {
            let key = utf16_order_key(b);
            assert!(!seen[key as usize], "{b:#x} collides");
            seen[key as usize] = true;
            assert_eq!(key == b, !(0xEE..=0xF4).contains(&b), "{b:#x}");
        }
    }

    /// Scalar values at every boundary that matters: UTF-8 length changes,
    /// both sides of the surrogate gap, U+E000..U+FFFF, and the planes.
    const BOUNDARY: &[u32] = &[
        0x0, 0x1, 0x22, 0x5C, 0x7F, 0x80, 0x7FF, 0x800, 0xFFF, 0x1000, 0xCFFF, 0xD000, 0xD7FF,
        0xE000, 0xE001, 0xEFFF, 0xF000, 0xFDD0, 0xFFFD, 0xFFFF, 0x10000, 0x10001, 0x1F600, 0x3FFFF,
        0x40000, 0xFFFFF, 0x100000, 0x10FFFE, 0x10FFFF,
    ];

    /// Every scalar value against every boundary value, as one-character
    /// strings, in both argument orders: 2 x 1,112,064 x 29 comparisons.
    #[test]
    fn every_scalar_value_orders_as_before_against_the_boundaries() {
        let boundary: Vec<String> = BOUNDARY
            .iter()
            .map(|code| char::from_u32(*code).unwrap().to_string())
            .collect();
        let mut buffer = [0u8; 4];
        for code in 0..=0x10FFFFu32 {
            let Some(ch) = char::from_u32(code) else {
                continue;
            };
            let s: &str = ch.encode_utf8(&mut buffer);
            for other in &boundary {
                assert_eq!(
                    cmp_utf16(s.as_bytes(), other.as_bytes()),
                    reference_cmp(s, other),
                    "U+{code:04X} vs {other:?}"
                );
                assert_eq!(
                    cmp_utf16(other.as_bytes(), s.as_bytes()),
                    reference_cmp(other, s),
                    "{other:?} vs U+{code:04X}"
                );
            }
        }
    }

    /// All strings of up to three boundary characters, pairwise: prefixes,
    /// shared prefixes of every length, and differences at each position.
    #[test]
    fn short_boundary_strings_order_as_before() {
        let alphabet: Vec<char> = [
            0x0, 0x7F, 0x80, 0x7FF, 0x800, 0xD7FF, 0xE000, 0xFFFF, 0x10000, 0x10FFFF,
        ]
        .iter()
        .map(|code| char::from_u32(*code).unwrap())
        .collect();
        let mut strings = vec![String::new()];
        for length in 1..=3 {
            let shorter: Vec<String> = strings
                .iter()
                .filter(|s| s.chars().count() == length - 1)
                .cloned()
                .collect();
            for prefix in shorter {
                for ch in &alphabet {
                    let mut next = prefix.clone();
                    next.push(*ch);
                    strings.push(next);
                }
            }
        }
        assert_eq!(strings.len(), 1 + 10 + 100 + 1000);
        for a in &strings {
            for b in &strings {
                assert_eq!(
                    cmp_utf16(a.as_bytes(), b.as_bytes()),
                    reference_cmp(a, b),
                    "{a:?} vs {b:?}"
                );
            }
        }
    }

    /// The order check accepts exactly the strictly increasing sequences:
    /// it refuses a swap, a repeat, and a UTF-8-ordered pair that is out of
    /// UTF-16 order.
    #[test]
    fn strictly_increasing_refuses_disorder_and_repeats() {
        let members = |keys: &[&'static str]| -> Vec<(&'static [u8], ())> {
            keys.iter().map(|key| (key.as_bytes(), ())).collect()
        };
        for sorted in [
            &[][..],
            &["a"],
            &["", "a", "ab", "b"],
            &["a", "\u{10000}", "\u{ffe0}"],
        ] {
            assert!(strictly_increasing(&members(sorted)), "{sorted:?}");
        }
        for unsorted in [
            &["b", "a"][..],
            &["a", "a"],
            &["a", "c", "b"],
            &["ab", "a"],
            // Sorted as UTF-8 bytes, but not as UTF-16 code units.
            &["\u{ffe0}", "\u{10000}"],
        ] {
            assert!(!strictly_increasing(&members(unsorted)), "{unsorted:?}");
        }
    }

    /// `Equal` is returned for identical byte strings and no others.
    #[test]
    fn equal_means_identical() {
        assert_eq!(cmp_utf16(b"", b""), Ordering::Equal);
        assert_eq!(cmp_utf16(b"ab", b"ab"), Ordering::Equal);
        assert_eq!(cmp_utf16(b"a", b"ab"), Ordering::Less);
        assert_eq!(cmp_utf16(b"ab", b"a"), Ordering::Greater);
        // U+10000 (F0 90 80 80) sorts before U+FFFF (EF BF BF) in UTF-16.
        assert_eq!(
            cmp_utf16("\u{10000}".as_bytes(), "\u{ffff}".as_bytes()),
            Ordering::Less
        );
    }
}
