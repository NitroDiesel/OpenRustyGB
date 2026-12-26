//! nlohmann JSON used by profiles and settings.
//!
//! Objects keep source key order. Pretty output uses a 4-space indent, a colon
//! followed by one space, and a comma at the end of every line except the last.
//! Profile files add the newline from `std::endl`. Settings `dump(4)` does not.
//!
//! Decoding follows nlohmann 3.11.3 for UTF-8, surrogate pairs, and repeated
//! keys, where the last value wins. Two limits are stricter: containers nest at
//! most 128 deep, and a number without a fraction or exponent must fit `i64`.
//!
//! A number with a fraction or exponent keeps its source spelling, so saving a
//! file does not reformat values this crate does not interpret. nlohmann would
//! write `1e3` back as `1000.0`.

use std::collections::HashMap;
use std::fmt::{self, Write};

/// Deepest accepted container nesting. Parsing, encoding, and dropping a value
/// all recurse, so this bounds stack use for untrusted files.
const MAX_DEPTH: usize = 128;

/// One JSON value. Object keys stay in insertion order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Json {
    /// JSON null.
    Null,
    /// JSON boolean.
    Bool(bool),
    /// JSON integer. Profile colors are stored as integers.
    Int(i64),
    /// JSON number with a fraction or exponent, even when its value is whole.
    Float(JsonFloat),
    /// JSON string.
    String(String),
    /// JSON array.
    Array(Vec<Json>),
    /// JSON object.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Value stored under `key` in an object.
    #[must_use]
    pub fn object_get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// Integer value. A [`Json::Float`] is never one, so `1.0` gives `None`.
    #[must_use]
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// String value.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }
}

/// Source text of a JSON number that has a fraction or exponent.
///
/// Only the decoder creates one, so the text is always valid JSON and its value
/// is finite as an `f64`. Equality compares spelling: `1.0` and `1.00` differ.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JsonFloat(Box<str>);

impl JsonFloat {
    /// The number as it was written in the file.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// JSON text cannot be parsed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonError {
    /// The text ended inside a value.
    Truncated,
    /// A character is not valid in this position.
    Syntax,
    /// A number is malformed, or is too large for `i64` or, with a fraction or
    /// exponent, for `f64`.
    Number,
    /// A string escape is unknown or is half of a surrogate pair.
    Escape,
    /// The text is not valid UTF-8.
    Encoding,
    /// Arrays and objects nest more than 128 deep.
    Depth,
}

impl fmt::Display for JsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Truncated => "JSON text ended inside a value",
            Self::Syntax => "JSON text has a character the grammar does not accept",
            Self::Number => "JSON number is malformed or out of range",
            Self::Escape => "JSON string escape is not valid",
            Self::Encoding => "JSON text is not valid UTF-8",
            Self::Depth => "JSON arrays and objects are nested too deeply",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for JsonError {}

/// Decode a profile file. Trailing whitespace is accepted.
///
/// A repeated object key keeps its first position and its last value.
///
/// # Errors
///
/// Returns an error when the text is not one UTF-8 JSON value, nests more than
/// 128 containers, or holds a malformed or out-of-range number.
pub fn decode_profile(bytes: &[u8]) -> Result<Json, JsonError> {
    decode_document(bytes)
}

/// Encode a profile the way `SaveProfileFromJSON` writes it.
#[must_use]
pub fn encode_profile(value: &Json) -> String {
    let mut out = encode_pretty(value);
    out.push('\n');
    out
}

/// Decode a settings file.
///
/// A repeated object key keeps its first position and its last value.
///
/// # Errors
///
/// Returns an error when the text is not one UTF-8 JSON value, nests more than
/// 128 containers, or holds a malformed or out-of-range number.
pub fn decode_settings(bytes: &[u8]) -> Result<Json, JsonError> {
    decode_document(bytes)
}

/// Encode settings the way `SaveSettings` writes `dump(4)`.
#[must_use]
pub fn encode_settings(value: &Json) -> String {
    encode_pretty(value)
}

fn decode_document(bytes: &[u8]) -> Result<Json, JsonError> {
    let text = std::str::from_utf8(bytes).map_err(|_| JsonError::Encoding)?;
    let mut cursor = Cursor {
        // nlohmann skips one leading byte order mark.
        text: text.strip_prefix('\u{feff}').unwrap_or(text),
        index: 0,
        depth: 0,
    };
    let value = cursor.parse_value()?;
    cursor.skip_ws();
    if cursor.index != cursor.text.len() {
        return Err(JsonError::Syntax);
    }
    Ok(value)
}

