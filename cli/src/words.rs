//! The texts. They stand only in words.js, the file that the page uses too; it is packed into the program and read here at the start.
//! The reader knows plain values only: '...' or "..." strings, numbers, lists, objects, comments. That is also all of JSON, so GitHub's answers go through it too.

use std::fmt::Write;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Bool(bool),
    Null,
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// `get("known.s.0")`: by name in an object, by number in a list.
    pub fn get(&self, path: &str) -> Option<&Value> {
        path.split('.').try_fold(self, |v, k| match v {
            Value::Object(o) => o.iter().find(|(name, _)| name == k).map(|(_, v)| v),
            Value::List(l) => l.get(k.parse::<usize>().ok()?),
            _ => None,
        })
    }
    pub fn text(&self, path: &str) -> Option<&str> {
        match self.get(path)? {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn number(&self, path: &str) -> Option<f64> {
        match self.get(path)? {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }
    pub fn list(&self, path: &str) -> &[Value] {
        match self.get(path) {
            Some(Value::List(l)) => l,
            _ => &[],
        }
    }
    fn each_text(&mut self, change: &impl Fn(&mut String)) {
        match self {
            Value::Text(s) => change(s),
            Value::List(l) => l.iter_mut().for_each(|v| v.each_text(change)),
            Value::Object(o) => o.iter_mut().for_each(|(_, v)| v.each_text(change)),
            _ => {}
        }
    }
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}

/// Deeper than any honest answer. Without a limit a made-up answer could use up the stack.
const DEEPEST: usize = 64;

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.s[self.at..].chars().next()
    }
    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }
    fn space(&mut self) {
        loop {
            let rest = &self.s[self.at..];
            let trimmed = rest.trim_start();
            self.at += rest.len() - trimmed.len();
            if !trimmed.starts_with("//") {
                return;
            }
            self.at += trimmed.find('\n').unwrap_or(trimmed.len());
        }
    }
    fn eat(&mut self, c: char) -> bool {
        self.space();
        let yes = self.peek() == Some(c);
        if yes {
            self.at += c.len_utf8();
        }
        yes
    }
    fn word(&mut self) -> &str {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || "_+-.".contains(c)) {
            self.at += 1;
        }
        &self.s[from..self.at]
    }
    fn quoted(&mut self) -> Option<String> {
        let quote = self.next().filter(|c| matches!(c, '\'' | '"'))?;
        let mut out = String::new();
        loop {
            match self.next()? {
                c if c == quote => return Some(out),
                '\\' => match self.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let mut unit = self.four()?;
                        if (0xd800..0xdc00).contains(&unit) && self.s[self.at..].starts_with("\\u") {
                            let before = self.at;
                            self.at += 2;
                            let low = self.four()?;
                            if (0xdc00..0xe000).contains(&low) {
                                unit = 0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
                            } else {
                                self.at = before;
                            }
                        }
                        out.push(char::from_u32(unit).unwrap_or('\u{fffd}'));
                    }
                    c => out.push(c),
                },
                c => out.push(c),
            }
        }
    }
    fn four(&mut self) -> Option<u32> {
        let h = self.s.get(self.at..self.at + 4)?;
        self.at += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > DEEPEST {
            return None;
        }
        self.space();
        match self.peek()? {
            '\'' | '"' => self.quoted().map(Value::Text),
            '[' => {
                self.at += 1;
                let mut l = Vec::new();
                while !self.eat(']') {
                    l.push(self.value(depth + 1)?);
                    if !self.eat(',') {
                        return self.eat(']').then_some(Value::List(l));
                    }
                }
                Some(Value::List(l))
            }
            '{' => {
                self.at += 1;
                let mut o = Vec::new();
                while !self.eat('}') {
                    let key = if matches!(self.peek()?, '\'' | '"') { self.quoted()? } else { self.word().to_string() };
                    if key.is_empty() || !self.eat(':') {
                        return None;
                    }
                    o.push((key, self.value(depth + 1)?));
                    if !self.eat(',') {
                        return self.eat('}').then_some(Value::Object(o));
                    }
                }
                Some(Value::Object(o))
            }
            _ => match self.word() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                "null" => Some(Value::Null),
                w => w.parse().ok().map(Value::Number),
            },
        }
    }
}

/// JSON, nothing before or after it.
pub fn json(s: &str) -> Option<Value> {
    let mut r = Reader { s, at: 0 };
    let v = r.value(0)?;
    r.space();
    (r.at == s.len()).then_some(v)
}

/// `const NAME = {...}` in a piece of JavaScript.
fn constant(source: &str, name: &str) -> Option<Value> {
    let start = format!("const {name} = ");
    let at = if source.starts_with(&start) { 0 } else { source.find(&format!("\n{start}"))? + 1 };
    Reader { s: source, at: at + start.len() }.value(0)
}

