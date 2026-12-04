// SPDX-License-Identifier: MPL-2.0
//! `parse_jcs` must never panic, and anything it accepts must be renderable.
#![no_main]

use ijson_jcs::{parse_jcs, to_jcs};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(value) = parse_jcs(text) {
        // parse_jcs validates canonicalisability, so rendering must succeed.
        to_jcs(&value).expect("parse_jcs accepted a value that to_jcs refuses");
    }
});
