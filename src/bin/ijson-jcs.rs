// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// I-JSON/JCS file operations. No shell, network, or implicit format migration.

#![forbid(unsafe_code)]

use ijson_jcs::{
    CanonicalProfile, IJsonError, JsonMode, canonicalize_jsonld_document, canonicalize_records,
    classify, classify_records, parse_json_bytes, to_jcs,
};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

const EXIT_OK: u8 = 0;
const EXIT_NOT_CANONICAL: u8 = 1;
const EXIT_INVALID: u8 = 2;
const DEFAULT_MAX_BYTES: u64 = 64 * 1024 * 1024;

const USAGE: &str = "\
ijson-jcs - I-JSON (RFC 7493) parsing and JCS (RFC 8785) canonicalisation

USAGE:
    ijson-jcs check FILE...    Report whether each FILE is canonical
    ijson-jcs fix FILE...      Atomically replace valid regular files
    ijson-jcs canon            Canonicalise stdin to stdout
    ijson-jcs check-jsonl FILE...  Report whether each JSON Lines FILE is canonical
    ijson-jcs fix-jsonl FILE...    Rewrite each JSON Lines FILE, one record per line
    ijson-jcs gate [--enforce] [PATH...]  Scan PATH (default .) for non-canonical JSON/JSON Lines
    ijson-jcs jsonld           Canonicalise a JSON-LD document on stdin
    ijson-jcs --help           Show this help
    ijson-jcs --version        Show the version

OPTIONS (before --):
    --max-bytes N              Input limit per file / stdin (default 67108864)
    --profile P                check only: tolerant, library or estate-file
    --                        Treat all remaining arguments as file names

PROFILES (check only):
    tolerant      canonical bytes, optionally followed by one newline (default)
    library       canonical bytes exactly, no trailing newline (what you hash)
    estate-file   canonical bytes and exactly one final newline (JSON-POLICY J-1)

Input is parsed strictly as I-JSON: duplicate object keys, lone surrogates,
noncharacters, invalid UTF-8, numbers outside the IEEE-754 double range and
integers outside +/-(2^53-1) are rejected.

check accepts the JCS form optionally followed by ONE newline (\\n), so it is
not the whole estate on-disk rule: pass --profile estate-file when the policy's
exactly-one-final-LF requirement is what you mean to enforce.
fix writes exactly one final newline; canon writes none.
check-jsonl and fix-jsonl apply the same rule to one record per line: no blank
lines, one record per line, exactly one final newline. jsonld canonicalises a
JSON-LD *document* only: contexts are never fetched, expanded or compacted, and
this is not RDF dataset canonicalisation.
fix refuses symlinks, hard-linked files (Unix) and read-only files. An integer
beyond +/-(2^53-1) is rounded to the nearest double, so fix can change its digits.

EXIT STATUS:
    0  all inputs valid and canonical (check), or all fixed (fix, canon, jsonld)
    1  check: some input valid but not canonical (and none invalid)
    2  invalid/unreadable input, resource limit, write failure, or usage error

gate has its own statuses: 0 report-only (whatever it finds) or no findings;
1 --enforce with at least one non-canonical or invalid file; 2 it could not
look (missing path, unlistable directory, usage or output failure, internal
failure). A missing path or unlistable directory prints no report; an output
failure can come after part of one. Control bytes and backslashes in a reported
path are shown as \\xNN.
";

/// Write one diagnostic line to stderr without panicking.
///
/// `eprintln!` panics when stderr cannot be written (a full device, a closed
/// pipe), which turned the documented exit 2 into a panic and exit 101. The
/// diagnostic is best-effort; the exit status is the verdict.
fn diagnostic(message: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

/// Render a parse/validation failure the way this CLI has always printed it.
fn describe(error: &IJsonError) -> String {
    match error
        .as_validation_error()
        .map(|validation| validation.path())
    {
        Some(path) if !path.is_empty() => format!("{error} (at {path})"),
        _ => error.to_string(),
    }
}

/// Parse strictly and render JCS bytes, including the legacy error path.
fn canonical_form(input: &[u8]) -> Result<Vec<u8>, String> {
    let value = parse_json_bytes(input, JsonMode::Canonical).map_err(|e| describe(&e))?;
    to_jcs(&value).map_err(|e| e.to_string())
}

/// Canonicalise a JSON-LD document, keeping the CLI's error wording.
fn jsonld_form(input: &[u8]) -> Result<Vec<u8>, String> {
    canonicalize_jsonld_document(input).map_err(|e| describe(&e))
}

/// Read at most one byte beyond the limit, including from an unbounded pipe.
fn read_bounded(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other(format!(
            "input exceeds --max-bytes {limit}"
        )));
    }
    Ok(bytes)
}

