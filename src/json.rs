//! Bounded, strict JSON for configuration and public HTTP responses. Numbers keep
//! their original spelling so Roblox's 64-bit identifiers never round through f64.
use crate::Result;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub fn get(&self, key: &str) -> &Self {
        match self {
            Self::Object(o) => o.get(key).unwrap_or(&Self::Null),
            _ => &Self::Null,
        }
    }
    pub fn str(&self) -> &str {
        if let Self::String(s) = self { s } else { "" }
    }
    pub fn text(&self) -> String {
        match self {
            Self::String(s) | Self::Number(s) => s.clone(),
            _ => String::new(),
        }
    }
    pub fn u64(&self) -> Option<u64> {
        if let Self::Number(s) = self {
            s.parse().ok()
        } else {
            None
        }
    }
    pub fn boolean(&self) -> Option<bool> {
        if let Self::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }
    pub fn array(&self) -> &[Self] {
        if let Self::Array(a) = self { a } else { &[] }
    }
    pub fn object(&self) -> Option<&BTreeMap<String, Value>> {
        if let Self::Object(o) = self {
            Some(o)
        } else {
            None
        }
    }
    pub fn set(&mut self, key: &str, v: impl Into<Self>) {
        if let Self::Object(o) = self {
            o.insert(key.into(), v.into());
        }
    }
    pub fn remove(&mut self, key: &str) {
        if let Self::Object(o) = self {
            o.remove(key);
        }
    }
    pub fn stringify(&self) -> String {
        match self {
            Self::Null => "null".into(),
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => n.clone(),
            Self::String(s) => quote(s),
            Self::Array(a) => format!(
                "[{}]",
                a.iter().map(Self::stringify).collect::<Vec<_>>().join(",")
            ),
            Self::Object(o) => format!(
                "{{{}}}",
                o.iter()
                    .map(|(k, v)| format!("{}:{}", quote(k), v.stringify()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.into())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}
impl From<u64> for Value {
    fn from(n: u64) -> Self {
        Self::Number(n.to_string())
    }
}
impl From<u32> for Value {
    fn from(n: u32) -> Self {
        Self::from(u64::from(n))
    }
}
impl From<usize> for Value {
    fn from(n: usize) -> Self {
        Self::from(n as u64)
    }
}
impl From<Vec<Value>> for Value {
    fn from(a: Vec<Value>) -> Self {
        Self::Array(a)
    }
}
pub fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
pub fn parse(input: &str) -> Result<Value> {
    if input.len() > 8 * 1024 * 1024 {
        return Err("JSON exceeds 8 MiB limit".into());
    }
    let mut p = Parser {
        b: input.as_bytes(),
        i: 0,
    };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("Trailing JSON at byte {}", p.i));
    }
    Ok(v)
}
struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}
impl Parser<'_> {
    fn ws(&mut self) {
        while self.b.get(self.i).is_some_and(|b| b" \n\t\r".contains(b)) {
            self.i += 1;
        }
    }
    fn eat(&mut self, b: u8) -> bool {
        self.ws();
        if self.b.get(self.i) == Some(&b) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn value(&mut self, depth: usize) -> Result<Value> {
        if depth > 64 {
            return Err("JSON nesting too deep".into());
        }
        self.ws();
        match self.b.get(self.i).copied() {
            Some(b'"') => self.string().map(Value::String),
            Some(b'{') => {
                self.i += 1;
                let mut o = BTreeMap::new();
                if self.eat(b'}') {
                    return Ok(Value::Object(o));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return Err("Expected colon".into());
                    }
                    if o.insert(k, self.value(depth + 1)?).is_some() {
                        return Err("Duplicate JSON key".into());
                    }
                    if self.eat(b'}') {
                        break;
                    }
                    if !self.eat(b',') {
                        return Err("Expected comma".into());
                    }
                }
                Ok(Value::Object(o))
            }
            Some(b'[') => {
                self.i += 1;
                let mut a = vec![];
                if self.eat(b']') {
                    return Ok(Value::Array(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        break;
                    }
                    if !self.eat(b',') {
                        return Err("Expected comma".into());
                    }
                }
                Ok(Value::Array(a))
            }
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(format!("Invalid JSON at byte {}", self.i)),
        }
    }
    fn literal(&mut self, expected: &[u8], v: Value) -> Result<Value> {
        if self.b.get(self.i..self.i + expected.len()) == Some(expected) {
            self.i += expected.len();
            Ok(v)
        } else {
            Err("Invalid JSON literal".into())
        }
    }
    fn number(&mut self) -> Result<Value> {
        let start = self.i;
        if self.b.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        match self.b.get(self.i) {
            Some(b'0') => self.i += 1,
            Some(b'1'..=b'9') => {
                self.i += 1;
                while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                    self.i += 1;
                }
            }
            _ => return Err("Invalid number".into()),
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            let n = self.i;
            while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
            if self.i == n {
                return Err("Missing fractional digits".into());
            }
        }
        if self.b.get(self.i).is_some_and(|b| b"eE".contains(b)) {
            self.i += 1;
            if self.b.get(self.i).is_some_and(|b| b"+-".contains(b)) {
                self.i += 1;
            }
            let n = self.i;
            while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
            if self.i == n {
                return Err("Missing exponent".into());
            }
        }
        Ok(Value::Number(
            String::from_utf8_lossy(&self.b[start..self.i]).into(),
        ))
    }
    fn hex4(&mut self) -> Result<u16> {
        let end = self.i + 4;
        let s = self.b.get(self.i..end).ok_or("Short Unicode escape")?;
        let s = std::str::from_utf8(s).map_err(|_| "Invalid Unicode escape")?;
        let n = u16::from_str_radix(s, 16).map_err(|_| "Invalid Unicode escape")?;
        self.i = end;
        Ok(n)
    }
    fn string(&mut self) -> Result<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return Err("Expected string".into());
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let b = *self.b.get(self.i).ok_or("Unterminated string")?;
            self.i += 1;
            match b {
                b'"' => return String::from_utf8(out).map_err(|_| "Invalid UTF-8".into()),
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or("Short escape")?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'u' => {
                            let a = self.hex4()?;
                            let mut n = u32::from(a);
                            if (0xD800..=0xDBFF).contains(&a) {
                                if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return Err("Unpaired surrogate".into());
                                }
                                self.i += 2;
                                let b = self.hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&b) {
                                    return Err("Unpaired surrogate".into());
                                }
                                n = 0x10000 + ((n - 0xD800) << 10) + (u32::from(b) - 0xDC00);
                            }
                            let c = char::from_u32(n).ok_or("Invalid Unicode scalar")?;
                            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => return Err("Invalid string escape".into()),
                    }
                }
                0..=31 => return Err("Control character in string".into()),
                _ => out.push(b),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_ids_and_unicode() {
        let v = parse(r#"{"id":18446744073709551615,"s":"\uD83C\uDF19 à"}"#).unwrap();
        assert_eq!(v.get("id").u64(), Some(u64::MAX));
        assert_eq!(v.get("s").str(), "🌙 à");
        assert_eq!(parse(&v.stringify()).unwrap(), v);
    }
    #[test]
    fn rejects_malformed_documents() {
        for s in [
            "[1,]",
            "{\"a\":1,\"a\":2}",
            "01",
            "1.",
            "[1] false",
            "\"\\uD800\"",
            "NaN",
            "{\"x\":}",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }
    #[test]
    fn rejects_recursive_input() {
        assert!(parse(&format!("{}0{}", "[".repeat(100), "]".repeat(100))).is_err());
    }
}
