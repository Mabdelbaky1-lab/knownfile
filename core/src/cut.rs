//! Cutting texts. Small tools of our own, because the ones of the library make the module for the page a third larger.

/// The parts of a text between the signs for which `at` says yes (ASCII only).
pub struct Parts<'a> {
    rest: Option<&'a str>,
    at: fn(u8) -> bool,
}

pub fn split(text: &str, at: fn(u8) -> bool) -> Parts<'_> {
    Parts { rest: Some(text), at }
}
pub fn tabs(text: &str) -> Parts<'_> {
    split(text, |c| c == b'\t')
}

impl<'a> Iterator for Parts<'a> {
    type Item = &'a str;
    #[inline(never)]
    fn next(&mut self) -> Option<&'a str> {
        let s = self.rest?;
        for (i, c) in s.bytes().enumerate() {
            if (self.at)(c) {
                self.rest = s.get(i + 1..);
                return s.get(..i);
            }
        }
        self.rest = None;
        Some(s)
    }
}

/// What stands before and behind the last `c`.
#[inline(never)]
pub fn last(text: &str, c: u8) -> Option<(&str, &str)> {
    let i = text.bytes().rposition(|x| x == c)?;
    Some((text.get(..i)?, text.get(i + 1..)?))
}

/// Without the signs at the end for which `bad` says yes.
#[inline(never)]
pub fn trim_end(mut s: &str, bad: fn(char) -> bool) -> &str {
    while let Some(c) = s.chars().next_back().filter(|c| bad(*c)) {
        s = s.get(..s.len() - c.len_utf8()).unwrap_or("");
    }
    s
}

/// The same at both ends.
#[inline(never)]
pub fn trim(s: &str, bad: fn(char) -> bool) -> &str {
    let mut s = trim_end(s, bad);
    while let Some(c) = s.chars().next().filter(|c| bad(*c)) {
        s = s.get(c.len_utf8()..).unwrap_or("");
    }
    s
}

pub fn blank(c: char) -> bool {
    c.is_whitespace()
}
