//! A small reader for JSON: Scoop writes its entries in it. Never panics on bad text.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, k: &str) -> &Json {
        match self {
            Json::Obj(v) => v.iter().find(|(n, _)| n == k).map_or(&Json::Null, |x| &x.1),
            _ => &Json::Null,
        }
    }
    /// Text of a string or a number, else nothing.
    pub fn text(&self) -> &str {
        match self {
            Json::Str(s) | Json::Num(s) => s,
            _ => "",
        }
    }
    /// A single text or a list of texts.
    pub fn texts(&self) -> Vec<&str> {
        match self {
            Json::Str(s) => vec![s],
            Json::Arr(a) => a.iter().map(Json::text).collect(),
            _ => vec![],
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

pub fn read(s: &str) -> Option<Json> {
    let mut r = Reader { b: s.trim_start_matches('\u{feff}').as_bytes(), i: 0 };
    let v = r.value(0)?;
    r.space();
    (r.i == r.b.len()).then_some(v)
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.b.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let y = self.b.get(self.i) == Some(&c);
        self.i += usize::from(y);
        y
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn value(&mut self, deep: usize) -> Option<Json> {
        if deep > 60 {
            return None;
        }
        self.space();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut o = vec![];
                if self.eat(b'}') {
                    return Some(Json::Obj(o));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    o.push((k, self.value(deep + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Obj(o));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                if self.eat(b']') {
                    return Some(Json::Arr(a));
                }
                loop {
                    a.push(self.value(deep + 1)?);
                    if self.eat(b']') {
                        return Some(Json::Arr(a));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            b'-' | b'0'..=b'9' => {
                let s = self.i;
                while self.b.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e' | b'E')) {
                    self.i += 1;
                }
                Some(Json::Num(String::from_utf8_lossy(&self.b[s..self.i]).into_owned()))
            }
            _ => None,
        }
    }
    fn four(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut o: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&o).into_owned()),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'"' | b'\\' | b'/' => e as char,
                        b'u' => {
                            let mut v = self.four()?;
                            if (0xd800..0xdc00).contains(&v) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let l = self.four()?;
                                v = 0x10000 + ((v - 0xd800) << 10) + (l.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            char::from_u32(v).unwrap_or('\u{fffd}')
                        }
                        _ => return None,
                    };
                    o.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => o.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_refuses() {
        let j = read("\u{feff}{\"a\": [\"x\", 1.5, true, null], \"b\": {\"c\": \"\\u00e4\\ud83d\\ude00\\n\"}}").unwrap();
        assert_eq!(j.get("a").texts(), ["x", "1.5", "", ""]);
        assert_eq!(j.get("b").get("c").text(), "ä😀\n");
        for bad in ["", "{", "{\"a\":}", "[1,]", "\"a", "\"\\u12", "{\"a\":1}x", "tru", &"[".repeat(5000)] {
            assert_eq!(read(bad), None, "{bad:.20}");
        }
    }
}
