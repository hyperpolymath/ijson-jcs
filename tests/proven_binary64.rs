// SPDX-License-Identifier: MPL-2.0 AND CC-BY-SA-4.0
// Code is MPL-2.0; prose is CC-BY-SA-4.0.
//! Counted evidence for the RFC 8785 binary64 reader (`parse_jcs`): the signed,
//! unsigned and float visitor branches, with a refusal for each input class
//! that must stay refused. Expectations are literal, not recomputed.

use ijson_jcs::{parse_jcs, to_jcs_string};

fn canon(input: &str) -> String {
    to_jcs_string(&parse_jcs(input).expect("accepted")).unwrap()
}

#[test]
fn signed_unsigned_and_float_tokens_follow_binary64() {
    // visit_i64 (negative), visit_u64 (non-negative), visit_f64.
    assert_eq!(canon("-5"), "-5");
    assert_eq!(canon("[-9007199254740993]"), "[-9007199254740992]");
    assert_eq!(canon("7"), "7");
    // Above i64: must take the unsigned branch and round to binary64.
    assert_eq!(canon("18446744073709551615"), "18446744073709552000");
    assert_eq!(canon("9007199254740993"), "9007199254740992");
    assert_eq!(canon("1.5e0"), "1.5");
}

#[test]
fn refusals_stay_refusals() {
    for bad in [
        "{\"a\":1,\"a\":2}",
        "1e999",
        "[1,2",
        "1 2",
        "\"\\ud800\"",
        "\"\u{ffff}\"",
    ] {
        assert!(parse_jcs(bad).is_err(), "must refuse {bad:?}");
    }
}

#[test]
fn every_value_kind_goes_through_the_binary64_visitor() {
    // Strings, null, booleans, nesting and keys, so the binary64 instantiation
    // of every visitor method that serde_json can reach is executed.
    assert_eq!(canon("\"a\\u00e9\""), "\"a\u{e9}\"");
    assert_eq!(canon("null"), "null");
    assert_eq!(canon("[true,false,null,\"x\"]"), "[true,false,null,\"x\"]");
    assert_eq!(
        canon("{\"b\":[1,{\"a\":-0}],\"a\":\"\\n\"}"),
        "{\"a\":\"\\n\",\"b\":[1,{\"a\":0}]}"
    );
}
