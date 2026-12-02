//! SPDX-License-Identifier: MPL-2.0
//! Copyright (c) 2026 Hyperpolymath Estate
//!
//! Duplicate-key-rejecting JSON parser
//
// `serde_json::Value` silently keeps the *last* member when an object has a
// repeated key, so a duplicate can never be detected after the fact by
// inspecting a `Value`. RFC 7493 §2.3 makes duplicate names a MUST NOT, so
// the strict parse modes go through this deserializer instead, which builds
// the same `Value` but fails as soon as a key repeats within one object.
//
// The same holds for an integer token beyond the `i64`/`u64` range:
// serde_json reads it as a double, so the `Value` holds a float and the
// integer it came from is gone. `check_integer_tokens` therefore reads the
// raw text after the parse and refuses any integer token outside
// ±(2^53−1).
//
// Everything else (double range, lone-surrogate escapes, UTF-8, trailing
// characters) is still enforced by serde_json's own tokenizer.

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::fmt;
use std::sync::OnceLock;

use crate::error::ValidationError;
use crate::ijson::{SAFE_UINT_MAX, json_pointer_encode};

/// A `serde_json::Value` that was deserialized with duplicate keys rejected.
struct StrictValue<const BINARY64: bool>(Value);

impl<'de, const BINARY64: bool> Deserialize<'de> for StrictValue<BINARY64> {
    /// Deserialize any JSON value, failing on a duplicate object key.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer
            .deserialize_any(StrictVisitor::<BINARY64>)
            .map(StrictValue)
    }
}

/// Visitor that builds a `Value`, rejecting objects with repeated keys.
struct StrictVisitor<const BINARY64: bool>;

impl<'de, const BINARY64: bool> Visitor<'de> for StrictVisitor<BINARY64> {
    type Value = Value;

    /// Describe what this visitor accepts, for serde error messages.
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    /// Accept a JSON boolean.
    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    /// Accept a JSON number that fits in an `i64`.
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        if BINARY64 {
            self.visit_f64(v as f64)
        } else {
            Ok(Value::Number(v.into()))
        }
    }

    /// Accept a JSON number that fits in a `u64`.
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        if BINARY64 {
            self.visit_f64(v as f64)
        } else {
            Ok(Value::Number(v.into()))
        }
    }

    /// Accept a JSON number parsed as a double; non-finite values are refused.
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite number"))
    }

    /// Accept a JSON string (borrowed or transient).
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }

    /// Accept JSON `null`.
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    /// Accept a JSON array, deserializing each element strictly.
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(StrictValue(item)) = seq.next_element::<StrictValue<BINARY64>>()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    /// Accept a JSON object, failing if any key occurs more than once.
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        let mut map = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if map.contains_key(&key) {
                return Err(de::Error::custom(format!(
                    "duplicate object key {key:?} (forbidden by RFC 7493 §2.3)"
                )));
            }
            let StrictValue(value) = access.next_value::<StrictValue<BINARY64>>()?;
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }
}

/// Refuse to parse when serde_json was built with `arbitrary_precision`.
///
/// Cargo unifies features across a dependency graph, so another crate can turn
/// that feature on for this one. serde_json then hands a non-integer or
/// out-of-range number to `visit_map` as a one-member object keyed
/// `$serde_json::private::Number`, which a generic visitor cannot tell from a
/// real object with that key: `[1.5]` would canonicalise to an object and
/// `1e400` would be accepted. The binary64 number model is this crate's
/// contract, so every strict reader fails closed instead.
fn require_binary64_number_model() -> Result<(), serde_json::Error> {
    static NUMBERS_REACH_THE_VISITOR_AS_NUMBERS: OnceLock<bool> = OnceLock::new();
    let sound = *NUMBERS_REACH_THE_VISITOR_AS_NUMBERS.get_or_init(|| {
        let mut probe = serde_json::Deserializer::from_str("1.5");
        StrictValue::<false>::deserialize(&mut probe)
            .is_ok_and(|StrictValue(value)| value.is_number())
    });
    if sound {
        Ok(())
    } else {
        Err(de::Error::custom(
            "serde_json is built with `arbitrary_precision` (enabled elsewhere in this \
             dependency graph); ijson-jcs strict parsing needs the binary64 number model \
             and refuses to parse",
        ))
    }
}

