// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Creusot harness: the production module is included by path, not copied.
#![allow(dead_code)]

#[path = "../../../src/jcs_core.rs"]
pub mod jcs_core;

#[path = "../../../src/ijson_core.rs"]
pub mod ijson_core;

#[path = "../../../src/framing_core.rs"]
pub mod framing_core;

#[path = "../../../src/gate_core.rs"]
pub mod gate_core;

pub mod controls;
