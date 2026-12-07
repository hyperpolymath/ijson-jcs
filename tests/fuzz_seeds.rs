// SPDX-License-Identifier: MPL-2.0
//! The committed fuzz seeds must do what their names claim: every non-`neg-`
//! seed is accepted by `parse_jcs` (so it exercises the success path) and every
//! `neg-` seed is refused (so it exercises a refusal path). A malformed positive
//! seed would otherwise silently seed nothing.

use ijson_jcs::{parse_jcs, to_jcs_string};
use std::fs;
use std::path::PathBuf;

fn corpus(target: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fuzz/corpus")
        .join(target)
}

#[test]
fn positive_seeds_parse_and_negative_seeds_are_refused() {
    let (mut positive, mut negative) = (0, 0);
    for target in ["parse_jcs", "canon_roundtrip", "cli_input"] {
        for entry in fs::read_dir(corpus(target)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // cli_input also holds JSON Lines and JSON-LD seeds; those are
            // framed differently and are not parse_jcs inputs.
            if name.ends_with(".jsonl") || name.starts_with("jsonld-") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let parsed = parse_jcs(&text);
            if name.starts_with("neg-") {
                assert!(parsed.is_err(), "{target}/{name} must be refused");
                negative += 1;
            } else {
                let value = parsed.unwrap_or_else(|e| panic!("{target}/{name}: {e}"));
                to_jcs_string(&value).unwrap_or_else(|e| panic!("{target}/{name}: {e}"));
                positive += 1;
            }
        }
    }
    // 27 positive and 5 negative seeds in each of the three corpora.
    assert_eq!((positive, negative), (3 * 27, 3 * 5));
}

#[test]
fn rfc8785_section_3_2_4_example_canonicalises_to_the_published_output() {
    let text = fs::read_to_string(corpus("parse_jcs").join("rfc8785-3.2.4-example")).unwrap();
    let want = r#"{"literals":[null,true,false],"numbers":[333333333.3333333,1e+30,4.5,0.002,1e-27],"string":"€$\u000f\nA'B\"\\\\\"/"}"#;
    assert_eq!(to_jcs_string(&parse_jcs(&text).unwrap()).unwrap(), want);
}