fn all() -> &'static (Value, Value) {
    static ALL: OnceLock<(Value, Value)> = OnceLock::new();
    ALL.get_or_init(|| {
        let source = include_str!("../../words.js");
        let name = constant(source, "NAME").expect("words.js: NAME");
        let mut words = constant(source, "W").expect("words.js: W");
        let both = name.text("both").expect("words.js: NAME.both").to_string();
        words.each_text(&|s| *s = s.replace("{app}", &both));
        (name, words)
    })
}

/// Both names, always together.
pub fn name() -> &'static str {
    all().0.text("both").unwrap()
}

/// The texts of one language.
#[derive(Clone, Copy)]
pub struct Words {
    pub arabic: bool,
    texts: &'static Value,
}

impl Words {
    pub fn new(arabic: bool) -> Words {
        Words { arabic, texts: all().1.get(if arabic { "ar" } else { "en" }).expect("words.js: language") }
    }
    pub fn has(&self, key: &str) -> bool {
        self.texts.text(key).is_some()
    }
    /// A key that is not there is a mistake of ours. Then the key itself is shown, and the tests stop on it.
    pub fn get(&self, key: &str) -> &'static str {
        self.texts.text(key).unwrap_or_else(|| {
            debug_assert!(false, "words.js has no text {key}");
            "?"
        })
    }
    pub fn list(&self, key: &str) -> Vec<&'static str> {
        self.texts.list(key).iter().filter_map(|v| if let Value::Text(s) = v { Some(s.as_str()) } else { None }).collect()
    }
    /// 2026-11-07 becomes 7 November 2026. What is not a day stays as it is.
    pub fn day(&self, day: &str) -> String {
        let part = |a: usize, b: usize| day.get(a..b).and_then(|p| p.parse::<usize>().ok());
        match (day.get(..4), part(5, 7), part(8, 10)) {
            (Some(y), Some(m @ 1..=12), Some(d)) => format!("{d} {} {y}", self.list("cmd.months")[m - 1]),
            _ => day.to_string(),
        }
    }
    /// 497905 becomes 497,905, in both languages.
    pub fn number(&self, n: u64) -> String {
        let s = n.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
    /// As the page writes it: 86 MB, 1.6 MB, 79 bytes.
    pub fn size(&self, bytes: u64) -> String {
        let (mut n, mut i) = (bytes as f64, 0);
        while n >= 1000.0 && i < 3 {
            n /= 1000.0;
            i += 1;
        }
        let digits = if i > 0 && n < 10.0 { 1 } else { 0 };
        format!("{n:.digits$} {}", self.list("bytes")[i])
    }
}

/// One text for JSON.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            // also the signs that turn the reading direction, so that no terminal obeys them
            c if c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}') => {
                write!(out, "\\u{:04x}", c as u32).unwrap()
            }
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words() {
        for arabic in [false, true] {
            let w = Words::new(arabic);
            assert!(w.get("known.h").contains("{p}"));
            assert_eq!(w.list("withdrawn.s").len(), 3);
            assert_eq!(w.list("cmd.months").len(), 12);
            assert!(w.get("title").contains("KnownFile") && w.get("title").contains("ملف معروف"));
        }
        assert_eq!(Words::new(false).day("2026-11-07"), "7 November 2026");
        assert_eq!(Words::new(true).day("2026-11-07"), "7 نوفمبر 2026");
        assert_eq!(Words::new(false).day("soon"), "soon");
        assert_eq!(Words::new(false).number(497905), "497,905");
        assert_eq!((Words::new(false).size(79), Words::new(false).size(1_632_000), Words::new(false).size(85_862_931)), ("79 bytes".into(), "1.6 MB".into(), "86 MB".into()));
    }

    #[test]
    fn json_values() {
        let v = json(r#" {"a": [1, -2.5e1, true, null, "x\"\u00e9\ud83d\ude00\n"], "b": {"c": "d"}, "e": []} "#).unwrap();
        assert_eq!(v.number("a.1"), Some(-25.0));
        assert_eq!(v.text("a.4"), Some("x\"é😀\n"));
        assert_eq!(v.text("b.c"), Some("d"));
        assert!(v.list("e").is_empty());
        for broken in ["", "{", "[1", "{\"a\"}", "[1] x", "\"open", "[1 2]", "{\"a\": tru}", "\"\\u12\"", "\"\\uzzzz\""] {
            assert_eq!(json(broken), None, "{broken}");
        }
        assert_eq!(json(&"[".repeat(100_000)), None);
        assert_eq!(quote("a\"\\\n\u{1b}\u{202e}é"), r#""a\"\\\n\u001b\u202eé""#);
    }
}