/// Non-regular files (e.g. FIFOs) must not make a file check hang indefinitely.
fn read_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    read_bounded(File::open(path)?, limit)
}

/// Remove an uncommitted temporary file on every ordinary failure path.
struct PendingFile(PathBuf);

impl Drop for PendingFile {
    fn drop(&mut self) {
        // After a successful rename this path no longer exists. Cleanup is
        // best-effort: it must not hide the primary write/rename error.
        let _ = fs::remove_file(&self.0);
    }
}

/// Replace in the same directory only after a complete, synced write.
///
/// This is atomic replacement, not a lock against concurrent/malicious writers.
/// Ownership, ACLs and extended attributes are not copied; permission bits are.
fn atomic_replace(path: &Path, bytes: &[u8], permissions: fs::Permissions) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    for _ in 0..128 {
        let temp = parent.join(format!(
            ".ijson-jcs.{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&temp) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let pending = PendingFile(temp);
        file.write_all(bytes)?;
        file.set_permissions(permissions)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending.0, path)?;
        return Ok(());
    }
    Err(io::Error::other("could not create a unique temporary file"))
}

/// Check the mutation preconditions before opening or replacing the target.
fn fix_permissions(path: &Path) -> io::Result<fs::Permissions> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::other(
            "fix requires a regular file, not a symlink or device",
        ));
    }
    if metadata.permissions().readonly() {
        return Err(io::Error::other("fix refuses a read-only file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.nlink() != 1 {
            return Err(io::Error::other("fix refuses a hard-linked file"));
        }
    }
    Ok(metadata.permissions())
}

/// Raise the exit code to the worst verdict seen so far.
fn record_verdict(verdict: &str, code: &mut u8) {
    if verdict == "NOT CANONICAL" {
        *code = (*code).max(EXIT_NOT_CANONICAL);
    }
}

/// Process single-document files independently; one bad file does not stop the rest.
fn files_command(
    files: &[PathBuf],
    fix: bool,
    limit: u64,
    profile: CanonicalProfile,
    out: &mut impl Write,
) -> io::Result<u8> {
    let mut code = EXIT_OK;
    for path in files {
        let result = (|| -> Result<&str, String> {
            let permissions = if fix {
                Some(fix_permissions(path).map_err(|e| e.to_string())?)
            } else {
                None
            };
            let bytes = read_file(path, limit).map_err(|e| format!("cannot read: {e}"))?;
            if !fix {
                let verdict = classify(&bytes, profile).map_err(|e| describe(&e))?;
                return Ok(if verdict.is_canonical() {
                    "OK"
                } else {
                    "NOT CANONICAL"
                });
            }
            let mut wanted = canonical_form(&bytes)?;
            wanted.push(b'\n');
            if wanted == bytes {
                return Ok("OK");
            }
            if let Some(permissions) = permissions {
                atomic_replace(path, &wanted, permissions)
                    .map_err(|e| format!("cannot replace: {e}"))?;
            }
            Ok("FIXED")
        })();
        match result {
            Ok(verdict) => {
                writeln!(out, "{verdict} {}", path.display())?;
                record_verdict(verdict, &mut code);
            }
            Err(reason) => {
                writeln!(out, "INVALID {}: {reason}", path.display())?;
                code = EXIT_INVALID;
            }
        }
    }
    Ok(code)
}

