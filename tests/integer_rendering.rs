// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// PROOF-STATUS J-9, TESTED evidence. `to_jcs` writes a safe integer through
// a decimal fast path and every other number through ryu-js. For an integer
// in ±(2^53−1) the two must give the same bytes, because RFC 8785 defines
// the output by the ECMAScript algorithm that ryu-js implements.
//
// The same integer is canonicalised twice: as an integer `Value` (fast
// path) and as the equal double (ryu-js path).
//
// Bounds: exhaustive for |i| <= 2^17, boundary neighbourhoods, and a
// fixed-seed sample. The whole domain has about 1.8e16 values. A wider run
// of the same comparison is recorded in `verification/PROOF-STATUS.adoc`.

use ijson_jcs::to_jcs;
use serde_json::{Number, Value};

const SAFE_MAX: i64 = (1 << 53) - 1;

fn both_paths_agree(i: i64) {
    let fast = to_jcs(&Value::Number(Number::from(i))).unwrap();
    let double = to_jcs(&Value::Number(Number::from_f64(i as f64).unwrap())).unwrap();
    assert_eq!(fast, double, "{i}");
    assert_eq!(fast, i.to_string().into_bytes(), "{i}");
}

#[test]
fn small_integers_exhaustively() {
    for i in -(1i64 << 17)..=(1i64 << 17) {
        both_paths_agree(i);
    }
}

#[test]
fn boundary_neighbourhoods() {
    let mut centres = vec![0, SAFE_MAX];
    centres.extend((0..=53).map(|e| 1i64 << e));
    let mut power = 1i64;
    while power <= SAFE_MAX {
        centres.push(power);
        power *= 10;
    }
    let mut checked = 0;
    for centre in centres {
        for sign in [1i64, -1] {
            for delta in -8..=8 {
                let i = sign * centre + delta;
                if (-SAFE_MAX..=SAFE_MAX).contains(&i) {
                    both_paths_agree(i);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 2000, "{checked}");
}

#[test]
fn fixed_seed_sample_over_the_safe_range() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..200_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let magnitude = ((x >> 11) as i64).min(SAFE_MAX);
        both_paths_agree(if x & 1 == 0 { magnitude } else { -magnitude });
    }
}
