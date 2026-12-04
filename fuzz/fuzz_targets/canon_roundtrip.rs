// SPDX-License-Identifier: MPL-2.0
//! Canonicalisation round trip on the RFC 8785 binary64 model:
//! `parse(canon(x))` succeeds and `canon(parse(canon(x))) == canon(x)`.
#![no_main]

use ijson_jcs::{parse_jcs, to_jcs};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(value) = parse_jcs(text) else {
        return;
    };
    let once = to_jcs(&value).expect("accepted value must canonicalise");
    let once_text = std::str::from_utf8(&once).expect("JCS output is UTF-8");
    let reparsed = parse_jcs(once_text).expect("parse(canon(x)) must succeed");
    let twice = to_jcs(&reparsed).expect("reparsed value must canonicalise");
    assert_eq!(once, twice, "canon is not idempotent");
});
