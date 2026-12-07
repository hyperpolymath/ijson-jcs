// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Verus MODEL of the I-JSON reader: predicates, bounded traversal and
// duplicate-key rejection.
//
// NOT RUN. No Verus result exists for this file; it has not been parsed by
// Verus. Every row it supports is `OPEN` in verification/PROOF-STATUS.adoc.
//
// This is a model, written separately from `src/strict.rs` and
// `src/ijson.rs`. A Verus result on it is not a proof of that code, and it is
// not a second independent witness beside the Pearlite contracts
// (PROOF-POLICY §1.2): one author, shared definitions, SMT on both sides.
//
// The production reader is a `serde::de::Visitor` driven by
// `serde_json::Deserializer`. That protocol is the trust boundary; the model
// below replaces it with plain data (a tree, a sequence of keys).

use vstd::prelude::*;

verus! {

// --------------------------------------------------------------- predicates

/// Same definition as Pearlite `noncharacter` in `src/ijson_core.rs`.
pub open spec fn noncharacter(c: int) -> bool {
    (0xFDD0 <= c <= 0xFDEF) || (0 <= c <= 0x10FFFF && c % 0x10000 >= 0xFFFE)
}

/// The Unicode standard's list: 32 in the BMP block, two per plane.
pub open spec fn noncharacter_listed(c: int) -> bool {
    (0xFDD0 <= c <= 0xFDEF) || (exists|plane: int|
        0 <= plane <= 16 && (c == plane * 0x10000 + 0xFFFE || c == plane * 0x10000 + 0xFFFF))
}

/// R-1. The arithmetic form is the list.
pub proof fn noncharacter_matches_the_list(c: int)
    ensures
        noncharacter(c) == noncharacter_listed(c),
{
    if 0 <= c <= 0x10FFFF && c % 0x10000 >= 0xFFFE {
        let plane = c / 0x10000;
        assert(0 <= plane <= 16);
        assert(c == plane * 0x10000 + c % 0x10000);
    }
}

/// Same definition as Pearlite `safe_integer`.
pub open spec fn safe_integer(v: int) -> bool {
    -9007199254740991 <= v <= 9007199254740991
}

/// R-2. Every safe integer is exactly representable in binary64: its
/// magnitude is below 2^53. (That 2^53 integers are exact is IEEE 754, not
/// proved here.)
pub proof fn safe_integer_is_below_two_to_the_53(v: int)
    requires
        safe_integer(v),
    ensures
        -0x20000000000000 < v < 0x20000000000000,
{
}

// ------------------------------------------------------- bounded traversal

/// A JSON value with only its shape: scalars and containers.
pub enum Tree {
    Scalar,
    Container(Seq<Tree>),
}

pub open spec const MAX_DEPTH: nat = 128;

/// Model of `validate_value`: a container at depth `MAX_DEPTH` or deeper is
/// refused; otherwise every child is validated one level down. The
/// `decreases` clause is the termination variant the production function
/// needs: the tree gets smaller on every call.
pub open spec fn accepts(tree: Tree, depth: nat) -> bool
    decreases tree,
{
    match tree {
        Tree::Scalar => true,
        Tree::Container(children) => depth < MAX_DEPTH && forall|i: int|
            0 <= i < children.len() ==> accepts(#[trigger] children[i], depth + 1),
    }
}

/// Nesting depth of a tree: 0 for a scalar.
pub open spec fn height(tree: Tree) -> nat
    decreases tree,
{
    match tree {
        Tree::Scalar => 0,
        Tree::Container(children) => 1 + max_height(children),
    }
}

pub open spec fn max_height(children: Seq<Tree>) -> nat
    decreases children,
{
    if children.len() == 0 {
        0
    } else {
        let rest = max_height(children.drop_last());
        let last = height(children.last());
        if last > rest { last } else { rest }
    }
}

// R-3 (not written): accepts(tree, 0) <==> height(tree) <= MAX_DEPTH. This is
// the statement that the bound is exactly 128 containers, as
// `constructed_values_are_depth_bounded_before_serialization` tests.

// ------------------------------------------------ duplicate-key rejection

/// Model of `visit_map`: read keys in order; refuse at the first key already
/// seen, before inserting it. `Some(set)` is the key set on success.
pub open spec fn read_keys(keys: Seq<Seq<u8>>) -> Option<Set<Seq<u8>>>
    decreases keys.len(),
{
    if keys.len() == 0 {
        Some(Set::empty())
    } else {
        match read_keys(keys.drop_last()) {
            None => None,
            Some(seen) => if seen.contains(keys.last()) {
                None
            } else {
                Some(seen.insert(keys.last()))
            },
        }
    }
}

pub open spec fn distinct(keys: Seq<Seq<u8>>) -> bool {
    forall|i: int, j: int| 0 <= i < j < keys.len() ==> keys[i] != keys[j]
}

/// R-4. The reader accepts exactly the key sequences with no repeat, and on
/// success the set holds exactly the keys read.
pub proof fn read_keys_accepts_exactly_distinct(keys: Seq<Seq<u8>>)
    ensures
        read_keys(keys).is_some() <==> distinct(keys),
        read_keys(keys).is_some() ==> forall|k: Seq<u8>|
            read_keys(keys).unwrap().contains(k) <==> keys.contains(k),
    decreases keys.len(),
{
    if keys.len() > 0 {
        let init = keys.drop_last();
        read_keys_accepts_exactly_distinct(init);
        if read_keys(init).is_some() {
            let seen = read_keys(init).unwrap();
            if seen.contains(keys.last()) {
                let i = choose|i: int| 0 <= i < init.len() && init[i] == keys.last();
                assert(keys[i] == keys[keys.len() - 1]);
            } else {
                assert forall|i: int, j: int| 0 <= i < j < keys.len() implies keys[i] != keys[j] by {
                    if j == keys.len() - 1 {
                        assert(init.contains(init[i]));
                    } else {
                        assert(init[i] != init[j]);
                    }
                }
                assert forall|k: Seq<u8>|
                    read_keys(keys).unwrap().contains(k) <==> keys.contains(k) by {
                    if keys.contains(k) {
                        let i = choose|i: int| 0 <= i < keys.len() && keys[i] == k;
                        if i < init.len() {
                            assert(init.contains(init[i]));
                        }
                    }
                    if seen.contains(k) {
                        let i = choose|i: int| 0 <= i < init.len() && init[i] == k;
                        assert(keys[i] == k);
                    }
                }
            }
        } else {
            let (i, j) = choose|i: int, j: int| 0 <= i < j < init.len() && init[i] == init[j];
            assert(keys[i] == keys[j]);
        }
    }
}

} // verus!