/// Process JSON Lines files independently, one record per line.
fn records_command(
    files: &[PathBuf],
    fix: bool,
    limit: u64,
    out: &mut impl Write,
) -> io::Result<u8> {
    let mut code = EXIT_OK;
    for path in files {
        let result = (|| -> Result<&str, String> {
            let permissions = if fix {
                Some(fix_permissions(path).map_err(|e| e.to_string())?)
            } else {
                None
            };
            let bytes = read_file(path, limit).map_err(|e| format!("cannot read: {e}"))?;
            if !fix {
                let verdict = classify_records(&bytes).map_err(|e| e.to_string())?;
                return Ok(if verdict.is_canonical() {
                    "OK"
                } else {
                    "NOT CANONICAL"
                });
            }
            let wanted = canonicalize_records(&bytes).map_err(|e| e.to_string())?;
            if wanted == bytes {
                return Ok("OK");
            }
            if let Some(permissions) = permissions {
                atomic_replace(path, &wanted, permissions)
                    .map_err(|e| format!("cannot replace: {e}"))?;
            }
            Ok("FIXED")
        })();
        match result {
            Ok(verdict) => {
                writeln!(out, "{verdict} {}", path.display())?;
                record_verdict(verdict, &mut code);
            }
            Err(reason) => {
                writeln!(out, "INVALID {}: {reason}", path.display())?;
                code = EXIT_INVALID;
            }
        }
    }
    Ok(code)
}

/// The path as bytes, so a name that is not UTF-8 is scanned and printed intact.
fn path_bytes(path: &std::ffi::OsStr) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        path.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        // JSON-POLICY 3a shows paths with `/`; the carve-out rule matches on it.
        path.to_string_lossy().replace('\\', "/").into_bytes()
    }
}

/// The path rebuilt from bytes produced by [`path_bytes`].
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// Collect the scannable files under `path` without following symlinks.
///
/// Any directory or entry that cannot be read is an error, never a silently
/// shorter list: a gate that cannot look must not report a pass.
fn gate_walk(path: &Path, found: &mut Vec<(Vec<u8>, ijson_jcs::Kind)>) -> Result<(), String> {
    let name = path.file_name().map(path_bytes);
    if name.as_deref().is_some_and(ijson_jcs::is_pruned_name) {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if metadata.is_dir() {
        let entries = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", path.display()))?;
            gate_walk(&entry.path(), found)?;
        }
    } else if metadata.is_file() {
        let kind = name.as_deref().and_then(ijson_jcs::kind_of);
        found.extend(kind.map(|kind| (path_bytes(path.as_os_str()), kind)));
    }
    Ok(())
}

/// Classify one scanned file. Every failure to read or to classify is
/// `Invalid`, and so is a panic in the checker: nothing here can pass a file
/// it did not verify.
fn gate_classify(path: &Path, kind: ijson_jcs::Kind, limit: u64) -> ijson_jcs::Verdict {
    use ijson_jcs::Verdict;
    let checked = std::panic::catch_unwind(|| {
        let Ok(bytes) = read_file(path, limit) else {
            return Verdict::Invalid;
        };
        let conformance = match kind {
            ijson_jcs::Kind::Json => classify(&bytes, CanonicalProfile::EstateFile).ok(),
            ijson_jcs::Kind::JsonLines => classify_records(&bytes).ok(),
        };
        match conformance {
            Some(c) if c.is_canonical() => Verdict::Canonical,
            Some(_) => Verdict::NotCanonical,
            None => Verdict::Invalid,
        }
    });
    checked.unwrap_or(Verdict::Invalid)
}

/// The path as shown in a report: every byte below 0x20, 0x7F and the
/// backslash becomes `\xNN` (upper-case hex). A file name can hold a line feed,
/// so printing it raw could start a line with `::` and forge a workflow
/// command in a CI log. The escape is unambiguous (a literal backslash is
/// itself escaped) and a path made of ordinary bytes is unchanged.
fn display_escaped(raw: &[u8]) -> Vec<u8> {
    let mut shown = Vec::with_capacity(raw.len());
    for &byte in raw {
        if byte < 0x20 || byte == 0x7F || byte == b'\\' {
            shown.extend_from_slice(format!("\\x{byte:02X}").as_bytes());
        } else {
            shown.push(byte);
        }
    }
    shown
}

