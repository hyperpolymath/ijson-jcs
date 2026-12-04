// SPDX-License-Identifier: MPL-2.0
//! Guards docs/test-needs.tsv against claiming coverage that has no file behind it.
//! Statuses: `evidenced` and `partial` need existing evidence paths; `absent`
//! must say `-`. `pending-assessment` and anything else is refused.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every problem found in `tsv`, resolving evidence paths against `base`.
fn problems(tsv: &str, base: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut coordinates = BTreeSet::new();
    let mut lines = tsv.lines();
    if lines.next() != Some("category_id\tcategory\taspect\tstatus\tevidence") {
        out.push("header is not the expected five columns".to_string());
    }
    for (n, line) in lines.enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 5 {
            out.push(format!("row {}: expected 5 columns", n + 2));
            continue;
        }
        if !coordinates.insert((f[0], f[2])) {
            out.push(format!(
                "row {}: duplicate coordinate {}/{}",
                n + 2,
                f[0],
                f[2]
            ));
        }
        match f[3] {
            "absent" if f[4] != "-" => {
                out.push(format!("row {}: absent cell cites evidence", n + 2))
            }
            "absent" => {}
            "evidenced" | "partial" => {
                for path in f[4].split(';') {
                    if path == "-" || !base.join(path).exists() {
                        out.push(format!(
                            "row {}: evidence path {path:?} does not exist",
                            n + 2
                        ));
                    }
                }
            }
            other => out.push(format!("row {}: status {other:?} is not allowed", n + 2)),
        }
    }
    if coordinates.len() != 252 {
        out.push(format!(
            "expected 252 coordinates, found {}",
            coordinates.len()
        ));
    }
    out
}

#[test]
fn the_committed_matrix_claims_only_what_exists() {
    let tsv = fs::read_to_string(root().join("docs/test-needs.tsv")).unwrap();
    assert_eq!(problems(&tsv, &root()), Vec::<String>::new());
}

#[test]
fn the_guard_fires_on_planted_false_claims() {
    let header = "category_id\tcategory\taspect\tstatus\tevidence\n";
    let cases = [
        (
            "1\tUnit\tSecurity\tevidenced\ttests/no_such_file.rs\n",
            "does not exist",
        ),
        (
            "1\tUnit\tSecurity\tpending-assessment\tTEST-NEEDS.adoc\n",
            "not allowed",
        ),
        (
            "1\tUnit\tSecurity\tabsent\ttests/cli.rs\n",
            "absent cell cites evidence",
        ),
        ("1\tUnit\tSecurity\tpartial\t-\n", "does not exist"),
    ];
    for (row, want) in cases {
        let found = problems(&format!("{header}{row}"), &root());
        assert!(
            found.iter().any(|p| p.contains(want)),
            "{row:?} -> {found:?}"
        );
    }
}

#[test]
fn the_guard_is_silent_on_a_true_claim() {
    let row = "category_id\tcategory\taspect\tstatus\tevidence\n1\tUnit\tSecurity\tpartial\ttests/cli.rs\n";
    let found = problems(row, &root());
    // Only the 252-coordinate total is wrong for a one-row document.
    assert_eq!(found, vec!["expected 252 coordinates, found 1".to_string()]);
}
