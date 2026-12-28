//! The list: how its files are written and read. The reader is strict: one bad line, and the whole piece counts as not loaded.

use crate::day;
use crate::json::cat;
use crate::name::small;
use crate::sha::is_hex;
use alloc::{borrow::ToOwned, string::String, vec::Vec};

/// Signs of a fingerprint in the name of a piece, and signs that the list keeps at all.
pub const PIECE_SIGNS: usize = 3;
pub const KEPT_SIGNS: usize = 32;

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
    pub maker: String,
    pub file: String,
    /// Address of a public report, only for `withdrawn`.
    pub link: String,
}

fn address(s: &str) -> bool {
    s.len() > 8
        && s.starts_with("https://")
        && s.bytes().all(|c| (0x21..0x7f).contains(&c) && !matches!(c, b'"' | b'\'' | b'<' | b'>' | b'\\' | b'`'))
}

/// Checks one line of a piece and gives its first 13 fields. Further fields are left alone, so that the form can grow.
fn fields(line: &str) -> Result<[&str; 13], &'static str> {
    let mut f = [""; 13];
    let mut parts = line.split('\t');
    for place in &mut f {
        *place = parts.next().ok_or("too few fields")?;
    }
    let [rest, state, came, state_day, src, id, _, _, _, name, _, _, link] = f;
    if !is_hex(rest, KEPT_SIGNS - PIECE_SIGNS) {
        return Err("fingerprint");
    }
    if line.chars().any(|c| c.is_control() && c != '\t') {
        return Err("control sign");
    }
    if !matches!(state, "" | "old" | "replaced" | "withdrawn") {
        return Err("state");
    }
    let dated = |d: &str, needed: bool| if d.is_empty() { !needed } else { day::exact(d) };
    if !dated(came, !state.is_empty()) || !dated(state_day, matches!(state, "replaced" | "withdrawn")) {
        return Err("day");
    }
    if src.is_empty() || !src.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return Err("list");
    }
    if id.is_empty() && name.is_empty() {
        return Err("name");
    }
    // "Do not open" may only stand where a public report exists. The page makes a link of it, so nothing but https.
    if (state == "withdrawn" || !link.is_empty()) && !address(link) {
        return Err("report");
    }
    Ok(f)
}

impl Entry {
    fn of(piece: &str, f: [&str; 13]) -> Entry {
        let [rest, state, came, state_day, src, id, ver, arch, host, name, maker, file, link] = f.map(str::to_owned);
        Entry { hash: cat(&[piece, &rest]), state, day: came, state_day, src, id, ver, arch, host, name, maker, file, link }
    }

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
            &self.maker,
            &self.file,
            &self.link,
        ];
        if f.iter().any(|x| x.bytes().any(|c| c == b'\t')) {
            return Err("tab in a field");
        }
        let line = f.join("\t");
        fields(&line)?;
        Ok(line)
    }

    /// Program and version, as a person says it.
    pub fn title(&self) -> String {
        cat(&[if self.name.is_empty() { &self.id } else { &self.name }, " ", &self.ver]).trim().to_owned()
    }

    /// Where anybody can read this entry. Empty if there is no such page.
    pub fn url(&self) -> String {
        self.page().unwrap_or_default()
    }

    fn page(&self) -> Option<String> {
        let id = encode(&self.id)?;
        Some(match self.src.as_str() {
            "winget" if self.state.is_empty() => {
                let first = encode(&small(self.id.get(..1)?))?;
                let mut s = cat(&["https://github.com/microsoft/winget-pkgs/tree/master/manifests/", &first]);
                for part in self.id.split('.').chain([self.ver.as_str()]) {
                    s.push('/');
                    s.push_str(&encode(part)?);
                }
                s
            }
            "cask" => cat(&["https://formulae.brew.sh/cask/", &id]),
            "scoop-Games" => cat(&["https://github.com/Calinou/scoop-games/blob/master/bucket/", &id, ".json"]),
            "github" => cat(&["https://github.com/", &crate::github::repo_of(&self.id)?, "/releases"]),
            src => cat(&["https://github.com/ScoopInstaller/", src.strip_prefix("scoop-")?, "/blob/master/bucket/", &id, ".json"]),
        })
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

/// First line `#knownfile 1 <which> <day> <lines>`, then exactly that many lines, each with a line feed at its end.
fn body<'a>(text: &'a str, which: &str) -> Result<(&'a str, Vec<&'a str>), &'static str> {
    let mut lines = text.strip_suffix('\n').ok_or("cut off")?.split('\n');
    let mut head = lines.next().unwrap_or("").split(' ');
    if head.next() != Some("#knownfile") || head.next() != Some("1") {
        return Err("another form");
    }
    if head.next() != Some(which) {
        return Err("another piece");
    }
    let day = head.next().filter(|d| day::exact(d)).ok_or("day")?;
    let count = head.next().and_then(crate::json::read).and_then(|n| n.num());
    if head.next().is_some() {
        return Err("first line");
    }
    let lines: Vec<&str> = lines.collect();
    if count != Some(lines.len() as i64) {
        return Err("number of lines");
    }
    Ok((day, lines))
}

