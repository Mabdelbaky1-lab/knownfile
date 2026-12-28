//! The list: how its files are written and read. The reader is strict: one bad line, and the whole piece counts as not loaded.

use crate::json::cat;
use crate::name::small;
use crate::sha::is_hex;
use crate::{cut, day};
use alloc::{borrow::ToOwned, string::String, vec::Vec};

/// Signs of a fingerprint in the name of a piece, and signs that the list keeps at all.
pub const PIECE_SIGNS: usize = 3;
pub const KEPT_SIGNS: usize = 32;

/// Marks in field 11. An older entry of another publisher has the same program name.
pub const OTHER_MAKER: &str = "maker";
/// The change that took it off speaks of a harmful program, and no person has read it yet.
pub const SAID_BAD: &str = "said";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// The first 32 signs of the fingerprint.
    pub hash: String,
    /// Empty, `old`, `replaced` or `withdrawn`.
    pub state: String,
    pub day: String,
    pub state_day: String,
    /// The list: `winget`, `cask`, `scoop-Main` ..., `own`, `github`.
    pub src: String,
    pub id: String,
    pub ver: String,
    pub arch: String,
    pub host: String,
    pub name: String,
    /// Empty, `maker` or `said`. See `OTHER_MAKER` and `SAID_BAD`.
    pub mark: String,
    pub file: String,
    /// Address of a public report, only for `withdrawn`.
    pub link: String,
}

fn address(s: &str) -> bool {
    s.len() > 8
        && s.starts_with("https://")
        && s.bytes().all(|c| (0x21..0x7f).contains(&c) && !matches!(c, b'"' | b'\'' | b'<' | b'>' | b'\\' | b'`'))
}

/// Checks the 13 fields of one line of a piece.
fn check(f: &[&str; 13]) -> Result<(), &'static str> {
    let [rest, state, came, state_day, src, id, _, _, _, name, mark, _, link] = *f;
    let state_dated = matches!(state, "replaced" | "withdrawn");
    let dated = |d: &str, needed: bool| if d.is_empty() { !needed } else { day::exact(d) };
    if !is_hex(rest, KEPT_SIGNS - PIECE_SIGNS) {
        Err("fingerprint")
    } else if !state_dated && !matches!(state, "" | "old") {
        Err("state")
    } else if !dated(came, !state.is_empty()) || !dated(state_day, state_dated) {
        Err("day")
    } else if src.is_empty() || !src.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        Err("list")
    } else if id.is_empty() && name.is_empty() {
        Err("name")
    } else if !matches!(mark, "" | OTHER_MAKER | SAID_BAD) {
        Err("mark")
    } else if (state == "withdrawn" || !link.is_empty()) && !address(link) {
        // "Do not open" may only stand where a public report exists. The page makes a link of it, so nothing but https.
        Err("report")
    } else {
        Ok(())
    }
}

impl Entry {
    /// The line for this entry, without the line feed. It is read again before it is given out.
    pub fn line(&self) -> Result<String, &'static str> {
        if !is_hex(&self.hash, KEPT_SIGNS) {
            return Err("fingerprint");
        }
        let f = [
            self.hash.get(PIECE_SIGNS..).unwrap_or(""),
            &self.state,
            &self.day,
            &self.state_day,
            &self.src,
            &self.id,
            &self.ver,
            &self.arch,
            &self.host,
            &self.name,
            &self.mark,
            &self.file,
            &self.link,
        ];
        if f.iter().any(|x| x.chars().any(char::is_control)) {
            return Err("control sign");
        }
        check(&f)?;
        Ok(f.join("\t"))
    }
}

/// A line of a piece as it was read: the first signs, which stand in the name of the piece, and the 13 fields.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub which: &'a str,
    pub f: [&'a str; 13],
}

