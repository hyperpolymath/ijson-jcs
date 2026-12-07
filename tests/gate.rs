// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// `ijson-jcs gate` against the contract in JSON-POLICY section 3. The first 31
// cases are the standards repository's scripts/tests/check-ijson-jcs-test.sh,
// ported one for one; the rest are the cases its interim batching patch added
// plus the fail-closed cases an in-process gate has.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    code: i32,
    out: String,
}

/// A scratch directory that removes itself, so a run leaves nothing behind.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fresh scratch tree `t` inside a unique directory; returns the directory.
fn fresh(tag: &str) -> Scratch {
    let dir = support::scratch(tag);
    fs::create_dir_all(dir.join("t")).unwrap();
    Scratch(dir)
}

/// Run `ijson-jcs gate FLAGS... t` in `dir`.
fn gate(dir: &Path, flags: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(dir)
        .env_remove("GITHUB_ACTIONS")
        .arg("gate")
        .args(flags)
        .arg("t")
        .output()
        .expect("spawn ijson-jcs");
    Run {
        code: out.status.code().unwrap_or(-1),
        out: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

fn put(dir: &Path, name: &str, bytes: &[u8]) {
    let path = dir.join("t").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// Assert the exit code and that the output contains each fixed string.
fn expect(run: &Run, code: i32, contains: &[&str]) {
    assert_eq!(run.code, code, "output:\n{}", run.out);
    for needle in contains {
        assert!(
            run.out.contains(needle),
            "missing {needle:?} in:\n{}",
            run.out
        );
    }
}

#[test]
fn json_canonical_passes_enforce_and_is_counted() {
    let d = fresh("gate-json-ok");
    put(&d, "a.json", b"{\"a\":1,\"b\":[true,null]}\n");
    expect(
        &gate(&d, &["--enforce"]),
        0,
        &["1 canonical, 0 not canonical, 0 invalid"],
    );
}

#[test]
fn json_unsorted_is_reported_then_fails_enforce() {
    let d = fresh("gate-json-unsorted");
    put(&d, "a.json", b"{\"b\":1,\"a\":2}\n");
    expect(&gate(&d, &[]), 0, &["NOT CANONICAL t/a.json"]);
    expect(&gate(&d, &["--enforce"]), 1, &["NOT CANONICAL t/a.json"]);
}

#[test]
fn json_pretty_printed_fails_enforce() {
    let d = fresh("gate-json-pretty");
    put(&d, "a.json", b"{\n  \"a\": 1\n}\n");
    expect(&gate(&d, &["--enforce"]), 1, &[]);
}

#[test]
fn json_without_final_newline_fails_enforce() {
    let d = fresh("gate-json-nolf");
    put(&d, "a.json", b"{\"a\":1}");
    expect(&gate(&d, &["--enforce"]), 1, &["NOT CANONICAL t/a.json"]);
}

#[test]
fn json_with_two_final_newlines_fails_enforce() {
    let d = fresh("gate-json-twolf");
    put(&d, "a.json", b"{\"a\":1}\n\n");
    expect(&gate(&d, &["--enforce"]), 1, &[]);
}

#[test]
fn json_duplicate_key_is_invalid_not_merely_noncanonical() {
    let d = fresh("gate-json-dup");
    put(&d, "a.json", b"{\"a\":1,\"a\":2}\n");
    expect(&gate(&d, &["--enforce"]), 1, &["INVALID t/a.json"]);
}

#[test]
fn json_truncated_is_invalid_and_report_only_exits_zero() {
    let d = fresh("gate-json-trunc");
    put(&d, "a.json", b"{\"a\":");
    expect(&gate(&d, &[]), 0, &["INVALID t/a.json"]);
}

#[test]
fn jsonl_canonical_passes_enforce() {
    let d = fresh("gate-jsonl-ok");
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"b\":[1,2]}\n");
    expect(&gate(&d, &["--enforce"]), 0, &["1 canonical"]);
}

#[test]
fn jsonl_noncanonical_second_line_fails_enforce() {
    let d = fresh("gate-jsonl-second");
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"z\":1,\"b\":2}\n");
    expect(&gate(&d, &["--enforce"]), 1, &["NOT CANONICAL t/a.jsonl"]);
}

#[test]
fn jsonl_whitespace_and_missing_final_newline_fail_enforce() {
    let d = fresh("gate-jsonl-ws");
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"b\": 2}\n");
    expect(&gate(&d, &["--enforce"]), 1, &[]);
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"b\":2}");
    expect(&gate(&d, &["--enforce"]), 1, &[]);
}

#[test]
fn jsonl_blank_line_and_unparseable_line_are_invalid() {
    let d = fresh("gate-jsonl-invalid");
    put(&d, "a.jsonl", b"{\"a\":1}\n\n{\"b\":2}\n");
    expect(&gate(&d, &["--enforce"]), 1, &["INVALID t/a.jsonl"]);
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"b\":\n");
    expect(&gate(&d, &["--enforce"]), 1, &["INVALID t/a.jsonl"]);
}

