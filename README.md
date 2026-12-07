# I-JSON + JCS Library

[![License: MPL-2.0](https://img.shields.io/badge/License-MPL_2.0-blue.svg)](https://opensource.org/licenses/MPL-2.0)

**Elegant, correct JSON handling for the Hyperpolymath estate**

This crate provides comprehensive I-JSON (RFC 7493) validation and JCS (RFC 8785) canonicalization for deterministic JSON handling in scenarios requiring hashing, signing, content-addressing, or reproducible builds.

## Estate routing and standards

When estate instructions say `ijson-jcs`, they mean this repository:
**[hyperpolymath/ijson-jcs](https://github.com/hyperpolymath/ijson-jcs)**.
The intended repository gate interface is
**[metadatastician/kyq](https://github.com/metadatastician/kyq)**, limited to
TOML, Dhall, KYAML and this estate I-JSON/JCS profile. Preserve TOML/Dhall;
YAML/YML migrates to KYAML and JSON variants migrate through kyq. Wider
projection belongs to kyX. JSONL/NDJSON retain record framing; JSON-LD retains
its contexts and graph semantics. JCS is not RDF dataset canonicalisation.

Canonical policy lives in
[metadatastician/standards](https://github.com/metadatastician/standards/blob/main/3-practice/JSON-POLICY.adoc)
at the revision pinned in `.ci/pins.sh`; the four-format boundary is the estate
routing decision described above and in the routing correction it came from. (An
earlier revision of this README cited `3-practice/DATA-FORMAT-ROUTING.adoc`;
that path exists at neither the pinned revision nor `main`, which is the class
of stale reference `.ci/standards-contract.tsv` and the pipeline below exist to
catch.)

The estate file profile requires exactly one final LF; `check` also accepts
canonical bytes without one, so CLI acceptance alone is not that entire on-disk
policy. Ask for it explicitly with `check --profile estate-file`.

### Standards tracking

Tracking is installed, and deliberately two steps apart:

* `.ci/pins.sh` pins an immutable revision; `.ci/standards.sha256` records the
  sha256 of every input it contributes; `.ci/standards-contract.tsv` records the
  normative sentences this implementation is tested against, so a revision that
  keeps the filenames but rewords a rule is `INCOMPATIBLE POLICY CHANGE`, not a
  hash diff to wave through.
* A daily workflow detects drift, runs the pinned standards gate and its own
  test against a candidate build, and opens **one reviewable pull request** with
  the receipt. Nothing follows `main` at run time.

See [docs/standards-update.adoc](docs/standards-update.adoc) for each step, the
negative controls that keep the gate from passing vacuously, and the two things
only the owner can provision (the estate signing key, and the kyq sync token).

kyq's Rust migration consumes this library at an immutable revision. Its native parser and CLI remain candidates until cross-platform and estate admission gates pass. `interop/kyq/` is the independent compatibility contract.

## Features

- ✅ **I-JSON Validation**: Comprehensive validation of all I-JSON requirements
- ✅ **JCS Canonicalization**: Deterministic byte-for-byte JSON serialization per RFC 8785
- ✅ **Dual-Mode APIs**: Loose parsing for compatibility, strict validation for safety
- ✅ **Explicit profile**: RFC 8785 canonical bytes with additional estate I-JSON input restrictions
- ✅ **Executable evidence**: unit, CLI, RFC vectors, property and documentation tests; see docs/TEST-NEEDS.adoc
- **Small dependency set**: serde, serde_json, thiserror and ryu-js (not zero dependencies)

## Fork Relationship

This implementation is **forked and enhanced** from the excellent [Groove protocol's canonical.rs](https://github.com/hyperpolymath/groove-protocol/blob/master/cli/src/canonical.rs) implementation, which was already RFC 8785 compliant for their manifest signing use case.

### Enhancements Made

1. **Added I-JSON validation layer** - comprehensive validation of all I-JSON requirements
2. **Full number support** - handles integers and floats according to ES number-to-string rules
3. **Proper UTF-16 key sorting** - JCS requires UTF-16 code unit order, not simple string comparison
4. **Enhanced error handling** - detailed, structured error types for all validation failures
5. **Dual-mode APIs** - supports loose parsing (for compatibility) and strict modes
6. **Unified API design** - clean, intuitive interface for all JSON operations

## I-JSON (RFC 7493) Compliance

I-JSON is a restricted profile of JSON that addresses interoperability issues:

### MUST Requirements ✅
- UTF-8 encoding
- No duplicate object keys
- No unpaired surrogates (U+D800..U+DFFF)
- No noncharacters in strings/keys

### SHOULD Requirements ✅
- Numbers limited to IEEE-754 binary64 exact representation
- Top-level value should be object or array
- Follow RFC 3339 for timestamps, base64url for binary

### Validation Features
- **Duplicate Key Detection**: Catches duplicate keys during object validation
- **Unicode Safety**: Validates no unpaired surrogates or noncharacters
- **Safe Integer Range**: `validate_i_json` checks a built `Value` against [-(2^53)+1, (2^53)-1]; parsed integer tokens beyond it round to binary64 (RFC 8785)
- **Non-Finite Number Rejection**: Rejects NaN and Infinity

## JCS (RFC 8785) Compliance

JCS provides deterministic canonicalization of JSON data with these rules:

### Requirements ✅
- **UTF-8 Output**: Always produces UTF-8 bytes
- **Sorted Keys**: Object keys sorted by UTF-16 code unit order
- **Minimal Separators**: No insignificant whitespace (compact form)
- **ES Number Rules**: Numbers serialized per ECMAScript JSON.stringify rules
- **Array Order**: Arrays preserve element order (only objects get key-sorted)
- **Deterministic**: Same input always produces same byte output

### Key Features
- **Byte-level Determinism**: Returns `Vec<u8>` for consistent hashing/signing
- **Full Number Support**: Handles all I-JSON number types correctly
- **String Escaping**: RFC 8259 compliant string escaping via serde_json
- **Recursive Processing**: Handles nested objects and arrays correctly

## Usage

### Basic Usage

```rust
use ijson_jcs::{JsonMode, parse_json, to_jcs, validate_i_json};
use serde_json::json;

// Parse with I-JSON validation
let value = parse_json(r#"{"b": 1, "a": 2}"#, JsonMode::Strict)?;

// Canonicalize to JCS (deterministic bytes)
let canonical_bytes = to_jcs(&value)?;
// canonical_bytes == b"{\"a\":2,\"b\":1}"
```

### Parsing Modes

```rust
use ijson_jcs::{JsonMode, parse_json};

// Loose mode - accepts any valid JSON (compatibility)
let loose = parse_json(r#"{"b": 1, "a": 2}"#, JsonMode::Loose)?;

// Strict mode - validates I-JSON compliance
let strict = parse_json(r#"{"b": 1, "a": 2}"#, JsonMode::Strict)?;

// Canonical mode - validates and prepares for JCS
let canonical = parse_json(r#"{"b": 1, "a": 2}"#, JsonMode::Canonical)?;
```

### Validation Only

```rust
use ijson_jcs::{validate_i_json, is_valid_i_json_string};
use serde_json::json;

// Validate a value you built, before emitting it
let value = json!({"a": 1, "b": 2});
assert!(validate_i_json(&value).is_ok());

// Validate text directly
assert!(is_valid_i_json_string(r#"{"a": 1}"#));
```

`validate_i_json` checks a `Value` you built. Do not use it on a `Value`
that `serde_json` parsed from text: by then a repeated key has collapsed to
its last value, and an integer beyond the `i64`/`u64` range has become a
float, so neither can be seen. For text, use `parse_json(…, JsonMode::Strict)`
or `is_valid_i_json_string`, which read the text itself.

### JCS Canonicalization

```rust
use ijson_jcs::{to_jcs, to_jcs_string};
use serde_json::json;

let value = json!({"b": 1, "a": 2});

// Get canonical bytes (for hashing, signing)
let canonical_bytes = to_jcs(&value)?;

// Get canonical string
let canonical_string = to_jcs_string(&value)?;
// canonical_string == "{\"a\":2,\"b\":1}"
```

## Command-Line Tool

The crate ships an `ijson-jcs` binary so other repositories can check or
produce canonical JSON without writing Rust.

```bash
cargo build --release          # → target/release/ijson-jcs
cargo install --path .         # or install it on your PATH
```

```text
ijson-jcs check FILE...        Report whether each FILE is canonical
ijson-jcs fix FILE...          Rewrite each valid FILE in canonical form
ijson-jcs canon                Canonicalise stdin to stdout (JCS bytes, no LF)
ijson-jcs check-jsonl FILE...  Report whether each JSON Lines FILE is canonical
ijson-jcs fix-jsonl FILE...    Rewrite each JSON Lines FILE, one record per line
ijson-jcs gate [--enforce] [PATH...]  Scan a tree for non-canonical JSON / JSON Lines
ijson-jcs jsonld               Canonicalise a JSON-LD document on stdin
ijson-jcs --help               Show help
ijson-jcs --version            Show the version
```

Options: `--max-bytes N` (input limit per file or stdin, default 64 MiB),
`--profile P` (`check` only: tolerant, library or estate-file) and `--` to end
options. `fix` refuses symlinks and read-only files, and (on Unix) hard-linked files.

### Library bytes, the estate file profile, and `--profile`

Three byte strings are all "canonical" for something, and conflating them is
how a hash ends up covering a trailing newline:

| Profile | Bytes | Use |
|---|---|---|
| `library` | `to_jcs(value)` | hashing, signing, the wire, `canon` |
| `estate-file` | `to_jcs(value)` + exactly one `\n` | files on disk (JSON-POLICY J-1), `fix` |
| `tolerant` | either (default) | the historical `check`, which consumers rely on |

```bash
ijson-jcs check --profile estate-file data.json   # the on-disk rule
ijson-jcs check --profile library data.json       # the hash form
```

`--profile` applies to `check` only; `fix` always writes the estate file form
and `canon`/`jsonld` always print library bytes, so passing it there is a usage
error rather than a silent no-op.

**JSON Lines.** `check-jsonl`/`fix-jsonl` apply the same verdicts one record per
line: no blank lines, one record per line, exactly one final line feed. A
missing final line feed is `NOT CANONICAL`; a blank line is `INVALID`.

**Gate.** `gate [--enforce] [PATH...]` is the estate's I-JSON/JCS gate in one
process: it walks the tree (no symlinks, skipping `.git`, `node_modules`,
`target`, `_build`), checks `*.json` as estate files and `*.jsonl` as JSON
Lines, skips the tool-demanded JSONC carve-outs and counts them, prints one
line per finding and a summary. Report-only exits 0; `--enforce` exits 1 on a
finding; exit 2 means it could not look (missing path, unlistable directory,
internal failure); a missing path or unlistable directory prints no report, while an
output failure can follow part of one. Control bytes and backslashes in a
reported path are shown as `\xNN`. The contract is JSON-POLICY section 3a
in metadatastician/standards; this implements it and does not redefine it.

**JSON-LD.** `jsonld` canonicalises a JSON-LD *document* — contexts are never
fetched, expanded or compacted. This is **not** RDF dataset canonicalisation
(RDFC-1.0 / URDNA2015); `supports_rdf_dataset_canonicalization()` returns
`false`.

Input is always parsed as strict I-JSON (`JsonMode::Canonical`): duplicate
keys, lone surrogates, noncharacters, invalid UTF-8, numbers outside the
IEEE-754 double range are reported as invalid; integer tokens beyond ±(2^53−1) round to the nearest double.

- **`check`** prints `OK path`, `NOT CANONICAL path` or `INVALID path: reason`
  for each file, on stdout.
- **`fix`** rewrites each valid, non-canonical file to the JCS form followed by
  a single `\n` and prints `FIXED path`; already-correct files print `OK path`
  and are not written. Invalid files print `INVALID path: reason` and are left
  untouched; the other files are still processed.
- **`canon`** reads all of stdin and writes the JCS form to stdout with **no**
  trailing newline, so the output is exactly the bytes to hash or sign. Errors
  go to stderr as `INVALID <stdin>: reason`.

Use `--` before file names that begin with `-`.

### The trailing-newline rule

JCS output has no trailing newline, but editors and POSIX tools expect text
files to end with one. `check` therefore accepts a file whose bytes are the
canonical form **optionally followed by exactly one `\n`**. Anything else —
two newlines, `\r\n`, a trailing space, leading whitespace — is
`NOT CANONICAL`. `fix` always writes the canonical form plus one `\n`. If you
hash a checked file, strip that single final `\n` first (or hash the output
of `ijson-jcs canon < file`).

### Exit status

| Code | `check` | `fix` | `canon` |
|---|---|---|---|
| 0 | every file canonical | every file valid (fixed or already OK) | success |
| 1 | some file valid but not canonical, none invalid | — | — |
| 2 | some file invalid or unreadable | some file invalid, unreadable or unwritable | invalid input |

A usage error (unknown command or option, missing `FILE`) also exits 2.

### Example: CI gate

```bash
ijson-jcs check $(git ls-files '*.canonical.json') || {
  echo "run: ijson-jcs fix <files>"; exit 1; }
```

## API Reference

### Main Types

- `JsonMode`: Parsing mode (Loose, Strict, Canonical)
- `IJsonError`: Error type for I-JSON operations
- `ValidationError`: I-JSON validation failure details
- `CanonicalizationError`: JCS canonicalization failure details

### Main Functions

- `parse_json(input: &str, mode: JsonMode) -> Result<Value, IJsonError>`
- `parse_json_bytes(input: &[u8], mode: JsonMode) -> Result<Value, IJsonError>`
- `validate_i_json(value: &Value) -> Result<(), ValidationError>` (for a `Value` you built; for text, use `parse_json` with `Strict`)
- `to_jcs(value: &Value) -> Result<Vec<u8>, CanonicalizationError>`
- `to_jcs_string(value: &Value) -> Result<String, CanonicalizationError>`

### Helper Functions

- `is_valid_i_json_string(input: &str) -> bool`
- `is_valid_i_json_bytes(input: &[u8]) -> bool`
- `to_json_string(value: &Value) -> String` (standard serialization)
- `to_json_pretty_string(value: &Value) -> String` (pretty-printed)

## Error Handling

All operations return proper error types with detailed information:

```rust
use ijson_jcs::{JsonMode, parse_json, IJsonError};

match parse_json(r#"{"k":1,"k":2}"#, JsonMode::Strict) {
    Ok(value) => {
        // Valid I-JSON
    }
    Err(IJsonError::ValidationError(e)) => {
        match e {
            ValidationError::DuplicateKey { key, path } => {
                println!("Duplicate key: {} at path {}", key, path);
            }
            ValidationError::UnsafeInteger { value, path } => {
                println!("Unsafe integer: {} at path {}", value, path);
            }
            // ... other validation errors
        }
    }
    Err(IJsonError::ParseError { source }) => {
        println!("JSON parse error: {}", source);
    }
}
```

## Comparison with Original Groove Implementation

| Feature | Original Groove | Enhanced I-JSON-JCS |
|---------|----------------|---------------------|
| **Compliance** | RFC 8785 compliant | RFC 7493 + RFC 8785 compliant |
| **Number Support** | Integers only | Full number support |
| **Key Sorting** | Lexicographic | UTF-16 code unit order |
| **I-JSON Validation** | ❌ None | ✅ Comprehensive |
| **Error Handling** | Basic | Detailed, structured |
| **API Modes** | Single | Dual-mode (Loose/Strict/Canonical) |
| **Test Coverage** | Good | Comprehensive |

The enhanced implementation maintains **full backward compatibility** with the original Groove use case while adding comprehensive I-JSON validation and support for additional use cases.

## Implementation Details

### UTF-16 Code Unit Sorting

JCS requires that object keys be sorted by UTF-16 code unit order, not simple string comparison. For ASCII-only keys (the most common case), this behaves identically to lexicographic comparison, but ensures correct ordering for non-ASCII keys.

### Number Handling

- **Safe Integers**: Integers in [-(2^53)+1, (2^53)-1] are serialized as numbers
- **Unsafe Integers**: A larger integer in a `Value` you built is a validation error (I-JSON recommendation); a larger integer token in text rounds to binary64
- **Floats**: Allowed but users should consider string representation for exactness. Canonical output uses the ECMAScript `Number.prototype.toString` algorithm required by RFC 8785 §3.2.2.3 (`1E30` → `1e+30`, `4.50` → `4.5`, `-0` → `0`, `1e-7` → `1e-7`)
- **Parsing**: Numbers are read with serde_json's `float_roundtrip` feature, so every decimal is rounded correctly to the nearest double; numbers outside the double range (e.g. `1e400`) are rejected
- **Special Values**: NaN and Infinity are rejected (not valid RFC 8259 JSON)

### Unicode Safety

- **Unpaired Surrogates**: U+D800..U+DFFF are rejected
- **Noncharacters**: U+FDD0..U+FDEF, U+FFFE, U+FFFF, U+1FFFE, U+1FFFF, etc. are rejected
- **Control Characters**: Allowed when escaped, as RFC 8259 requires (RFC 7493 §2.1 does not forbid them; RFC 8785 §3.2.3's sample contains `\u000F`). Raw, unescaped control characters are rejected by the JSON parser.
- **Duplicate Keys**: `JsonMode::Strict` and `JsonMode::Canonical` reject a repeated key while parsing (a parsed `serde_json::Value` cannot show duplicates afterwards). `JsonMode::Loose` keeps serde_json's last-value-wins behaviour.

## Performance

- **Zero-copy**: Uses `Vec<u8>` for output to minimize allocations
- **Efficient Validation**: Single-pass validation with minimal overhead
- **Pre-allocated Buffers**: Output buffers are pre-allocated for common cases

## Compatibility

- **Rust Version**: 1.85+ (2024 edition); development checks use the 1.99.1 toolchain pinned in `rust-toolchain.toml`.
- **Dependencies**: serde, serde_json, thiserror, ryu-js
- **No Unsafe**: 100% safe Rust
- **Cross-Platform**: Pure Rust, works on all platforms

## License

MPL-2.0 (Mozilla Public License 2.0)

## Repository Structure

```
ijson-jcs/
├── Cargo.toml          # Package manifest
├── README.md           # This file
├── .ci/
│   ├── pins.sh                 # Immutable revisions (standards, kyq, …)
│   ├── standards.sha256        # sha256 of every pinned standards input
│   ├── standards-contract.tsv  # Normative sentences this crate is tested against
│   ├── standards-revisions.tsv # Append-only log of accepted revisions
│   └── receipts/               # Accepted verification receipts (canonical JSON)
├── scripts/standards/          # fetch, contract, detect, propose, verify, publish
├── interop/kyq/                # Contract drop + differential vectors for kyq
├── src/
│   ├── lib.rs          # Main exports and convenience functions
│   ├── error.rs        # Comprehensive error types
│   ├── ijson.rs        # I-JSON validation implementation
│   ├── jcs.rs          # JCS canonicalization implementation
│   ├── profile.rs      # Library bytes vs the estate file profile
│   ├── records.rs      # JSON Lines / NDJSON record framing
│   ├── jsonld.rs       # JSON-LD document bytes (not RDF datasets)
│   ├── strict.rs       # Duplicate-key-rejecting binary64 parser (strict modes)
│   ├── ijson_core.rs   # Proof-facing I-JSON string core
│   ├── jcs_core.rs     # Proof-facing JCS ordering/escaping core
│   ├── framing_core.rs # Proof-facing JSON Lines framing core
│   ├── gate_core.rs    # Proof-facing gate verdict, exit code and name rules
│   └── bin/
│       └── ijson-jcs.rs  # Command-line tool
├── tests/              # cli, profile, records, jsonld, properties, rfc8785,
│                       # conformance, pipeline, standards_pin, binary64_reader,
│                       # integer_rendering, differential_cyberphone,
│                       # feature_unification, proven_*
└── target/             # Build artifacts (gitignored)
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests for new functionality
5. Ensure all tests pass (`cargo test`)
6. Submit a pull request

## Testing

```bash
# Run all tests (including the standards pipeline's own 61 controls)
cargo test

# Run with coverage
cargo tarpaulin

# Run specific tests
cargo test duplicate_key
cargo test --doc
```

For Bash/WSL testing on Windows, fresh clones use LF for shell scripts. An
existing checkout can retain CRLF in unchanged scripts after pulling this
attribute change. Preserve your local changes and make a fresh clone before
testing; do not reset or overwrite a working checkout to refresh line endings.

Standards pipeline, by hand:

```bash
# Has the pinned standards revision moved? 0 no drift, 1 drift, 2 cannot look.
scripts/standards/detect.sh

# The pipeline's failure modes, without a toolchain or the network.
scripts/tests/standards-inputs-test.sh

# Prove a built binary against the pinned revision, writing a receipt.
scripts/standards/verify.sh --receipt target/ci/receipt.json

# Replay the kyq differential vectors.
scripts/standards/kyq-vectors.sh verify --binary target/release/ijson-jcs
```

## Future Enhancements

- [ ] RFC 8785 official test vectors integration (Appendix B is covered in
      `tests/rfc8785.rs`; the full published corpus is not vendored)
- [ ] FFI bindings for other languages (C, Python, Node.js)
- [ ] WASM compilation for browser/Node.js usage
- [ ] Integration with existing estate JSON handling code
- [ ] Performance benchmarks and optimization
- [ ] Additional I-JSON recommendations (RFC 3339 timestamps, base64url)

## References

- **RFC 7493**: [I-JSON - The Internet JSON](https://tools.ietf.org/html/rfc7493)
- **RFC 8785**: [JSON Canonicalization Scheme (JCS)](https://tools.ietf.org/html/rfc8785)
- **RFC 8259**: [The JavaScript Object Notation (JSON) Data Interchange Format](https://tools.ietf.org/html/rfc8259)
- **Original Groove Implementation**: [hyperpolymath/groove-protocol/cli/src/canonical.rs](https://github.com/hyperpolymath/groove-protocol/blob/master/cli/src/canonical.rs)

---

*Repository*: [hyperpolymath/ijson-jcs](https://github.com/hyperpolymath/ijson-jcs)  
*License*: MPL-2.0  
*Status*: Active development  
*Version*: 0.1.0

## Start and AI-assisted setup

Run `./launcher.sh --help`, then `just setup` and `just check`. The native CLI,
byte-sealed conformance receipts, Podman container and Guix path have separate
acceptance requirements in [docs/ASSURANCE.adoc](docs/ASSURANCE.adoc).

Ask an assistant:

> Set up ijson-jcs from https://github.com/hyperpolymath/ijson-jcs. Follow docs/AI_INSTALLATION_GUIDE.adoc, read the warm-up for my role, execute the checks and report every unresolved requirement without claiming success.

Warm-ups for users, developers, platform maintainers and theorists are under
`docs/onboarding/`; maintained wiki sources are under `docs/wiki/`.
### Reading JCS binary64 numbers

`parse_jcs(text)` is the explicit RFC 8785 number reader. It rejects duplicate
names, noncharacters, lone surrogates, excessive nesting, non-finite numbers and
trailing input, while interpreting every numeric token as IEEE-754 binary64.
It accepts the complete numeric output of `to_jcs`, including an integral double
such as `10000000000000000`. It accepts ordinary JSON layout; use the emitted
JCS bytes for canonical layout and hashing.

A nonzero token below the smallest subnormal rounds to zero (`1e-400` and
`-1e-400` become `0`, as in ECMAScript `JSON.parse`); a token that overflows
(`1e400`) is rejected. Nesting is limited to 127 levels (the serde_json
recursion limit) while a constructed value may be 128 deep (`MAX_DEPTH`).

Strict and Canonical modes read numbers the same way: an integer token beyond
±(2^53−1) rounds (`9007199254740993` becomes `9007199254740992`), so `parse_jcs`
is `parse_json` in `Canonical` mode. Use strings for identifiers or
arbitrary-precision values. `validate_i_json` still refuses an unsafe integer
in a `Value` you built.

Round trips are stable: `1e16` canonicalises to `10000000000000000`, which every mode reads back unchanged.

The RFC Appendix B tests now reparse every emitted numeric example and compare
binary64 bits (normalizing negative zero). Additional generated tests exercise
finite bit patterns, nested values, explicit rounding and rejection controls.
These are tests, not a formal proof of decimal/binary64 conversion. See
[the proof scope ledger](verification/PROOF-STATUS.adoc).
