// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Controls for the proof gate. A gate that only ever sees goals the verifier
// accepts shows nothing, so the gate runs the verifier twice:
//
//   * without `false-control`: every goal, including the true controls, must
//     be discharged;
//   * with `false-control`: the verifier must refuse, and the refused goals
//     must be the two functions marked FALSE below and nothing else.
//
// NOT RUN: no Creusot result exists for this file yet.

use core::cmp::Ordering;

#[cfg(creusot)]
use creusot_std::prelude::*;

use crate::jcs_core::{cmp_utf16, write_string_literal};
#[cfg(creusot)]
use crate::jcs_core::{escaped_bytes, key_less, string_literal};

/// TRUE control: a consequence of the production contract of `cmp_utf16`.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == Ordering::Less ==> key_less(a@, b@)))]
pub fn true_control_ordering(a: &[u8], b: &[u8]) -> Ordering {
    cmp_utf16(a, b)
}

/// TRUE control: the production contract of `write_string_literal`, restated.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures((^out)@ == out@.concat(string_literal(s@))))]
pub fn true_control_literal(s: &[u8], out: &mut Vec<u8>) {
    write_string_literal(s, out);
}

/// FALSE control: claims the opposite direction of the order. Must be refused.
#[cfg(feature = "false-control")]
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == Ordering::Less ==> key_less(b@, a@)))]
pub fn false_control_ordering(a: &[u8], b: &[u8]) -> Ordering {
    cmp_utf16(a, b)
}

/// FALSE control: claims the literal has no quotes. Must be refused.
#[cfg(feature = "false-control")]
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures((^out)@ == out@.concat(escaped_bytes(s@))))]
pub fn false_control_literal(s: &[u8], out: &mut Vec<u8>) {
    write_string_literal(s, out);
}

/// TRUE control: the production contract of `is_noncharacter`, restated.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == crate::ijson_core::noncharacter(code_point@)))]
pub fn true_control_noncharacter(code_point: u32) -> bool {
    crate::ijson_core::is_noncharacter(code_point)
}

/// FALSE control: claims U+FFFE is the only noncharacter. Must be refused.
#[cfg(feature = "false-control")]
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == (code_point@ == 0xFFFE)))]
pub fn false_control_noncharacter(code_point: u32) -> bool {
    crate::ijson_core::is_noncharacter(code_point)
}

/// TRUE control: the production contract of `matches_canonical`, restated.
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == (input@ == canonical@
    || (allow_final_lf && input@ == canonical@.snoc(0x0Au8)))))]
pub fn true_control_framing(input: &[u8], canonical: &[u8], allow_final_lf: bool) -> bool {
    crate::framing_core::matches_canonical(input, canonical, allow_final_lf)
}

/// FALSE control: claims a final line feed is never accepted. Must be refused.
#[cfg(feature = "false-control")]
#[cfg_attr(creusot, check(terminates))]
#[cfg_attr(creusot, ensures(result == (input@ == canonical@)))]
pub fn false_control_framing(input: &[u8], canonical: &[u8], allow_final_lf: bool) -> bool {
    crate::framing_core::matches_canonical(input, canonical, allow_final_lf)
}
