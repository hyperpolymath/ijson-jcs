// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Cargo feature unification: another crate in the dependency graph can enable
// serde_json's `arbitrary_precision` for this crate. serde_json then gives a
// generic visitor a non-integer or out-of-range number as a one-member object
// keyed `$serde_json::private::Number`.
//
// Before the guard in `src/strict.rs`, a build with that feature
// canonicalised `[1.5]` to `[{"$serde_json::private::Number":"1.5"}]` and
// accepted `1e400`. These assertions hold in both configurations, so run them
// twice:
//
//   cargo test --locked --test feature_unification
//   cargo test --locked --test feature_unification \
//       --features serde_json/arbitrary_precision

use ijson_jcs::{
    JsonMode, canonicalize_bytes, canonicalize_jsonld_document, canonicalize_records, classify,
    is_valid_i_json_string, parse_jcs, parse_json, to_jcs_string,
};
use serde_json::Value;

const MAGIC: &str = "$serde_json::private::Number";

/// Whether this build of serde_json has `arbitrary_precision`, decided from
/// serde_json alone (its own `Value` reader folds the magic object to a number).
fn arbitrary_precision() -> bool {
    serde_json::from_str::<Value>(&format!(r#"{{"{MAGIC}":"7"}}"#))
        .is_ok_and(|value| value.is_number())
}

/// Every strict text entry point, reduced to canonical text or a refusal.
fn strict_readers(text: &str) -> Vec<(&'static str, Option<String>)> {
    let utf8 = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    let render = |value: Value| to_jcs_string(&value).unwrap();
    vec![
        (
            "parse_json Strict",
            parse_json(text, JsonMode::Strict).ok().map(render),
        ),
        (
            "parse_json Canonical",
            parse_json(text, JsonMode::Canonical).ok().map(render),
        ),
        ("parse_jcs", parse_jcs(text).ok().map(render)),
        (
            "canonicalize_bytes",
            canonicalize_bytes(text.as_bytes()).ok().map(utf8),
        ),
        (
            "canonicalize_jsonld_document",
            canonicalize_jsonld_document(text.as_bytes()).ok().map(utf8),
        ),
        (
            "canonicalize_records",
            canonicalize_records(format!("{text}\n").as_bytes())
                .ok()
                .map(|bytes| utf8(bytes).trim_end().to_owned()),
        ),
    ]
}

/// A number never comes out as the private marker object, whatever features
/// the dependency graph unified.
#[test]
fn numbers_never_canonicalise_to_the_private_marker_object() {
    for text in [
        "1.5",
        "[1.5]",
        "-0",
        "1.0",
        "0.1e1",
        "1e-400",
        "100000000000000000000.0",
        r#"{"a":[2.5,{"b":-1e-7}]}"#,
    ] {
        for (reader, output) in strict_readers(text) {
            if let Some(output) = output {
                assert!(
                    !output.contains(MAGIC),
                    "{reader} turned the number in {text} into {output}"
                );
            }
        }
    }
}

/// A number outside the binary64 range is refused by every strict reader.
#[test]
fn out_of_range_numbers_are_refused() {
    for text in ["1e400", "-1e400", "[1E999]", r#"{"a":1.8e308}"#] {
        for (reader, output) in strict_readers(text) {
            assert_eq!(output, None, "{reader} accepted {text}");
        }
        assert!(!is_valid_i_json_string(text), "{text}");
        assert!(
            classify(text.as_bytes(), Default::default()).is_err(),
            "{text}"
        );
    }
}

/// With the binary64 model the readers work; with `arbitrary_precision`
/// unified in they refuse everything rather than guess.
#[test]
fn strict_readers_work_or_fail_closed() {
    let cases = [
        ("[1.5]", "[1.5]"),
        ("1", "1"),
        (r#"{"b":1,"a":2.50}"#, r#"{"a":2.5,"b":1}"#),
        // A real object whose key is the marker is ordinary I-JSON.
        (
            r#"{"$serde_json::private::Number":"7"}"#,
            r#"{"$serde_json::private::Number":"7"}"#,
        ),
    ];
    for (text, canonical) in cases {
        for (reader, output) in strict_readers(text) {
            if arbitrary_precision() {
                assert_eq!(output, None, "{reader} must fail closed on {text}");
            } else {
                assert_eq!(output.as_deref(), Some(canonical), "{reader}: {text}");
            }
        }
    }
    if arbitrary_precision() {
        let error = parse_jcs("1").unwrap_err().to_string();
        assert!(error.contains("arbitrary_precision"), "{error}");
    }
}