impl<'a> Line<'a> {
    pub fn state(&self) -> &'a str {
        self.f[1]
    }
    pub fn day(&self) -> &'a str {
        self.f[2]
    }
    pub fn src(&self) -> &'a str {
        self.f[4]
    }
    /// The program. Lists without such a name have their own short one.
    pub fn name(&self) -> &'a str {
        if self.f[9].is_empty() {
            self.f[5]
        } else {
            self.f[9]
        }
    }
    pub fn mark(&self) -> &'a str {
        self.f[10]
    }
    pub fn file(&self) -> &'a str {
        self.f[11]
    }
    /// The same place in the same list, whatever file lies there.
    pub fn same_place(&self, other: &Line) -> bool {
        self.f[4..7] == other.f[4..7]
    }

    pub fn entry(&self) -> Entry {
        let [rest, state, day, state_day, src, id, ver, arch, host, name, mark, file, link] = self.f.map(str::to_owned);
        Entry { hash: cat(&[self.which, &rest]), state, day, state_day, src, id, ver, arch, host, name, mark, file, link }
    }

    /// Where anybody can read this entry. Empty if there is no such page.
    pub fn url(&self) -> String {
        self.page().unwrap_or_default()
    }

    fn page(&self) -> Option<String> {
        let id = encode(self.f[5])?;
        let (before, after) = match self.src() {
            "winget" if self.state().is_empty() => {
                let first = encode(&small(self.f[5].get(..1)?))?;
                let mut s = cat(&["https://github.com/microsoft/winget-pkgs/tree/master/manifests/", &first]);
                for part in cut::split(self.f[5], |c| c == b'.').chain([self.f[6]]) {
                    s.push('/');
                    s.push_str(&encode(part)?);
                }
                return Some(s);
            }
            "cask" => ("https://formulae.brew.sh/cask/", ""),
            "scoop-Games" => ("https://github.com/Calinou/scoop-games/blob/master/bucket/", ".json"),
            "github" => return Some(cat(&["https://github.com/", &crate::github::repo_of(self.f[5])?, "/releases"])),
            src => {
                let bucket = src.strip_prefix("scoop-")?;
                return Some(cat(&["https://github.com/ScoopInstaller/", bucket, "/blob/master/bucket/", &id, ".json"]));
            }
        };
        Some(cat(&[before, &id, after]))
    }
}

/// One part of an address. Nothing for an empty one and for `.` and `..`, which would lead somewhere else.
fn encode(part: &str) -> Option<String> {
    let mut s = String::new();
    for c in part.bytes() {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')') {
            s.push(c as char);
        } else {
            s.push('%');
            s.push_str(&crate::sha::hex(&[c]));
        }
    }
    (!matches!(part, "" | "." | "..")).then_some(s)
}

/// First line `#knownfile 1 <which> <day> <lines> <edition>`, then exactly that many lines, each with a line feed at its end.
/// The edition tells two lists of one day apart; `now.json` names it too. A list may do without.
/// Gives day, edition and the first `width` fields of all lines, one after the other. Further fields are left alone, so that the form can grow.
fn body<'a>(text: &'a str, which: &str, width: usize) -> Result<([&'a str; 2], Vec<&'a str>), &'static str> {
    if text.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\n')) {
        return Err("control sign");
    }
    let mut lines = cut::split(text.strip_suffix("\n").ok_or("cut off")?, |c| c == b'\n');
    let mut head = cut::split(lines.next().unwrap_or(""), |c| c == b' ');
    if head.next() != Some("#knownfile") || head.next() != Some("1") {
        return Err("another form");
    }
    if head.next() != Some(which) {
        return Err("another piece");
    }
    let day = head.next().filter(|d| day::exact(d)).ok_or("day")?;
    let mut count = head.next().and_then(crate::json::read).and_then(|n| n.num()).ok_or("first line")?;
    let edition = head.next().unwrap_or("");
    if head.next().is_some() || !(edition.is_empty() || is_hex(edition, 8)) {
        return Err("first line");
    }
    let mut all = Vec::new();
    for line in lines {
        count -= 1;
        let mut parts = cut::tabs(line);
        for _ in 0..width {
            all.push(parts.next().ok_or("too few fields")?);
        }
    }
    if count != 0 {
        return Err("number of lines");
    }
    Ok(([day, edition], all))
}

pub struct Piece<'a> {
    pub day: &'a str,
    pub edition: &'a str,
    lines: Vec<Line<'a>>,
}