#[test]
fn jsonc_carve_outs_are_skipped_and_counted() {
    let d = fresh("gate-jsonc");
    put(
        &d,
        ".devcontainer/devcontainer.json",
        b"// SPDX\n{ \"name\": \"x\" }\n",
    );
    put(
        &d,
        ".vscode/settings.json",
        b"// c\n{ \"b\": 1, \"a\": 2 }\n",
    );
    expect(
        &gate(&d, &["--enforce"]),
        0,
        &["2 JSONC carve-out(s) skipped"],
    );
}

#[test]
fn nested_noncanonical_fails_and_pruned_trees_are_not_scanned() {
    let d = fresh("gate-nested");
    put(&d, "sub/deeper/x.json", b"{\"b\":1,\"a\":2}\n");
    expect(&gate(&d, &["--enforce"]), 1, &[]);
    let d = fresh("gate-pruned");
    for dir in ["node_modules/p", ".git", "target", "_build"] {
        put(&d, &format!("{dir}/x.json"), b"{\"b\":1,\"a\":2}\n");
    }
    expect(&gate(&d, &["--enforce"]), 0, &["0 file(s) checked"]);
}

#[test]
fn empty_tree_passes_enforce() {
    let d = fresh("gate-empty-tree");
    expect(&gate(&d, &["--enforce"]), 0, &["0 file(s) checked"]);
}

