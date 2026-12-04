//! SPDX-License-Identifier: MPL-2.0
//! Copyright (c) 2026 Hyperpolymath Estate
//!
//! First-party I-JSON predicates: Unicode noncharacters and safe integers.
//
// Like `jcs_core.rs`, this file is compiled by this crate and, from the same
// bytes, by the Creusot harness in `verification/creusot`. It depends on
// nothing but `core`, and every contract is behind `cfg(creusot)`.
//
// STATUS: the contracts have NOT been run through Creusot; the rows are
// `OPEN` in `verification/PROOF-STATUS.adoc`. The behaviour is `TESTED` by
// the exhaustive tests at the end of this file.

// creusot-std 0.15.0 has no contract for `RangeInclusive::contains`, so range
// tests are written as two comparisons.
#![allow(clippy::manual_range_contains)]

#[cfg(creusot)]
use creusot_std::prelude::*;

/// 2^53 − 1: the largest integer magnitude RFC 7493 §2.2 treats as exact.
pub(crate) const SAFE_MAGNITUDE: u64 = 9_007_199_254_740_991;

/// Whether `code_point` is a Unicode noncharacter (RFC 7493 §2.1).
///
/// The noncharacters are U+FDD0..=U+FDEF and the last two code points of
/// each of the 17 planes: U+FFFE, U+FFFF, U+1FFFE, U+1FFFF, ... U+10FFFF.
/// A value above U+10FFFF is not a code point and is not a noncharacter.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == noncharacter(code_point@)))]
pub(crate) fn is_noncharacter(code_point: u32) -> bool {
    if code_point >= 0xFDD0 && code_point <= 0xFDEF {
        return true;
    }
    code_point <= 0x10FFFF && code_point % 0x1_0000 >= 0xFFFE
}

/// Whether a signed integer lies in the I-JSON safe range ±(2^53 − 1).
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == safe_integer(value@)))]
pub(crate) fn is_safe_i64(value: i64) -> bool {
    value >= -(SAFE_MAGNITUDE as i64) && value <= SAFE_MAGNITUDE as i64
}

/// Whether an unsigned integer lies in the I-JSON safe range.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == safe_integer(value@)))]
pub(crate) fn is_safe_u64(value: u64) -> bool {
    value <= SAFE_MAGNITUDE
}

// ---------------------------------------------------------------------------
// Pearlite specification (only compiled by Creusot)
// ---------------------------------------------------------------------------

/// The noncharacters, as a predicate on integers.
#[cfg(creusot)]
#[logic(open)]
pub fn noncharacter(c: Int) -> bool {
    pearlite! {
        (0xFDD0 <= c && c <= 0xFDEF)
        || (0 <= c && c <= 0x10FFFF && c % 0x10000 >= 0xFFFE)
    }
}

/// The same set, enumerated: 32 in the BMP block and two at the end of each
/// plane. Proving this equal to `noncharacter` ties the arithmetic form to
/// the list in the Unicode standard.
#[cfg(creusot)]
#[logic(open)]
pub fn noncharacter_listed(c: Int) -> bool {
    pearlite! {
        (0xFDD0 <= c && c <= 0xFDEF)
        || (exists<plane: Int> 0 <= plane && plane <= 16
            && (c == plane * 0x10000 + 0xFFFE || c == plane * 0x10000 + 0xFFFF))
    }
}

/// The arithmetic and the enumerated definitions agree.
#[cfg(creusot)]
#[logic]
#[ensures(noncharacter(c) == noncharacter_listed(c))]
pub fn noncharacter_matches_the_list(c: Int) {}

/// The I-JSON safe integer range.
#[cfg(creusot)]
#[logic(open)]
pub fn safe_integer(v: Int) -> bool {
    pearlite! { -9007199254740991 <= v && v <= 9007199254740991 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The definition this module replaces, with its bit mask.
    fn reference_noncharacter(code_point: u32) -> bool {
        if (0xFDD0..=0xFDEF).contains(&code_point) {
            return true;
        }
        if code_point == 0xFFFE || code_point == 0xFFFF {
            return true;
        }
        code_point <= 0x10FFFF && (code_point & 0xFFFF) >= 0xFFFE
    }

    /// Every value from 0 to U+10FFFF and well beyond agrees with the old
    /// definition and with the list in the Unicode standard: exactly 66.
    #[test]
    fn noncharacters_are_the_66_listed_ones() {
        let mut listed: Vec<u32> = (0xFDD0..=0xFDEF).collect();
        for plane in 0..=16u32 {
            listed.push(plane * 0x1_0000 + 0xFFFE);
            listed.push(plane * 0x1_0000 + 0xFFFF);
        }
        listed.sort_unstable();
        assert_eq!(listed.len(), 66);
        let mut found = Vec::new();
        for code_point in 0..=0x20_FFFFu32 {
            let got = is_noncharacter(code_point);
            assert_eq!(got, reference_noncharacter(code_point), "{code_point:#X}");
            if got {
                found.push(code_point);
            }
        }
        assert_eq!(found, listed);
        for beyond in [0x11_FFFE, 0x11_FFFF, 0xFFFF_FFFE, u32::MAX] {
            assert!(!is_noncharacter(beyond), "{beyond:#X}");
        }
    }

    /// The safe range ends exactly at ±(2^53 − 1).
    #[test]
    fn safe_integer_boundaries() {
        let max = (1i64 << 53) - 1;
        assert_eq!(SAFE_MAGNITUDE, max as u64);
        for (value, safe) in [
            (0, true),
            (max, true),
            (-max, true),
            (max + 1, false),
            (-max - 1, false),
            (i64::MAX, false),
            (i64::MIN, false),
        ] {
            assert_eq!(is_safe_i64(value), safe, "{value}");
        }
        for (value, safe) in [
            (0, true),
            (max as u64, true),
            (max as u64 + 1, false),
            (u64::MAX, false),
        ] {
            assert_eq!(is_safe_u64(value), safe, "{value}");
        }
    }
}
