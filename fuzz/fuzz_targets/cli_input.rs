// SPDX-License-Identifier: MPL-2.0
//! The byte-level path behind `ijson-jcs canon|check|fix|jsonld` and the
//! JSON Lines mode. The CLI's size-bounded reader lives in the binary and is
//! not reachable from here; its limit is covered by tests/cli.rs. What is
//! fuzzed is everything the CLI does with the bytes once read.
#![no_main]

use ijson_jcs::{
    CanonicalProfile, IJsonError, canonicalize_bytes, canonicalize_jsonld_document,
    canonicalize_records, classify, classify_records, estate_file_from_bytes,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // jsonld and records must refuse or succeed, never panic.
    let _ = canonicalize_jsonld_document(data);
    let _ = canonicalize_records(data);
    let _ = classify_records(data);

    for profile in [
        CanonicalProfile::LibraryBytes,
        CanonicalProfile::EstateFile,
        CanonicalProfile::Tolerant,
    ] {
        let _ = classify(data, profile);
    }

    if let Ok(canon) = canonicalize_bytes(data) {
        // The estate form is exactly the library bytes plus one line feed.
        let file = estate_file_from_bytes(data).expect("estate form of accepted input");
        assert_eq!(file.len(), canon.len() + 1);
        assert_eq!(&file[..canon.len()], &canon[..]);
        assert_eq!(file.last(), Some(&b'\n'));
        // Idempotence on the strict domain. The one documented exception is
        // output whose integral doubles exceed 2^53-1, which the strict
        // integer-token profile refuses (see CLI usage text).
        match canonicalize_bytes(&canon) {
            Ok(again) => assert_eq!(again, canon, "canon not idempotent"),
            Err(IJsonError::ValidationError(ijson_jcs::ValidationError::UnsafeInteger { .. })) => {}
            Err(other) => panic!("canonical output refused: {other}"),
        }
    }
});
