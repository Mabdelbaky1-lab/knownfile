//! A small, strict reader and writer for JSON. Whole numbers only: a fraction or an exponent is cut off.

use alloc::{borrow::ToOwned, string::String, vec::Vec};
#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(i64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

/// Deeper than this is not read: a page of brackets must not break the module.
const DEEPEST: u32 = 64;

impl J {
    /// The field of an object. `Null` if there is none. The last one counts if a name comes twice, as in a browser.
    pub fn get(&self, key: &str) -> &J {
        match self {
            J::Obj(o) => o.iter().rev().find(|f| f.0 == key).map_or(&J::Null, |(_, v)| v),
            _ => &J::Null,
        }
    }
    pub fn has(&self, key: &str) -> bool {
        matches!(self, J::Obj(o) if o.iter().any(|(k, _)| k == key))
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    /// The text, or an empty one.
    pub fn str(&self) -> &str {
        self.text().unwrap_or("")
    }
    pub fn num(&self) -> Option<i64> {
        match self {
            J::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn yes(&self) -> bool {
        *self == J::Bool(true)
    }
    pub fn list(&self) -> &[J] {
        match self {
            J::Arr(a) => a,
            _ => &[],
        }
    }
    pub fn is_null(&self) -> bool {
        *self == J::Null
    }

    pub fn write(&self) -> String {
        let mut s = String::new();
        self.put(&mut s);
        s
    }

    fn put(&self, out: &mut String) {
        match self {
            J::Null => out.push_str("null"),
            J::Bool(true) => out.push_str("true"),
            J::Bool(false) => out.push_str("false"),
            J::Num(n) => put_number(*n, out),
            J::Str(s) => put_text(s, out),
            J::Arr(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    x.put(out);
                }
                out.push(']');
            }
            J::Obj(o) => {
                out.push('{');
                for (i, (k, x)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    put_text(k, out);
                    out.push(':');
                    x.put(out);
                }
                out.push('}');
            }
        }
    }
}

/// Builds an object, field by field.
#[derive(Default)]
pub struct Fields(Vec<(String, J)>);

impl Fields {
    #[inline(never)]
    pub fn put(&mut self, key: &str, v: J) -> &mut Self {
        self.0.push((key.to_owned(), v));
        self
    }
    #[inline(never)]
    pub fn texts(&mut self, all: &[(&str, &str)]) -> &mut Self {
        for (key, v) in all {
            self.put(key, J::Str((*v).to_owned()));
        }
        self
    }
    #[inline(never)]
    pub fn nums(&mut self, all: &[(&str, i64)]) -> &mut Self {
        for (key, v) in all {
            self.put(key, J::Num(*v));
        }
        self
    }
    pub fn yes(&mut self, key: &str, v: bool) -> &mut Self {
        self.put(key, J::Bool(v))
    }
    pub fn done(&mut self) -> J {
        J::Obj(core::mem::take(&mut self.0))
    }
}

/// An object of texts.
pub fn texts(all: &[(&str, &str)]) -> J {
    Fields::default().texts(all).done()
}

/// Texts one after the other.
#[inline(never)]
pub fn cat(parts: &[&str]) -> String {
    let mut s = String::new();
    for p in parts {
        s.push_str(p);
    }
    s
}

fn put_number(n: i64, out: &mut String) {
    if n < 0 {
        out.push('-');
    }
    let n = n.unsigned_abs();
    let mut place = 10_000_000_000_000_000_000u64;
    while place > 1 && n < place {
        place /= 10;
    }
    while place > 0 {
        out.push(digit(n / place % 10));
        place /= 10;
    }
}

/// 0-9, a-f
fn digit(n: u64) -> char {
    char::from_digit(n as u32 & 15, 16).unwrap_or('0')
}

fn put_text(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            // "<" too, so that nobody closes a <script> by accident; the turning signs, so that a terminal stays in order.
            '\0'..='\x1f' | '\x7f'..='\u{9f}' | '<' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                let n = u64::from(c as u32);
                out.push_str("\\u");
                for shift in [12, 8, 4, 0] {
                    out.push(digit(n >> shift));
                }
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

/// The whole text must be one JSON value.
pub fn read(text: &str) -> Option<J> {
    let mut r = Reader { t: text.as_bytes(), text, at: 0 };
    let v = r.value(0)?;
    r.gap();
    (r.at == r.t.len()).then_some(v)
}

struct Reader<'a> {
    t: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn gap(&mut self) {
        while matches!(self.t.get(self.at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }
    fn next(&mut self, c: u8) -> bool {
        self.gap();
        let hit = self.t.get(self.at) == Some(&c);
        self.at += usize::from(hit);
        hit
    }
    fn word(&mut self, w: &str, v: J) -> Option<J> {
        self.t.get(self.at..).is_some_and(|t| t.starts_with(w.as_bytes())).then(|| {
            self.at += w.len();
            v
        })
    }

    fn value(&mut self, deep: u32) -> Option<J> {
        if deep > DEEPEST {
            return None;
        }
        self.gap();
        match *self.t.get(self.at)? {
            b'n' => self.word("null", J::Null),
            b't' => self.word("true", J::Bool(true)),
            b'f' => self.word("false", J::Bool(false)),
            b'"' => self.string().map(J::Str),
            b'[' => {
                self.at += 1;
                let mut a = Vec::new();
                if self.next(b']') {
                    return Some(J::Arr(a));
                }
                loop {
                    a.push(self.value(deep + 1)?);
                    if self.next(b']') {
                        return Some(J::Arr(a));
                    }
                    if !self.next(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut o = Vec::new();
                if self.next(b'}') {
                    return Some(J::Obj(o));
                }
                loop {
                    self.gap();
                    let k = self.string()?;
                    if !self.next(b':') {
                        return None;
                    }
                    o.push((k, self.value(deep + 1)?));
                    if self.next(b'}') {
                        return Some(J::Obj(o));
                    }
                    if !self.next(b',') {
                        return None;
                    }
                }
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn digits(&mut self) -> Option<i64> {
        let start = self.at;
        let mut n = 0i64;
        while let Some(c @ b'0'..=b'9') = self.t.get(self.at) {
            n = n.saturating_mul(10).saturating_add(i64::from(c - b'0'));
            self.at += 1;
        }
        (self.at > start).then_some(n)
    }

    fn number(&mut self) -> Option<J> {
        let minus = self.t.get(self.at) == Some(&b'-');
        self.at += usize::from(minus);
        let first = self.at;
        let n = self.digits()?;
        if self.at - first > 1 && self.t.get(first) == Some(&b'0') {
            return None;
        }
        if self.t.get(self.at) == Some(&b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.t.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += usize::from(matches!(self.t.get(self.at), Some(b'+' | b'-')));
            self.digits()?;
        }
        Some(J::Num(if minus { -n } else { n }))
    }

    fn four(&mut self) -> Option<u32> {
        let mut n = 0;
        for _ in 0..4 {
            let c = *self.t.get(self.at)?;
            n = n * 16 + (c as char).to_digit(16)?;
            self.at += 1;
        }
        Some(n)
    }

    fn string(&mut self) -> Option<String> {
        if self.t.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut s = String::new();
        loop {
            let start = self.at;
            while !matches!(self.t.get(self.at)?, b'"' | b'\\' | 0..=0x1f) {
                self.at += 1;
            }
            s.push_str(self.text.get(start..self.at)?);
            let c = *self.t.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => return Some(s),
                b'\\' => {
                    let e = *self.t.get(self.at)?;
                    self.at += 1;
                    s.push(match e {
                        b'"' | b'\\' | b'/' => e as char,
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut n = self.four()?;
                            if (0xd800..0xdc00).contains(&n) && self.t.get(self.at..).is_some_and(|t| t.starts_with(b"\\u")) {
                                let back = self.at;
                                self.at += 2;
                                let low = self.four()?;
                                if (0xdc00..0xe000).contains(&low) {
                                    n = 0x10000 + ((n - 0xd800) << 10) + (low - 0xdc00);
                                } else {
                                    self.at = back;
                                }
                            }
                            char::from_u32(n).unwrap_or('\u{fffd}') // half a pair
                        }
                        _ => return None,
                    });
                }
                _ => return None, // a bare control sign
            }
        }
    }
}
