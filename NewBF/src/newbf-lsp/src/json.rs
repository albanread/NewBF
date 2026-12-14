//! JSON: as much of it as the protocol needs.

use std::fmt::Write;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Json {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Json>),
    /// In the order they were written.
    Map(Vec<(String, Json)>),
}

/// How deep lists and maps may be in one another.
const DEEPEST: u32 = 128;

impl Json {
    pub fn read(text: &str) -> Result<Json, String> {
        let mut r = Reader { b: text.as_bytes(), text, i: 0 };
        let v = r.value(0)?;
        r.blanks();
        if r.i < r.b.len() { Err(format!("more text at {}", r.i)) } else { Ok(v) }
    }

    /// What `key` is; nothing is `Null`.
    pub fn at(&self, key: &str) -> &Json {
        const NULL: &Json = &Json::Null;
        match self {
            Json::Map(m) => m.iter().find(|(k, _)| k == key).map_or(NULL, |(_, v)| v),
            _ => NULL,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<u32> {
        match self {
            Json::Num(n) if *n >= 0.0 && *n <= f64::from(u32::MAX) => Some(*n as u32),
            _ => None,
        }
    }

    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(l) => l,
            _ => &[],
        }
    }

    pub fn is_null(&self) -> bool {
        *self == Json::Null
    }