fn encode_pretty(value: &Json) -> String {
    let mut out = String::new();
    dump(value, 4, 0, &mut out);
    out
}

struct Cursor<'a> {
    text: &'a str,
    index: usize,
    depth: usize,
}

impl Cursor<'_> {
    fn skip_ws(&mut self) {
        // `is_ascii_whitespace` also takes form feed, which JSON does not.
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.index += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.index).copied()
    }

    fn bump(&mut self) -> Result<u8, JsonError> {
        let byte = self.peek().ok_or(JsonError::Truncated)?;
        self.index += 1;
        Ok(byte)
    }

    fn parse_value(&mut self) -> Result<Json, JsonError> {
        self.skip_ws();
        match self.peek().ok_or(JsonError::Truncated)? {
            b'{' => self.parse_nested(Self::parse_object),
            b'[' => self.parse_nested(Self::parse_array),
            b'"' => Ok(Json::String(self.parse_string()?)),
            b't' => self.parse_literal(b"true", Json::Bool(true)),
            b'f' => self.parse_literal(b"false", Json::Bool(false)),
            b'n' => self.parse_literal(b"null", Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(JsonError::Syntax),
        }
    }

    fn parse_nested(
        &mut self,
        parse: fn(&mut Self) -> Result<Json, JsonError>,
    ) -> Result<Json, JsonError> {
        if self.depth == MAX_DEPTH {
            return Err(JsonError::Depth);
        }
        self.depth += 1;
        let value = parse(self)?;
        self.depth -= 1;
        Ok(value)
    }

    fn parse_literal(&mut self, literal: &[u8], value: Json) -> Result<Json, JsonError> {
        for expected in literal {
            if self.bump()? != *expected {
                return Err(JsonError::Syntax);
            }
        }
        Ok(value)
    }

    fn parse_object(&mut self) -> Result<Json, JsonError> {
        self.expect(b'{')?;
        let mut entries: Vec<(String, Json)> = Vec::new();
        let mut positions: HashMap<String, usize> = HashMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.index += 1;
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            if let Some(&position) = positions.get(&key) {
                entries[position].1 = value;
            } else {
                positions.insert(key.clone(), entries.len());
                entries.push((key, value));
            }
            self.skip_ws();
            match self.bump()? {
                b',' => {}
                b'}' => return Ok(Json::Object(entries)),
                _ => return Err(JsonError::Syntax),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, JsonError> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.index += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.bump()? {
                b',' => {}
                b']' => return Ok(Json::Array(items)),
                _ => return Err(JsonError::Syntax),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"')?;
        let mut out = String::new();
        let mut start = self.index;
        loop {
            // Each stop byte is ASCII, so both ends of the run are UTF-8 boundaries.
            let end = self.index;
            match self.bump()? {
                b'"' => {
                    out.push_str(&self.text[start..end]);
                    return Ok(out);
                }
                b'\\' => {
                    out.push_str(&self.text[start..end]);
                    out.push(self.parse_escape()?);
                    start = self.index;
                }
                byte if byte < 0x20 => return Err(JsonError::Syntax),
                _ => {}
            }
        }
    }

    fn parse_escape(&mut self) -> Result<char, JsonError> {
        match self.bump()? {
            b'"' => Ok('"'),
            b'\\' => Ok('\\'),
            b'/' => Ok('/'),
            b'b' => Ok('\u{0008}'),
            b'f' => Ok('\u{000c}'),
            b'n' => Ok('\n'),
            b'r' => Ok('\r'),
            b't' => Ok('\t'),
            b'u' => self.parse_unicode(),
            _ => Err(JsonError::Escape),
        }
    }

    fn parse_unicode(&mut self) -> Result<char, JsonError> {
        let first = self.parse_hex4()?;
        let code = if (0xD800..=0xDBFF).contains(&first) {
            if self.bump()? != b'\\' || self.bump()? != b'u' {
                return Err(JsonError::Escape);
            }
            let second = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(JsonError::Escape);
            }
            0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        // A low surrogate without its high half is not a `char`.
        char::from_u32(code).ok_or(JsonError::Escape)
    }

    fn parse_hex4(&mut self) -> Result<u32, JsonError> {
        let mut code = 0u32;
        for _ in 0..4 {
            let nibble = hex_value(self.bump()?).ok_or(JsonError::Escape)?;
            code = (code << 4) | u32::from(nibble);
        }
        Ok(code)
    }

    fn parse_number(&mut self) -> Result<Json, JsonError> {
        let start = self.index;
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        let leading_zero = self.peek() == Some(b'0');
        if self.parse_digits()? > 1 && leading_zero {
            return Err(JsonError::Number);
        }
        let mut integer = true;
        if self.peek() == Some(b'.') {
            integer = false;
            self.index += 1;
            self.parse_digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            integer = false;
            self.index += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }
            self.parse_digits()?;
        }
        let text = &self.text[start..self.index];
        if integer {
            // Parsing with the sign keeps `i64::MIN`.
            return text.parse().map(Json::Int).map_err(|_| JsonError::Number);
        }
        // Like nlohmann, refuse a value that overflows to infinity.
        match text.parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(Json::Float(JsonFloat(text.into()))),
            _ => Err(JsonError::Number),
        }
    }

    /// Skip a run of digits and return its length. An empty run is an error.
    fn parse_digits(&mut self) -> Result<usize, JsonError> {
        let start = self.index;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.index += 1;
        }
        if self.index == start {
            return Err(JsonError::Number);
        }
        Ok(self.index - start)
    }

    fn expect(&mut self, byte: u8) -> Result<(), JsonError> {
        if self.bump()? == byte {
            Ok(())
        } else {
            Err(JsonError::Syntax)
        }
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn dump(value: &Json, step: usize, current: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::Float(number) => out.push_str(number.as_str()),
        Json::String(text) => {
            out.push('"');
            push_escaped(out, text);
            out.push('"');
        }
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Object(items) if items.is_empty() => out.push_str("{}"),
        Json::Array(items) => dump_list(items, step, current, out, false),
        Json::Object(items) => dump_list_object(items, step, current, out),
    }
}