#[test]
fn a_missing_path_exits_two() {
    let d = fresh("gate-missing");
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(&d)
        .args(["gate", "--enforce", "does-not-exist"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("scan path does not exist"));
    assert!(out.stdout.is_empty(), "no partial report on exit 2");
}

// ---- the cases the interim batching patch added ----

#[test]
fn an_empty_jsonl_passes_enforce() {
    let d = fresh("gate-empty-jsonl");
    put(&d, "a.jsonl", b"");
    expect(
        &gate(&d, &["--enforce"]),
        0,
        &["1 canonical, 0 not canonical, 0 invalid"],
    );
}

#[test]
fn a_bad_record_in_the_middle_classes_the_file_invalid_once() {
    let d = fresh("gate-mid");
    put(
        &d,
        "a.jsonl",
        b"{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n{\"b\":\n{\"d\":4}\n{\"e\":5}\n",
    );
    expect(
        &gate(&d, &["--enforce"]),
        1,
        &[
            "INVALID t/a.jsonl",
            "0 canonical, 0 not canonical, 1 invalid",
        ],
    );
}

#[test]
fn invalid_outranks_not_canonical_wherever_the_records_sit() {
    let d = fresh("gate-outrank");
    put(
        &d,
        "a.jsonl",
        b"{\"a\":1}\n{\"z\":1,\"b\":2}\n{\"c\":3}\n\n{\"e\":5}\n",
    );
    expect(&gate(&d, &["--enforce"]), 1, &["INVALID t/a.jsonl"]);
}

#[test]
fn a_record_holding_a_nul_byte_is_invalid() {
    let d = fresh("gate-nul");
    put(&d, "a.jsonl", b"{\"a\":1}\n{\"b\":2}\0\n");
    expect(&gate(&d, &["--enforce"]), 1, &["INVALID t/a.jsonl"]);
}

#[test]
fn a_large_canonical_jsonl_passes() {
    let d = fresh("gate-300");
    let body: String = (1..=300).map(|i| format!("{{\"n\":{i}}}\n")).collect();
    put(&d, "a.jsonl", body.as_bytes());
    expect(&gate(&d, &["--enforce"]), 0, &[]);
}

// ---- fail closed ----

#[test]
fn an_oversized_file_is_invalid_not_skipped() {
    let d = fresh("gate-limit");
    put(&d, "a.json", b"{\"a\":1}\n");
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(&d)
        .args(["gate", "--enforce", "--max-bytes", "3", "t"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("INVALID t/a.json"));
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed_and_a_dangling_scan_path_exits_two() {
    use std::os::unix::fs::symlink;
    let d = fresh("gate-symlink");
    put(&d, "real/bad.json", b"{\"b\":1,\"a\":2}\n");
    symlink("real", d.join("t").join("link")).unwrap();
    symlink("real/bad.json", d.join("t").join("alias.json")).unwrap();
    // Only the real file is seen, once.
    expect(&gate(&d, &[]), 0, &["1 file(s) checked"]);
    symlink("nowhere", d.join("dangling")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(&d)
        .args(["gate", "dangling"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn an_unlistable_directory_exits_two_with_no_partial_report() {
    use std::os::unix::fs::PermissionsExt;
    let d = fresh("gate-unlistable");
    put(&d, "ok.json", b"{\"a\":1}\n");
    put(&d, "locked/x.json", b"{\"a\":1}\n");
    let locked = d.join("t").join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Probe the directory independently of the gate: root can list a mode-000
    // directory, an ordinary user cannot. An unlistable one must exit 2 with
    // no report; only a listable one may be scanned and pass.
    let listable = fs::read_dir(&locked).is_ok();
    let run = gate(&d, &["--enforce"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if listable {
        assert_eq!(run.code, 0, "{}", run.out);
    } else {
        assert_eq!(run.code, 2, "{}", run.out);
        assert!(!run.out.contains("file(s) checked"), "{}", run.out);
    }
}

#[test]
fn usage_errors_exit_two() {
    let bin = env!("CARGO_BIN_EXE_ijson-jcs");
    let enforce_elsewhere = Command::new(bin)
        .args(["check", "--enforce", "x"])
        .output()
        .unwrap();
    assert_eq!(enforce_elsewhere.status.code(), Some(2));
    let profile = Command::new(bin)
        .args(["gate", "--profile", "library"])
        .output()
        .unwrap();
    assert_eq!(profile.status.code(), Some(2));
}

#[test]
fn github_actions_prints_the_notice_line() {
    let d = fresh("gate-notice");
    put(&d, "a.json", b"{\"b\":1,\"a\":2}\n");
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(&d)
        .env("GITHUB_ACTIONS", "true")
        .args(["gate", "t"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("::notice title=ijson-jcs (report-only)::ijson-jcs: 1 file(s) checked"));
}

#[test]
fn a_gate_with_no_path_scans_the_current_directory() {
    let d = fresh("gate-nopath");
    put(&d, "a.json", b"{\"b\":1,\"a\":2}\n");
    let out = Command::new(env!("CARGO_BIN_EXE_ijson-jcs"))
        .current_dir(d.join("t"))
        .arg("gate")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("NOT CANONICAL a.json"));
}

// The name rules and the verdict rules through the public API, so the counted
// coverage run exercises every line of src/gate_core.rs.
#[test]
fn the_public_rules_match_the_policy() {
    use ijson_jcs::{Kind, Tally, Verdict, exit_code, is_jsonc_carve_out, is_pruned_name, kind_of};
    let all = [Verdict::Canonical, Verdict::NotCanonical, Verdict::Invalid];
    for a in all {
        for b in all {
            let w = a.worse(b);
            assert!(w.rank() >= a.rank() && w.rank() >= b.rank());
            assert!(w == a || w == b);
            assert_eq!(w, b.worse(a));
        }
    }
    let mut tally = Tally::default();
    assert_eq!(exit_code(true, &tally), 0);
    tally.add(Verdict::Canonical);
    tally.add(Verdict::NotCanonical);
    tally.add(Verdict::Invalid);
    tally.skip();
    assert_eq!(
        (
            tally.total,
            tally.canonical,
            tally.noncanonical,
            tally.invalid,
            tally.skipped
        ),
        (3, 1, 1, 1, 1)
    );
    assert_eq!((exit_code(true, &tally), exit_code(false, &tally)), (1, 0));
    for name in [
        "devcontainer.json",
        "a/devcontainer.json",
        ".vscode/s.json",
        "a/.vscode/x/y.json",
    ] {
        assert!(is_jsonc_carve_out(name.as_bytes()), "{name}");
    }
    for name in [
        "xdevcontainer.json",
        "a.jsonl",
        ".vscode/s.txt",
        "vscode/s.json",
        ".vscode/",
    ] {
        assert!(!is_jsonc_carve_out(name.as_bytes()), "{name}");
    }
    assert_eq!(kind_of(b"a.json"), Some(Kind::Json));
    assert_eq!(kind_of(b"a.jsonl"), Some(Kind::JsonLines));
    assert_eq!(kind_of(b"a.txt"), None);
    assert!(is_pruned_name(b".git") && !is_pruned_name(b".github"));
}

#[cfg(unix)]
#[test]
fn control_bytes_and_backslashes_in_reported_names_are_escaped() {
    // A line feed in a name could start a line with `::` and forge a workflow
    // command in a CI log; a literal backslash is escaped so the form is
    // unambiguous.
    let d = fresh("gate-escape");
    put(&d, "a\n::error::forged\\b\x7f.json", b"{\"b\":1,\"a\":2}\n");
    put(&d, "plain.json", b"{\"b\":1,\"a\":2}\n");
    let run = gate(&d, &[]);
    assert_eq!(run.code, 0, "{}", run.out);
    assert!(
        run.out
            .contains("NOT CANONICAL t/a\\x0A::error::forged\\x5Cb\\x7F.json"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("NOT CANONICAL t/plain.json"),
        "{}",
        run.out
    );
    assert!(
        run.out.lines().all(|line| !line.starts_with("::")),
        "no output line may start a workflow command:\n{}",
        run.out
    );
}