/// `ijson-jcs gate [--enforce] [PATH...]`: JSON-POLICY section 3.
///
/// Report-only by default (exit 0 whatever it finds); `--enforce` exits 1 on
/// any finding. Exit 2 means it could not look: a missing path, an unreadable
/// directory, or a panic. Nothing is printed before the walk has succeeded,
/// so a failed walk never leaves a partial report that reads like a pass.
fn gate_command(
    paths: &[PathBuf],
    enforce: bool,
    limit: u64,
    out: &mut impl Write,
) -> io::Result<u8> {
    use ijson_jcs::{Tally, Verdict, exit_code, is_jsonc_carve_out};
    let default = [PathBuf::from(".")];
    let paths = if paths.is_empty() {
        &default[..]
    } else {
        paths
    };
    // Every way of failing to look shares one exit: a missing path and an
    // unreadable directory both end here, with no report printed.
    let mut found = Vec::new();
    let looked = (|| -> Result<(), String> {
        for path in paths {
            if fs::metadata(path).is_err() {
                return Err(format!("{}: scan path does not exist", path.display()));
            }
        }
        for path in paths {
            gate_walk(path, &mut found)
                .map_err(|reason| format!("ijson-jcs: cannot scan: {reason}"))?;
        }
        Ok(())
    })();
    if let Err(message) = looked {
        diagnostic(format_args!("{message}"));
        return Ok(EXIT_INVALID);
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let mut tally = Tally::default();
    for (raw, kind) in &found {
        let shown = raw.strip_prefix(b"./").unwrap_or(raw);
        if is_jsonc_carve_out(shown) {
            tally.skip();
            continue;
        }
        let path = path_from_bytes(raw);
        let verdict = gate_classify(&path, *kind, limit);
        tally.add(verdict);
        match verdict {
            Verdict::Canonical => {}
            Verdict::NotCanonical => {
                out.write_all(b"NOT CANONICAL ")?;
                out.write_all(&display_escaped(shown))?;
                out.write_all(b"\n")?;
            }
            Verdict::Invalid => {
                out.write_all(b"INVALID ")?;
                out.write_all(&display_escaped(shown))?;
                out.write_all(b"\n")?;
            }
        }
    }
    let summary = format!(
        "ijson-jcs: {} file(s) checked, {} canonical, {} not canonical, {} invalid; {} JSONC carve-out(s) skipped",
        tally.total, tally.canonical, tally.noncanonical, tally.invalid, tally.skipped
    );
    writeln!(out, "{summary}")?;
    if std::env::var_os("GITHUB_ACTIONS").is_some_and(|v| !v.is_empty()) {
        let notice = format!(
            "::notice title=ijson-jcs (report-only)::{summary}. Fix with: ijson-jcs fix <file>"
        );
        writeln!(out, "{notice}")?;
    }
    Ok(exit_code(enforce, &tally))
}

/// Canonicalise all of stdin to stdout: `canon` (JCS bytes) and `jsonld`.
fn stdin_command(
    limit: u64,
    out: &mut impl Write,
    canonicalise: fn(&[u8]) -> Result<Vec<u8>, String>,
) -> io::Result<u8> {
    let result = read_bounded(io::stdin().lock(), limit)
        .map_err(|e| format!("cannot read: {e}"))
        .and_then(|bytes| canonicalise(&bytes));
    match result {
        Ok(bytes) => {
            out.write_all(&bytes)?;
            Ok(EXIT_OK)
        }
        Err(reason) => {
            diagnostic(format_args!("INVALID <stdin>: {reason}"));
            Ok(EXIT_INVALID)
        }
    }
}

/// Print usage failures to stderr; never misclassify them as validation success.
fn usage_error(message: &str) -> u8 {
    diagnostic(format_args!(
        "ijson-jcs: {message}\nTry 'ijson-jcs --help' for usage."
    ));
    EXIT_INVALID
}

/// Parse OS strings so non-UTF-8 file names work, respecting the `--` boundary.
fn run(args: &[OsString], out: &mut impl Write) -> io::Result<u8> {
    let mut positional = Vec::new();
    let mut options = true;
    let mut limit = DEFAULT_MAX_BYTES;
    let mut profile = CanonicalProfile::default();
    let mut profile_given = false;
    let mut enforce = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if options && arg == "--" {
            options = false;
        } else if options && (arg == "--help" || arg == "-h") {
            write!(out, "{USAGE}")?;
            return Ok(EXIT_OK);
        } else if options && (arg == "--version" || arg == "-V") {
            writeln!(out, "ijson-jcs {}", env!("CARGO_PKG_VERSION"))?;
            return Ok(EXIT_OK);
        } else if options && arg == "--max-bytes" {
            match args
                .next()
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<u64>().ok())
            {
                Some(n) if n > 0 && n < usize::MAX as u64 => limit = n,
                _ => {
                    return Ok(usage_error(
                        "--max-bytes needs a positive, addressable byte count",
                    ));
                }
            }
        } else if options && arg == "--enforce" {
            enforce = true;
        } else if options && arg == "--profile" {
            match args
                .next()
                .and_then(|v| v.to_str())
                .and_then(CanonicalProfile::from_name)
            {
                Some(value) => {
                    profile = value;
                    profile_given = true;
                }
                None => {
                    return Ok(usage_error(
                        "--profile needs tolerant, library or estate-file",
                    ));
                }
            }
        } else if options && arg.to_string_lossy().starts_with('-') && arg != "-" {
            return Ok(usage_error(&format!(
                "unknown option '{}'",
                arg.to_string_lossy()
            )));
        } else {
            positional.push(arg);
        }
    }
    let Some((command, files)) = positional.split_first() else {
        return Ok(usage_error("missing command"));
    };
    let files: Vec<PathBuf> = files.iter().map(|path| PathBuf::from(*path)).collect();
    let command_name = command.to_str();
    if enforce && command_name != Some("gate") {
        return Ok(usage_error("--enforce applies to 'gate' only"));
    }
    if profile_given && command_name != Some("check") {
        return Ok(usage_error("--profile applies to 'check' only"));
    }
    match command_name {
        Some("check" | "fix") if files.is_empty() => {
            Ok(usage_error("check/fix needs at least one FILE"))
        }
        Some("check" | "fix") => {
            files_command(&files, command_name == Some("fix"), limit, profile, out)
        }
        Some("check-jsonl" | "fix-jsonl") if files.is_empty() => {
            Ok(usage_error("check-jsonl/fix-jsonl needs at least one FILE"))
        }
        Some("check-jsonl" | "fix-jsonl") => {
            records_command(&files, command_name == Some("fix-jsonl"), limit, out)
        }
        Some("gate") => {
            // A panic anywhere in the gate is "could not look": exit 2, never a pass.
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                gate_command(&files, enforce, limit, out)
            }))
            .unwrap_or_else(|_| {
                diagnostic(format_args!("ijson-jcs: gate failed internally"));
                Ok(EXIT_INVALID)
            })
        }
        Some("canon") if !files.is_empty() => {
            Ok(usage_error("'canon' reads stdin and takes no FILE"))
        }
        Some("canon") => stdin_command(limit, out, canonical_form),
        Some("jsonld") if !files.is_empty() => {
            Ok(usage_error("'jsonld' reads stdin and takes no FILE"))
        }
        Some("jsonld") => stdin_command(limit, out, jsonld_form),
        _ => Ok(usage_error(&format!(
            "unknown command '{}'",
            command.to_string_lossy()
        ))),
    }
}

/// Convert output errors (including broken pipes) into the documented exit 2.
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut out = io::stdout().lock();
    match run(&args, &mut out).and_then(|code| out.flush().map(|()| code)) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            diagnostic(format_args!("ijson-jcs: cannot write stdout: {error}"));
            ExitCode::from(EXIT_INVALID)
        }
    }
}