/// Reads `p/<which>.txt`.
pub fn read_piece<'a>(text: &'a str, which: &'a str) -> Result<Piece<'a>, &'static str> {
    if !is_hex(which, PIECE_SIGNS) {
        return Err("name of the piece");
    }
    let ([day, edition], all) = body(text, which, 13)?;
    let mut lines = Vec::new();
    let mut last = "";
    for f in all.as_chunks::<13>().0 {
        check(f)?;
        if last > f[0] {
            return Err("order");
        }
        last = f[0];
        lines.push(Line { which, f: *f });
    }
    Ok(Piece { day, edition, lines })
}

impl<'a> Piece<'a> {
    /// All lines for a whole file with these first 32 signs.
    pub fn find(&self, hash: &str) -> Vec<Line<'a>> {
        self.search(hash, false)
    }
    /// The line for a program without its signature part. The two kinds never stand in for each other.
    pub fn find_part(&self, hash: &str) -> Option<Line<'a>> {
        self.search(hash, true).into_iter().next()
    }
    fn search(&self, hash: &str, part: bool) -> Vec<Line<'a>> {
        let mut found = Vec::new();
        for l in &self.lines {
            if hash.strip_prefix(l.which).is_some_and(|h| h.starts_with(l.f[0])) && (l.src() == "own-part") == part {
                found.push(*l);
            }
        }
        found
    }
    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.lines.iter().map(Line::entry)
    }
}

pub struct Names<'a> {
    pub day: &'a str,
    pub edition: &'a str,
    /// Key and fingerprint in turn.
    lines: Vec<&'a str>,
}

/// Reads `n/<signs>.txt`; `which` is `n/4af`.
pub fn read_names<'a>(text: &'a str, which: &str) -> Result<Names<'a>, &'static str> {
    let signs = which.strip_prefix("n/").filter(|s| (1..=8).contains(&s.len()) && is_hex(s, s.len())).ok_or("name of the piece")?;
    let ([day, edition], lines) = body(text, which, 2)?;
    let mut last = "";
    for [key, hash] in lines.as_chunks::<2>().0 {
        if !is_hex(key, 16) || !key.starts_with(signs) || !is_hex(hash, KEPT_SIGNS) {
            return Err("line");
        }
        if last > *key {
            return Err("order");
        }
        last = key;
    }
    Ok(Names { day, edition, lines })
}

impl<'a> Names<'a> {
    /// The first 32 signs of the entry with this key (`name::key`).
    pub fn find(&self, key: &str) -> Option<&'a str> {
        self.lines.as_chunks::<2>().0.iter().find(|l| l[0] == key).map(|l| l[1])
    }
}

/// A loader that is made anew for each visitor: tidied file name, program, signer that Windows showed, day on which we looked, host.
pub type App<'a> = [&'a str; 5];

pub fn read_visitors(text: &str) -> Result<Vec<App<'_>>, &'static str> {
    let (_, all) = body(text, "visitor", 5)?;
    let apps = all.as_chunks::<5>().0;
    if apps.iter().any(|a| a[0].is_empty() || a[1].is_empty() || !day::exact(a[3])) {
        return Err("line");
    }
    Ok(apps.to_vec())
}

/// Used when `visitor.tsv` did not load: what we saw on 28 December 2026.
pub fn known_visitors<'a>() -> Vec<App<'a>> {
    const SEEN: &str = "#knownfile 1 visitor 2026-12-28 6
chromesetup.exe\tGoogle Chrome\tGoogle LLC\t2026-12-28\twww.google.com
dropboxinstaller.exe\tDropbox\tDropbox, Inc\t2026-12-28\twww.dropbox.com
firefox *.dmg\tMozilla Firefox\t\t2026-12-28\twww.firefox.com
firefox installer.exe\tMozilla Firefox\tMozilla Corporation\t2026-12-28\twww.firefox.com
firefox setup *.exe\tMozilla Firefox\tMozilla Corporation\t2026-12-28\twww.firefox.com
operasetup.exe\tOpera\tOpera Norway AS\t2026-12-28\twww.opera.com
";
    read_visitors(SEEN).unwrap_or_default()
}