pub struct Piece<'a> {
    pub day: &'a str,
    which: String,
    lines: Vec<[&'a str; 13]>,
}

/// Reads `p/<which>.txt`.
pub fn read_piece<'a>(text: &'a str, which: &str) -> Result<Piece<'a>, &'static str> {
    if !is_hex(which, PIECE_SIGNS) {
        return Err("name of the piece");
    }
    let (day, lines) = body(text, which)?;
    let mut read: Vec<[&str; 13]> = Vec::with_capacity(lines.len());
    for line in lines {
        let f = fields(line)?;
        if read.last().is_some_and(|l| l[0] > f[0]) {
            return Err("order");
        }
        read.push(f);
    }
    Ok(Piece { day, which: which.to_owned(), lines: read })
}

impl Piece<'_> {
    /// All entries with these first 32 signs.
    pub fn find(&self, hash: &str) -> Vec<Entry> {
        match hash.get(..KEPT_SIGNS).and_then(|h| h.strip_prefix(self.which.as_str())) {
            Some(rest) => self.lines.iter().filter(|f| f[0] == rest).map(|f| Entry::of(&self.which, *f)).collect(),
            None => Vec::new(),
        }
    }
    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.lines.iter().map(|f| Entry::of(&self.which, *f))
    }
}

pub struct Names<'a> {
    pub day: &'a str,
    lines: Vec<(&'a str, &'a str)>,
}

/// Reads `n/<signs>.txt`; `which` is `n/4af`.
pub fn read_names<'a>(text: &'a str, which: &str) -> Result<Names<'a>, &'static str> {
    let signs = which.strip_prefix("n/").filter(|s| (1..=8).contains(&s.len()) && is_hex(s, s.len())).ok_or("name of the piece")?;
    let (day, lines) = body(text, which)?;
    let mut read = Vec::with_capacity(lines.len());
    for line in lines {
        let mut f = line.split('\t');
        match (f.next(), f.next()) {
            (Some(key), Some(hash)) if is_hex(key, 16) && key.starts_with(signs) && is_hex(hash, KEPT_SIGNS) => {
                if read.last().is_some_and(|l: &(&str, &str)| l.0 > key) {
                    return Err("order");
                }
                read.push((key, hash));
            }
            _ => return Err("line"),
        }
    }
    Ok(Names { day, lines: read })
}

impl Names<'_> {
    /// The first 32 signs of the entry with this key (`name::key`).
    pub fn find(&self, key: &str) -> Option<&str> {
        self.lines.iter().find(|l| l.0 == key).map(|l| l.1)
    }
}

/// A loader that is made anew for each visitor: tidied file name, program, signer that Windows showed, day on which we looked, host.
pub type App<'a> = [&'a str; 5];

pub fn read_visitors(text: &str) -> Result<Vec<App<'_>>, &'static str> {
    let mut apps = Vec::new();
    for line in body(text, "visitor")?.1 {
        let mut app = [""; 5];
        let mut parts = line.split('\t');
        for place in &mut app {
            *place = parts.next().ok_or("too few fields")?;
        }
        if app[0].is_empty() || app[1].is_empty() || !day::exact(app[3]) || line.chars().any(|c| c.is_control() && c != '\t') {
            return Err("line");
        }
        apps.push(app);
    }
    Ok(apps)
}

/// Used when `visitor.tsv` did not load: the four that we saw on 28 December 2026.
pub fn known_visitors<'a>() -> Vec<App<'a>> {
    const SEEN: &str = "#knownfile 1 visitor 2026-12-28 4
chromesetup.exe\tGoogle Chrome\tGoogle LLC\t2026-12-28\twww.google.com
dropboxinstaller.exe\tDropbox\tDropbox, Inc\t2026-12-28\twww.dropbox.com
firefox installer.exe\tMozilla Firefox\tMozilla Corporation\t2026-12-28\twww.firefox.com
operasetup.exe\tOpera\tOpera Norway AS\t2026-12-28\twww.opera.com
";
    read_visitors(SEEN).unwrap_or_default()
}