fn dump_list(items: &[Json], step: usize, current: usize, out: &mut String, _object: bool) {
    let next = current + step;
    out.push_str("[\n");
    for (index, item) in items.iter().enumerate() {
        push_indent(out, next);
        dump(item, step, next, out);
        if index + 1 != items.len() {
            out.push_str(",\n");
        }
    }
    out.push('\n');
    push_indent(out, current);
    out.push(']');
}

fn dump_list_object(items: &[(String, Json)], step: usize, current: usize, out: &mut String) {
    let next = current + step;
    out.push_str("{\n");
    for (index, (key, value)) in items.iter().enumerate() {
        push_indent(out, next);
        out.push('"');
        push_escaped(out, key);
        out.push_str("\": ");
        dump(value, step, next, out);
        if index + 1 != items.len() {
            out.push_str(",\n");
        }
    }
    out.push('\n');
    push_indent(out, current);
    out.push('}');
}

fn push_indent(out: &mut String, width: usize) {
    out.extend(std::iter::repeat_n(' ', width));
}

fn push_escaped(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{000c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            value if u32::from(value) <= 0x1F => {
                let code = u16::try_from(u32::from(value)).unwrap_or(0);
                let _ = write!(out, "\\u{code:04x}");
            }
            value => out.push(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Json, JsonError, decode_profile, decode_settings, encode_profile, encode_settings,
    };

    #[test]
    fn profile_fixture_round_trips_to_the_file_bytes() {
        let fixture = include_bytes!("../fixtures/profile.json");
        let profile = decode_profile(fixture).unwrap();
        assert_eq!(
            profile.object_get("profile_version").and_then(Json::as_int),
            Some(6)
        );
        assert_eq!(
            profile.object_get("profile_name").and_then(Json::as_str),
            Some("Demo")
        );
        let encoded = encode_profile(&profile);
        assert_eq!(encoded.as_bytes(), fixture.as_slice());
    }

    #[test]
    fn settings_fixture_round_trips_without_a_trailing_newline() {
        let fixture = include_bytes!("../fixtures/settings.json");
        let settings = decode_settings(fixture).unwrap();
        assert_eq!(
            settings
                .object_get("Client")
                .and_then(|client| client.object_get("port"))
                .and_then(Json::as_int),
            Some(6742)
        );
        let encoded = encode_settings(&settings);
        assert_eq!(encoded.as_bytes(), fixture.as_slice());
        assert!(decode_profile(b"{").is_err());
        assert!(matches!(
            decode_settings(b"{\"a\":01}"),
            Err(JsonError::Number)
        ));
    }
}
