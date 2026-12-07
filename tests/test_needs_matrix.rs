// SPDX-License-Identifier: MPL-2.0
//! Guards docs/test-needs.tsv against claiming coverage that has no file behind it.
//!
//! Statuses: `evidenced` and `partial` need evidence paths that are relative
//! files inside the repository; `absent` must say `-`; `n/a` must give a
//! non-empty `rationale: ...` and cites no path. `pending-assessment` and
//! anything else is refused. Coordinates must be exactly the 18 x 14 product
//! of the taxonomy's categories and aspects, each once.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

const CATEGORIES: [(&str, &str); 18] = [
    ("1", "Unit"),
    ("2", "Point-to-point"),
    ("3", "End-to-end"),
    ("4", "Build"),
    ("5", "Execution/runtime"),
    ("6", "Reflexive"),
    ("7", "Lifecycle"),
    ("8", "Smoke"),
    ("9", "Property/generative"),
    ("10", "Mutation"),
    ("11", "Fuzz"),
    ("12", "Contract/invariant"),
    ("13", "Regression"),
    ("14", "Chaos/resilience"),
    ("15", "Compatibility"),
    ("16", "Proof regression"),
    ("17", "Type-safe"),
    ("18", "Coupling/drift-freedom"),
];

const ASPECTS: [&str; 14] = [
    "Dependability",
    "Security",
    "Usability",
    "Interoperability",
    "Safety",
    "Performance",
    "Functionality",
    "Versability",
    "Accessibility",
    "Maintainability",
    "Privacy",
    "Observability",
    "Reproducibility",
    "Portability",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Why `path` is not an acceptable evidence path under `base`, if it is not.
fn bad_evidence_path(path: &str, base: &Path) -> Option<&'static str> {
    let p = Path::new(path);
    if path.is_empty() || path == "-" {
        Some("is empty")
    } else if path.starts_with('/')
        || path.contains(['\\', ':'])
        || p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        // Evidence paths are written with `/` and are repository-relative on
        // every platform, so a leading `/`, a drive letter or a backslash is
        // refused even where the host would not call it absolute.
        Some("is absolute or leaves the repository")
    } else if !base.join(p).is_file() {
        Some("is not an existing file")
    } else {
        None
    }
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
        let row = n + 2;
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 5 {
            out.push(format!("row {row}: expected 5 columns"));
            continue;
        }
        if !CATEGORIES.contains(&(f[0], f[1])) {
            out.push(format!(
                "row {row}: category {}/{} is not in the taxonomy",
                f[0], f[1]
            ));
        }
        if !ASPECTS.contains(&f[2]) {
            out.push(format!(
                "row {row}: aspect {:?} is not in the taxonomy",
                f[2]
            ));
        }
        if !coordinates.insert((f[0], f[2])) {
            out.push(format!("row {row}: duplicate coordinate {}/{}", f[0], f[2]));
        }
        match f[3] {
            "absent" if f[4] != "-" => out.push(format!("row {row}: absent cell cites evidence")),
            "absent" => {}
            "evidenced" | "partial" => {
                for path in f[4].split(';') {
                    if let Some(why) = bad_evidence_path(path, base) {
                        out.push(format!("row {row}: evidence path {path:?} {why}"));
                    }
                }
            }
            "n/a" => match f[4].strip_prefix("rationale: ") {
                Some(text) if !text.trim().is_empty() => {}
                _ => out.push(format!(
                    "row {row}: n/a needs a non-empty `rationale: ` text"
                )),
            },
            other => out.push(format!("row {row}: status {other:?} is not allowed")),
        }
    }
    for (id, _) in CATEGORIES {
        for aspect in ASPECTS {
            if !coordinates.contains(&(id, aspect)) {
                out.push(format!("missing coordinate {id}/{aspect}"));
            }
        }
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
            "is not an existing file",
        ),
        (
            "1\tUnit\tSecurity\tpending-assessment\tTEST-NEEDS.adoc\n",
            "not allowed",
        ),
        (
            "1\tUnit\tSecurity\tabsent\ttests/cli.rs\n",
            "absent cell cites evidence",
        ),
        ("1\tUnit\tSecurity\tpartial\t-\n", "is empty"),
        ("1\tUnit\tSecurity\tpartial\t\n", "is empty"),
        (
            "1\tUnit\tSecurity\tpartial\ttests\n",
            "is not an existing file",
        ),
        ("1\tUnit\tSecurity\tpartial\t.\n", "is not an existing file"),
        (
            "1\tUnit\tSecurity\tpartial\t/etc/passwd\n",
            "absolute or leaves",
        ),
        (
            "1\tUnit\tSecurity\tpartial\t../outside\n",
            "absolute or leaves",
        ),
        (
            "1\tUnit\tSecurity\tpartial\tC:\\Windows\\win.ini\n",
            "absolute or leaves",
        ),
        (
            "1\tUnit\tSecurity\tpartial\ttests\\cli.rs\n",
            "absolute or leaves",
        ),
        ("1\tUnit\tSecurity\tn/a\t-\n", "n/a needs"),
        ("1\tUnit\tSecurity\tn/a\trationale:  \n", "n/a needs"),
        ("1\tUnit\tSecurty\tabsent\t-\n", "aspect \"Securty\" is not"),
        ("1\tUnitt\tSecurity\tabsent\t-\n", "is not in the taxonomy"),
        (
            "1\tUnit\tSecurity\tabsent\t-\n",
            "missing coordinate 1/Usability",
        ),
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
fn the_guard_is_silent_on_true_claims() {
    let header = "category_id\tcategory\taspect\tstatus\tevidence\n";
    for row in [
        "1\tUnit\tSecurity\tpartial\ttests/cli.rs\n",
        "1\tUnit\tSecurity\tn/a\trationale: no parser exists at this level\n",
        "1\tUnit\tSecurity\tabsent\t-\n",
    ] {
        let found = problems(&format!("{header}{row}"), &root());
        // A single row can only be wrong about the other 251 coordinates.
        assert!(
            found.iter().all(|p| p.starts_with("missing coordinate")),
            "{row:?} -> {found:?}"
        );
        assert_eq!(found.len(), 251);
    }
}