/// Parse a complete JSON text, rejecting duplicate object keys.
///
/// Returns the same `Value` `serde_json::from_str` would, except that an
/// object containing the same key twice is an error rather than being
/// collapsed to its last member.
pub(crate) fn from_str_no_duplicates(input: &str) -> Result<Value, serde_json::Error> {
    require_binary64_number_model()?;
    let mut deserializer = serde_json::Deserializer::from_str(input);
    let StrictValue(value) = StrictValue::<false>::deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(value)
}

/// Parse duplicate-free JSON with every number interpreted as binary64.
/// The caller must still validate I-JSON strings and nesting.
pub(crate) fn from_str_binary64(input: &str) -> Result<Value, serde_json::Error> {
    require_binary64_number_model()?;
    let mut deserializer = serde_json::Deserializer::from_str(input);
    let StrictValue(value) = StrictValue::<true>::deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(value)
}
/// A container the integer-token scan is inside, kept to report a path.
///
/// A key is held as its raw literal, quotes and escapes included, and is
/// decoded only if an error needs the path.
enum Frame<'a> {
    /// An array, holding the index of the element being read.
    Array(usize),
    /// An object, holding the key of the member being read, or `None`
    /// while the next string is its key.
    Object(Option<&'a str>),
}

/// Refuse an integer token outside the I-JSON safe range ±(2^53−1).
///
/// Meant for text that already parsed as JSON; on any other text it still
/// returns without panicking. Digits inside a string are
/// not a token. A token with `.`, `e` or `E` is a float and is accepted, as
/// `validate_i_json` accepts floats. The error is the `UnsafeInteger` that
/// `validate_i_json` reports, with the token as written and its path in
/// the same format.
pub(crate) fn check_integer_tokens(input: &str) -> Result<(), ValidationError> {
    let bytes = input.as_bytes();
    let mut stack: Vec<Frame<'_>> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                // An escape is `\` plus one byte, so `\"` does not end the string.
                // The scan stops at the end of the text instead of indexing past
                // it, so this function cannot panic on any input, parsed or not.
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                if let Some(Frame::Object(key @ None)) = stack.last_mut() {
                    // `None` for an unterminated string, which is not valid JSON.
                    *key = input.get(start..=i);
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                while i + 1 < bytes.len()
                    && matches!(bytes[i + 1], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                {
                    i += 1;
                }
                let token = &input[start..=i];
                if !token.contains(['.', 'e', 'E']) && !is_safe_integer(token) {
                    return Err(ValidationError::UnsafeInteger {
                        value: token.to_string(),
                        path: path_of(&stack),
                    });
                }
            }
            b'[' => stack.push(Frame::Array(0)),
            b'{' => stack.push(Frame::Object(None)),
            b']' | b'}' => {
                stack.pop();
            }
            b',' => match stack.last_mut() {
                Some(Frame::Array(index)) => *index += 1,
                Some(Frame::Object(key)) => *key = None,
                None => {}
            },
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

/// Whether a JSON integer token lies within ±(2^53−1).
fn is_safe_integer(token: &str) -> bool {
    let magnitude = token.strip_prefix('-').unwrap_or(token);
    magnitude.parse::<u64>().is_ok_and(|m| m <= SAFE_UINT_MAX)
}

/// The path of the value being scanned, `/`-joined as `validate_i_json`
/// writes it (no leading `/`; the top-level value is the empty path).
fn path_of(stack: &[Frame<'_>]) -> String {
    stack
        .iter()
        .map(|frame| match frame {
            Frame::Array(index) => index.to_string(),
            Frame::Object(raw) => {
                let key: Option<String> = raw.and_then(|r| serde_json::from_str(r).ok());
                json_pointer_encode(&key.unwrap_or_default())
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A repeated key is rejected at top level and when nested.
    #[test]
    fn duplicate_keys_rejected_at_any_depth() {
        assert!(from_str_no_duplicates(r#"{"a":1,"a":2}"#).is_err());
        assert!(from_str_no_duplicates(r#"[{"x":{"k":1,"k":1}}]"#).is_err());
    }

    /// The same key in two different objects is not a duplicate.
    #[test]
    fn same_key_in_sibling_objects_is_fine() {
        let v = from_str_no_duplicates(r#"[{"k":1},{"k":2}]"#).unwrap();
        assert_eq!(v, serde_json::json!([{"k": 1}, {"k": 2}]));
    }

    /// On duplicate-free input the result equals `serde_json::from_str`.
    #[test]
    fn matches_serde_json_on_valid_input() {
        let text = r#"{"b":[1,-2,3.5,1e30,"s",null,true],"a":{"n":-0}}"#;
        let expected: Value = serde_json::from_str(text).unwrap();
        assert_eq!(from_str_no_duplicates(text).unwrap(), expected);
    }

    /// Characters after the JSON value are rejected.
    #[test]
    fn trailing_garbage_rejected() {
        assert!(from_str_no_duplicates("{} x").is_err());
    }

    /// The token scan skips strings and tracks keys and indices across
    /// siblings, whitespace and nesting.
    #[test]
    fn integer_token_path_follows_keys_and_indices() {
        let text = "{\"a\": [ {}, [], \"x,]\" ,\n {\"k\": 1, \"m\": 18446744073709551616} ]}";
        let err = check_integer_tokens(text).unwrap_err();
        assert_eq!(err.path(), "a/3/m");
        // A key with a unicode escape (for `b`) and an escaped quote is
        // decoded only for the path.
        let input = concat!(r#"{"a"#, "\x5Cu0062", r#"\"":[18446744073709551616]}"#);
        let err = check_integer_tokens(input).unwrap_err();
        assert_eq!(err.path(), "ab\"/0");
        assert!(check_integer_tokens("{\"a\": [ {}, [], \"x,]\", {\"k\": 1}]}").is_ok());
    }

    /// The scan is total: it returns on every input, including text that is
    /// not JSON, and never indexes past the end. Before the bounds check an
    /// unterminated string (`"abc`) panicked with an out-of-range index.
    #[test]
    fn integer_token_scan_never_panics() {
        for input in ["\"", "\"abc", "\"abc\\", "{\"k", "[1,\"", "{\"a\":\"\\\""] {
            let _ = check_integer_tokens(input);
        }
        // Every string of up to five symbols over the characters the scan
        // treats specially, plus a multi-byte character: 66,430 inputs.
        let alphabet = ['"', '\\', '[', '{', ']', ',', '-', '1', 'é'];
        let mut inputs = vec![String::new()];
        let mut checked = 0usize;
        for _ in 0..5 {
            let mut longer = Vec::with_capacity(inputs.len() * alphabet.len());
            for prefix in &inputs {
                for symbol in alphabet {
                    let mut next = prefix.clone();
                    next.push(symbol);
                    let _ = check_integer_tokens(&next);
                    checked += 1;
                    longer.push(next);
                }
            }
            inputs = longer;
        }
        assert_eq!(checked, 9 + 81 + 729 + 6561 + 59049);
    }

    /// On text that parsed, the bounds check changes nothing: an unsafe
    /// integer after strings with escapes is still found, with its path.
    #[test]
    fn integer_token_scan_unchanged_on_valid_json() {
        let err = check_integer_tokens(r#"{"a\"b":"x\\","c":[1,9007199254740992]}"#).unwrap_err();
        assert_eq!(err.path(), "c/1");
        assert!(check_integer_tokens(r#"{"a\"b":"x\\","c":[1,9007199254740991]}"#).is_ok());
    }
}
