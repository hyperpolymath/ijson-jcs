// SPDX-License-Identifier: MPL-2.0
//! Differential test against an independent JCS implementation's published data
//! (cyberphone/json-canonicalization, Apache-2.0; see the vendor directory's
//! PROVENANCE.adoc). Outputs are compared byte for byte. A disagreement is a
//! finding about this implementation, never a reason to edit a vendored file:
//! the SHA256SUMS test below fails if one is edited.

mod support;

use ijson_jcs::{Value, parse_jcs, to_jcs};
use std::fs;
use std::path::PathBuf;

fn vendor() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vendor/cyberphone-json-canonicalization")
}

/// Index of the first differing byte, or the shorter length when one is a prefix.
fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    if a == b {
        return None;
    }
    Some(a.iter().zip(b).take_while(|(x, y)| x == y).count())
}

#[test]
fn vendored_files_match_their_recorded_checksums() {
    let sums = fs::read_to_string(vendor().join("SHA256SUMS")).unwrap();
    let mut count = 0;
    for line in sums.lines() {
        let (want, name) = line.split_once("  ").expect("sha256sum format");
        let bytes = fs::read(vendor().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(support::sha256::hex(&bytes), want, "{name} was modified");
        count += 1;
    }
    assert_eq!(
        count,
        2 + 12,
        "expected licence, es6 sample and 12 JSON files"
    );
}

#[test]
fn comparison_fires_on_a_planted_difference_and_is_silent_on_equal_bytes() {
    let good = b"{\"a\":1}";
    assert_eq!(first_difference(good, good), None);
    assert_eq!(first_difference(good, b"{\"a\":2}"), Some(5));
    assert_eq!(first_difference(good, b"{\"a\":1}\n"), Some(7));
}

#[test]
fn published_input_output_pairs_are_byte_identical() {
    let mut findings = Vec::new();
    for name in [
        "arrays",
        "french",
        "structures",
        "unicode",
        "values",
        "weird",
    ] {
        let input = fs::read_to_string(vendor().join(format!("input/{name}.json"))).unwrap();
        let expected = fs::read(vendor().join(format!("output/{name}.json"))).unwrap();
        match parse_jcs(&input).map(|v| to_jcs(&v)) {
            Ok(Ok(actual)) => {
                if let Some(at) = first_difference(&actual, &expected) {
                    findings.push(format!(
                        "{name}: first byte difference at {at}\n  ours:     {}\n  expected: {}",
                        String::from_utf8_lossy(&actual),
                        String::from_utf8_lossy(&expected)
                    ));
                }
            }
            other => findings.push(format!("{name}: refused: {other:?}")),
        }
    }
    assert!(
        findings.is_empty(),
        "disagreements:\n{}",
        findings.join("\n")
    );
}

#[test]
fn es6_number_serialisation_sample_is_byte_identical() {
    let text = fs::read_to_string(vendor().join("es6-numbers-head-5000.txt")).unwrap();
    let (mut checked, mut findings) = (0usize, Vec::new());
    for (line_no, line) in text.lines().enumerate() {
        let (hex, expected) = line.split_once(',').expect("hex,expected");
        let bits = u64::from_str_radix(hex, 16).unwrap();
        let number = serde_json::Number::from_f64(f64::from_bits(bits));
        let Some(number) = number else {
            findings.push(format!("line {}: {hex} is not finite", line_no + 1));
            continue;
        };
        let actual = to_jcs(&Value::Number(number)).unwrap();
        if actual != expected.as_bytes() {
            findings.push(format!(
                "line {}: {hex}: ours {} expected {expected}",
                line_no + 1,
                String::from_utf8_lossy(&actual)
            ));
        }
        checked += 1;
    }
    assert_eq!(checked + findings.len(), 5000);
    assert!(
        findings.is_empty(),
        "disagreements:\n{}",
        findings.join("\n")
    );
}