    pub fn is_true(&self) -> bool {
        *self == Json::Bool(true)
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            // (JSON has no word for the others.)
            Json::Num(n) if !n.is_finite() => out.push_str("null"),
            Json::Num(n) => {
                let _ = write!(out, "{n}");
            }
            Json::Str(s) => quote(s, out),
            Json::List(l) => {
                out.push('[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Json::Map(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    quote(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

impl From<&str> for Json {
    fn from(s: &str) -> Json {
        Json::Str(s.to_string())
    }
}

impl From<String> for Json {
    fn from(s: String) -> Json {
        Json::Str(s)
    }
}

impl From<bool> for Json {
    fn from(b: bool) -> Json {
        Json::Bool(b)
    }
}

impl From<u32> for Json {
    fn from(n: u32) -> Json {
        Json::Num(f64::from(n))
    }
}

impl From<usize> for Json {
    fn from(n: usize) -> Json {
        Json::Num(n as f64)
    }
}

impl From<Vec<Json>> for Json {
    fn from(l: Vec<Json>) -> Json {
        Json::List(l)
    }
}

/// `map([("a", 1.into())])`
pub fn map<const N: usize>(of: [(&str, Json); N]) -> Json {
    Json::Map(of.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // (Two that a line of JavaScript ends at.)
            c if c < ' ' || matches!(c, '\u{7f}' | '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Reader<'a> {
    b: &'a [u8],
    text: &'a str,
    i: usize,
}

impl Reader<'_> {
    fn blanks(&mut self) {
        while self.b.get(self.i).is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn fail<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} at {}", self.i))
    }

    fn value(&mut self, deep: u32) -> Result<Json, String> {
        self.blanks();
        if deep > DEEPEST {
            return self.fail("too deep");
        }
        match self.b.get(self.i) {
            None => self.fail("the text ends"),
            Some(b'"') => self.string().map(Json::Str),
            Some(b'[') => {
                self.i += 1;
                let mut all = Vec::new();
                if self.closes(b']') {
                    return Ok(Json::List(all));
                }
                loop {
                    all.push(self.value(deep + 1)?);
                    if !self.more(b']')? {
                        return Ok(Json::List(all));
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut all = Vec::new();
                if self.closes(b'}') {
                    return Ok(Json::Map(all));
                }
                loop {
                    self.blanks();
                    if self.b.get(self.i) != Some(&b'"') {
                        return self.fail("a name is missing");
                    }
                    let k = self.string()?;
                    self.blanks();
                    if self.b.get(self.i) != Some(&b':') {
                        return self.fail("`:` is missing");
                    }
                    self.i += 1;
                    all.push((k, self.value(deep + 1)?));
                    if !self.more(b'}')? {
                        return Ok(Json::Map(all));
                    }
                }
            }
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => {
                for (word, v) in [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))] {
                    if self.b[self.i..].starts_with(word.as_bytes()) {
                        self.i += word.len();
                        return Ok(v);
                    }
                }
                self.fail("no value")
            }
        }
    }

    fn closes(&mut self, with: u8) -> bool {
        self.blanks();
        let yes = self.b.get(self.i) == Some(&with);
        self.i += usize::from(yes);
        yes
    }

    /// `,`, or the end.
    fn more(&mut self, end: u8) -> Result<bool, String> {
        self.blanks();
        match self.b.get(self.i) {
            Some(b',') => {
                self.i += 1;
                Ok(true)
            }
            Some(c) if *c == end => {
                self.i += 1;
                Ok(false)
            }
            _ => self.fail("`,` is missing"),
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let from = self.i;
        let digits = |r: &mut Self| {
            let from = r.i;
            while r.b.get(r.i).is_some_and(u8::is_ascii_digit) {
                r.i += 1;
            }
            r.i > from
        };
        if self.b[self.i] == b'-' {
            self.i += 1;
        }
        let zero = self.b.get(self.i) == Some(&b'0');
        let first = self.i;
        if !digits(self) || zero && self.i > first + 1 {
            return self.fail("no number");
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            if !digits(self) {
                return self.fail("no number");
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if !digits(self) {
                return self.fail("no number");
            }
        }
        self.text[from..self.i].parse().map(Json::Num).or_else(|_| self.fail("no number"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let from = self.i;
            while self.b.get(self.i).is_some_and(|c| !matches!(c, b'"' | b'\\' | 0..=0x1f)) {
                self.i += 1;
            }
            out.push_str(&self.text[from..self.i]);
            match self.b.get(self.i) {
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    let c = self.b.get(self.i + 1).copied();
                    self.i += 2;
                    match c {
                        Some(b'n') => out.push('\n'),
                        Some(b't') => out.push('\t'),
                        Some(b'r') => out.push('\r'),
                        Some(b'b') => out.push('\u{8}'),
                        Some(b'f') => out.push('\u{c}'),
                        Some(c @ (b'"' | b'\\' | b'/')) => out.push(c as char),
                        Some(b'u') => {
                            let a = self.hex()?;
                            // (Two of them are one character past the first 65536.)
                            let c = if (0xd800..0xdc00).contains(&a) && self.b[self.i..].starts_with(b"\\u") {
                                let here = self.i;
                                self.i += 2;
                                let b = self.hex()?;
                                if (0xdc00..0xe000).contains(&b) {
                                    0x10000 + ((a - 0xd800) << 10) + (b - 0xdc00)
                                } else {
                                    self.i = here;
                                    a
                                }
                            } else {
                                a
                            };
                            // (Half of a pair alone is no character.)
                            out.push(char::from_u32(c).unwrap_or('\u{fffd}'));
                        }
                        _ => return self.fail("no such escape"),
                    }
                }
                _ => return self.fail("a string does not end"),
            }
        }
    }

    fn hex(&mut self) -> Result<u32, String> {
        let four = self.text.get(self.i..self.i + 4).filter(|t| t.bytes().all(|c| c.is_ascii_hexdigit()));
        match four.and_then(|t| u32::from_str_radix(t, 16).ok()) {
            Some(n) => {
                self.i += 4;
                Ok(n)
            }
            None => self.fail("four digits are missing"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> String {
        match Json::read(s) {
            Ok(Json::Str(s)) => s,
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn what_is_read_is_written() {
        let src = r#"{"a":[1,-2.5,true,false,null],"b":{"c":""},"d":"x"}"#;
        assert_eq!(Json::read(src).unwrap().to_string(), src);
        assert_eq!(Json::read(" [ ] ").unwrap().to_string(), "[]");
        assert_eq!(Json::read("{ }\n").unwrap().to_string(), "{}");
        let v = Json::read(src).unwrap();
        assert_eq!(v.at("a").list()[0].num(), Some(1));
        assert_eq!(v.at("d").str(), Some("x"));
        assert!(v.at("nothing").at("at all").is_null());
    }

    #[test]
    fn escapes() {
        assert_eq!(text(r#""\"\\\/\b\f\n\r\t""#), "\"\\/\u{8}\u{c}\n\r\t");
        assert_eq!(text(r#""\u00e9\u0041""#), "éA");
        let s = "a\"b\\c\nd\te\u{1}é\u{2028}😀";
        assert_eq!(text(&Json::from(s).to_string()), s);
        assert!(Json::from("a\nb\u{1}").to_string().is_ascii());
    }

    #[test]
    fn pairs_of_escapes() {
        assert_eq!(text(r#""\ud83d\ude00""#), "😀");
        assert_eq!(text(r#""\ud83d\ude00x\ud83d""#), "😀x\u{fffd}");
        assert_eq!(text(r#""\ud83d\u0041""#), "\u{fffd}A");
        assert_eq!(text(r#""\ude00""#), "\u{fffd}");
        assert_eq!(text("\"😀\""), "😀");
    }

    #[test]
    fn numbers() {
        for (s, n) in [("0", 0.0), ("-0", 0.0), ("12", 12.0), ("1e3", 1000.0), ("-1.5E-1", -0.15), ("4294967296", 4294967296.0)] {
            assert_eq!(Json::read(s), Ok(Json::Num(n)), "{s}");
        }
        for s in ["01", "1.", ".5", "+1", "-", "1e", "0x1", "NaN", "1 2"] {
            assert!(Json::read(s).is_err(), "{s}");
        }
        assert_eq!(Json::Num(3.0).to_string(), "3");
        assert_eq!(Json::Num(0.5).to_string(), "0.5");
        assert_eq!(Json::Num(f64::NAN).to_string(), "null");
        assert_eq!(Json::Num(-1.0).num(), None);
        assert_eq!(Json::Num(1e12).num(), None);
    }

    #[test]
    fn what_is_no_json() {
        for s in ["", "[", "[1", "[1,", "[1,]", "{\"a\"}", "{\"a\":}", "{a:1}", "{\"a\":1,}", "\"", "\"\\x\"", "\"\\u12\"", "\"a\nb\"", "nul", "[1] 2", "\"\\u00é\""] {
            assert!(Json::read(s).is_err(), "{s:?}");
        }
    }

    #[test]
    fn too_deep_is_refused() {
        let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(Json::read(&deep(100)).is_ok());
        assert!(Json::read(&deep(1_000_000)).is_err_and(|e| e.starts_with("too deep")));
        assert!(Json::read(&"{\"a\":".repeat(1_000_000)).is_err_and(|e| e.starts_with("too deep")));
    }
}
