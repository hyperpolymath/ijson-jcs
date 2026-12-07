// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 Hyperpolymath Estate
//
// Syntax check only. Every contract, loop invariant, variant, `pearlite!`
// body, `proof_assert!` and `snapshot!` in the files Creusot will read is
// parsed with pearlite-syn, the parser Creusot's own macros use. This runs on
// stable Rust without the verifier.
//
// It shows that the contracts are well-formed Pearlite for this version. It
// does not type-check them and proves nothing about the code.

use std::path::Path;

use pearlite_syn::Term;
use proc_macro2::TokenStream;
use syn::visit::{self, Visit};

const SPEC_ATTRIBUTES: [&str; 4] = ["requires", "ensures", "invariant", "variant"];
const SPEC_MACROS: [&str; 3] = ["pearlite", "proof_assert", "snapshot"];

#[derive(Default)]
struct Contracts {
    parsed: usize,
    failures: Vec<String>,
}

impl Contracts {
    fn check(&mut self, kind: &str, tokens: TokenStream) {
        let text = tokens.to_string();
        match syn::parse2::<Term>(tokens) {
            Ok(_) => self.parsed += 1,
            Err(error) => self.failures.push(format!("{kind}: {error}: {text}")),
        }
    }

    /// `#[ensures(T)]`, or `#[cfg_attr(creusot, ensures(T))]`.
    fn attribute(&mut self, attribute: &syn::Attribute) {
        let syn::Meta::List(list) = &attribute.meta else {
            return;
        };
        if list.path.is_ident("cfg_attr") {
            let nested = list.parse_args_with(|input: syn::parse::ParseStream| {
                let _condition: syn::Meta = input.parse()?;
                let _: syn::Token![,] = input.parse()?;
                input.parse::<syn::Meta>()
            });
            if let Ok(syn::Meta::List(inner)) = nested {
                self.spec(&inner);
            }
        } else {
            self.spec(list);
        }
    }

    fn spec(&mut self, list: &syn::MetaList) {
        for name in SPEC_ATTRIBUTES {
            if list.path.is_ident(name) {
                self.check(name, list.tokens.clone());
            }
        }
    }
}

impl<'ast> Visit<'ast> for Contracts {
    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        self.attribute(attribute);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        for name in SPEC_MACROS {
            if mac.path.is_ident(name) {
                self.check(name, mac.tokens.clone());
            }
        }
        visit::visit_macro(self, mac);
    }
}

fn contracts_in(relative: &str) -> Contracts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{relative}: {e}"));
    let file = syn::parse_file(&source).unwrap_or_else(|e| panic!("{relative}: {e}"));
    let mut contracts = Contracts::default();
    contracts.visit_file(&file);
    contracts
}

/// Each file's contracts parse, and the count is the one recorded in
/// `verification/PROOF-STATUS.adoc`, so a contract cannot vanish unnoticed.
#[test]
fn every_contract_is_well_formed_pearlite() {
    for (file, expected) in [
        ("../../src/jcs_core.rs", 37),
        ("../../src/ijson_core.rs", 7),
        ("../../src/framing_core.rs", 13),
        ("../../src/gate_core.rs", 10),
        ("src/controls.rs", 8),
    ] {
        let contracts = contracts_in(file);
        assert!(
            contracts.failures.is_empty(),
            "{file}:\n{}",
            contracts.failures.join("\n")
        );
        assert_eq!(contracts.parsed, expected, "{file}: contract count changed");
    }
}

/// False control for this check: malformed Pearlite is refused.
#[test]
fn malformed_pearlite_is_refused() {
    for bad in [
        "forall<j> 0 <= j ==> ==> a[j] == b[j]",
        "result == ==> x",
        "exists<k key_less_at(a, b, k)",
    ] {
        let mut contracts = Contracts::default();
        contracts.check("control", bad.parse().unwrap());
        assert_eq!(contracts.parsed, 0, "{bad}");
        assert_eq!(contracts.failures.len(), 1, "{bad}");
    }
}
