// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Verus MODEL of the JCS core: key ordering and string escaping.
//
// NOT RUN. No Verus result exists for this file; it has not even been
// parsed by Verus. Every row it supports is `OPEN` in
// verification/PROOF-STATUS.adoc.
//
// What this is, and is not (PROOF-POLICY §1.2):
//
//   * It is a model written separately from the production code. The
//     executable functions here are re-implementations, so a Verus result on
//     this file is not a proof of `src/jcs_core.rs`. The production code is
//     the Creusot harness's subject (`verification/creusot`).
//   * It is not a second independent witness. The specification below is the
//     same specification as the Pearlite one, transcribed by the same author,
//     and both verifiers discharge goals with SMT solvers.
//   * Correspondence with the Pearlite specification is by inspection only:
//     `order_key`, `key_less_at`, `key_less`, `hex_digit`, `escaped_byte` and
//     `string_literal` are meant to be the same definitions, name for name.
//
// Obligations not written yet (stated so they are not lost):
//
//   V-5  Uniqueness of the canonical member order: two strictly sorted
//        sequences with the same set of keys are equal.
//   V-6  Conformance to RFC 8785 §3.2.3: for well-formed UTF-8, `key_less`
//        is lexicographic order on UTF-16 code units. Needs a model of UTF-8
//        and UTF-16 encoding.
//   V-7  The escaped body can be decoded back to the input (injectivity).

use vstd::prelude::*;

verus! {

// ---------------------------------------------------------------- ordering

pub open spec fn order_key(b: u8) -> int {
    if b == 0xEE || b == 0xEF {
        b as int + 5
    } else if 0xF0 <= b && b <= 0xF4 {
        b as int - 2
    } else {
        b as int
    }
}

pub open spec fn key_less_at(a: Seq<u8>, b: Seq<u8>, k: int) -> bool {
    &&& 0 <= k <= a.len()
    &&& k <= b.len()
    &&& forall|j: int| 0 <= j < k ==> a[j] == b[j]
    &&& ((k == a.len() && k < b.len())
        || (k < a.len() && k < b.len() && order_key(a[k]) < order_key(b[k])))
}

pub open spec fn key_less(a: Seq<u8>, b: Seq<u8>) -> bool {
    exists|k: int| key_less_at(a, b, k)
}

/// V-1a. The key is injective on bytes.
pub proof fn order_key_injective(x: u8, y: u8)
    requires
        order_key(x) == order_key(y),
    ensures
        x == y,
{
}

/// V-1b. Irreflexive.
pub proof fn key_less_irreflexive(a: Seq<u8>)
    ensures
        !key_less(a, a),
{
}

/// V-1c. Asymmetric: the two witnesses cannot both exist.
pub proof fn key_less_asymmetric(a: Seq<u8>, b: Seq<u8>)
    ensures
        !(key_less(a, b) && key_less(b, a)),
{
    if key_less(a, b) && key_less(b, a) {
        let k1 = choose|k: int| key_less_at(a, b, k);
        let k2 = choose|k: int| key_less_at(b, a, k);
        if k1 < k2 {
            assert(b[k1] == a[k1]);
        } else if k2 < k1 {
            assert(a[k2] == b[k2]);
        }
        assert(false);
    }
}

/// V-1d. Transitive: the earlier of the two witnesses is a witness.
pub proof fn key_less_transitive(a: Seq<u8>, b: Seq<u8>, c: Seq<u8>)
    requires
        key_less(a, b),
        key_less(b, c),
    ensures
        key_less(a, c),
{
    let k1 = choose|k: int| key_less_at(a, b, k);
    let k2 = choose|k: int| key_less_at(b, c, k);
    let k = if k1 <= k2 { k1 } else { k2 };
    assert forall|j: int| 0 <= j < k implies a[j] == c[j] by {
        assert(a[j] == b[j]);
        assert(b[j] == c[j]);
    }
    assert(key_less_at(a, c, k));
}

/// V-1e. Total on distinct byte strings.
pub proof fn key_less_total(a: Seq<u8>, b: Seq<u8>)
    ensures
        a == b || key_less(a, b) || key_less(b, a),
    decreases a.len(),
{
    if a.len() == 0 || b.len() == 0 {
        if a.len() == 0 && b.len() == 0 {
            assert(a =~= b);
        } else if a.len() == 0 {
            assert(key_less_at(a, b, 0));
        } else {
            assert(key_less_at(b, a, 0));
        }
    } else if a[0] != b[0] {
        order_key_injective(a[0], b[0]);
        if order_key(a[0]) < order_key(b[0]) {
            assert(key_less_at(a, b, 0));
        } else {
            assert(key_less_at(b, a, 0));
        }
    } else {
        let at = a.subrange(1, a.len() as int);
        let bt = b.subrange(1, b.len() as int);
        key_less_total(at, bt);
        if at == bt {
            assert(a =~= b);
        } else if key_less(at, bt) {
            let k = choose|k: int| key_less_at(at, bt, k);
            assert forall|j: int| 0 <= j < k + 1 implies a[j] == b[j] by {
                if j > 0 {
                    assert(at[j - 1] == bt[j - 1]);
                }
            }
            assert(key_less_at(a, b, k + 1));
        } else {
            let k = choose|k: int| key_less_at(bt, at, k);
            assert forall|j: int| 0 <= j < k + 1 implies b[j] == a[j] by {
                if j > 0 {
                    assert(bt[j - 1] == at[j - 1]);
                }
            }
            assert(key_less_at(b, a, k + 1));
        }
    }
}

/// Model of `cmp_utf16`. A re-implementation, not the production function.
pub fn cmp_utf16_model(a: &[u8], b: &[u8]) -> (result: core::cmp::Ordering)
    ensures
        result == core::cmp::Ordering::Equal ==> a@ == b@,
        result == core::cmp::Ordering::Less ==> key_less(a@, b@),
        result == core::cmp::Ordering::Greater ==> key_less(b@, a@),
{
    let shorter = if a.len() < b.len() { a.len() } else { b.len() };
    let mut i: usize = 0;
    while i < shorter
        invariant
            i <= shorter,
            shorter <= a.len(),
            shorter <= b.len(),
            forall|j: int| 0 <= j < i ==> a@[j] == b@[j],
        decreases shorter - i,
    {
        let x = order_key_model(a[i]);
        let y = order_key_model(b[i]);
        if x < y {
            assert(key_less_at(a@, b@, i as int));
            return core::cmp::Ordering::Less;
        }
        if x > y {
            assert(key_less_at(b@, a@, i as int));
            return core::cmp::Ordering::Greater;
        }
        proof {
            order_key_injective(a@[i as int], b@[i as int]);
        }
        i += 1;
    }
    if a.len() < b.len() {
        assert(key_less_at(a@, b@, i as int));
        core::cmp::Ordering::Less
    } else if a.len() > b.len() {
        assert(key_less_at(b@, a@, i as int));
        core::cmp::Ordering::Greater
    } else {
        assert(a@ =~= b@);
        core::cmp::Ordering::Equal
    }
}

pub fn order_key_model(b: u8) -> (result: u8)
    ensures
        result as int == order_key(b),
{
    if b < 0xEE {
        b
    } else if b < 0xF0 {
        b + 5
    } else if b < 0xF5 {
        b - 2
    } else {
        b
    }
}

// ---------------------------------------------------------------- escaping

pub open spec fn hex_digit(d: int) -> u8 {
    if d < 10 {
        (0x30 + d) as u8
    } else {
        (0x61 + (d - 10)) as u8
    }
}

pub open spec fn unicode_escape(b: u8) -> Seq<u8> {
    seq![
        0x5Cu8,
        0x75u8,
        0x30u8,
        0x30u8,
        if b < 0x10 { 0x30u8 } else { 0x31u8 },
        hex_digit(if b < 0x10 { b as int } else { b as int - 0x10 }),
    ]
}

pub open spec fn escaped_byte(b: u8) -> Seq<u8> {
    if b == 0x22 {
        seq![0x5Cu8, 0x22u8]
    } else if b == 0x5C {
        seq![0x5Cu8, 0x5Cu8]
    } else if b >= 0x20 {
        seq![b]
    } else if b == 0x08 {
        seq![0x5Cu8, 0x62u8]
    } else if b == 0x09 {
        seq![0x5Cu8, 0x74u8]
    } else if b == 0x0A {
        seq![0x5Cu8, 0x6Eu8]
    } else if b == 0x0C {
        seq![0x5Cu8, 0x66u8]
    } else if b == 0x0D {
        seq![0x5Cu8, 0x72u8]
    } else {
        unicode_escape(b)
    }
}

pub open spec fn escaped_bytes(s: Seq<u8>) -> Seq<u8>
    decreases s.len(),
{
    if s.len() == 0 {
        Seq::<u8>::empty()
    } else {
        escaped_bytes(s.drop_last()) + escaped_byte(s.last())
    }
}

pub open spec fn string_literal(s: Seq<u8>) -> Seq<u8> {
    seq![0x22u8] + escaped_bytes(s) + seq![0x22u8]
}

/// V-2. No escaped byte is a raw control character, and a byte that is
/// copied through unchanged is neither a quote nor a backslash.
pub proof fn escaped_byte_is_framed(b: u8)
    ensures
        forall|i: int| 0 <= i < escaped_byte(b).len() ==> escaped_byte(b)[i] >= 0x20,
        escaped_byte(b).len() == 1 ==> escaped_byte(b)[0] != 0x22 && escaped_byte(b)[0] != 0x5C,
{
}

// ------------------------------------------------- determinism, idempotence

/// V-3. Byte determinism of the literal: equal strings, equal bytes. Trivial
/// for a spec function, stated so the property has a named place.
pub proof fn string_literal_is_a_function(s: Seq<u8>, t: Seq<u8>)
    requires
        s == t,
    ensures
        string_literal(s) == string_literal(t),
{
}

/// V-4. Idempotence, relative to the reader. `canon` and `parse` are
/// uninterpreted here; the hypothesis is the round trip that
/// `PROOF-STATUS.adoc` records as `ASSUMED` (serde_json and ryu-js).
pub uninterp spec fn canon(value: int) -> Seq<u8>;

pub uninterp spec fn parse(text: Seq<u8>) -> int;

pub proof fn canon_is_idempotent(value: int)
    requires
        parse(canon(value)) == value,
    ensures
        canon(parse(canon(value))) == canon(value),
{
}

} // verus!
