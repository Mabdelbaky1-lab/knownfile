//! The order of the decisions.
//!
//! 1. unfinished, empty, opened program (before the file is read)
//! 2. withdrawn
//! 3. disguised, also when a list knows the file: the program is real, the name is the lie
//! 4. in the list: replaced, fresh, known, old
//! 5. no program  6. the same program as a loader of ours, apart from its signature part
//! 7. loader made for each visitor  8. same name in the list  9. script, unknown

use crate::json::{cat, texts, Fields, J};
use crate::list::{self, Line, Piece};
use crate::name::{self, Kind};
use crate::{cut, day, pe, sha};
use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};

/// An entry counts as new for so many days of the list.
const NEW_DAYS: i64 = 7;
/// Older than this, and the page says that the list is old.
const STALE_DAYS: i64 = 2;
/// Older than this, and "known" is no longer said in blue: a file may have been taken off since then.
const AGED_DAYS: i64 = 14;

/// Colour, place in the folder view (0 first) and exit code that belong to an answer.
type Look = (&'static str, i64, i64);

pub fn look(key: &str) -> Look {
    const LOOKS: [(&str, Look); 17] = [
        ("withdrawn", ("red", 0, 5)),
        ("disguised", ("red", 1, 5)),
        ("nameclue", ("gold", 2, 4)),
        ("replaced", ("gold", 3, 4)),
        ("noproject", ("gold", 3, 4)),
        ("diff", ("gold", 3, 4)),
        ("fresh", ("gold", 4, 4)),
        ("listfail", ("grey", 5, 2)),
        ("script", ("grey", 6, 3)),
        ("visitor", ("grey", 7, 3)),
        ("unknown", ("grey", 8, 3)),
        ("part", ("steel", 8, 4)), // not the same file, so never blue and never 0
        ("old", ("steel", 9, 0)),
        ("known", ("blue", 10, 0)),
        ("project", ("blue", 10, 0)),
        ("same", ("grey", 10, 3)), // two copies of a bad file are the same too
        ("noprogram", ("grey", 11, 3)),
    ];
    LOOKS.iter().find(|l| l.0 == key).map_or(("grey", 12, 2), |l| l.1) // the others: unfinished, empty, appfolder
}

/// The start of an answer: the key and its look. More fields may follow.
pub fn answer(key: &str) -> Fields {
    dressed(key, look(key))
}

pub fn dressed(key: &str, (tone, rank, exit): (&str, i64, i64)) -> Fields {
    let mut a = Fields::default();
    a.texts(&[("key", key), ("tone", tone)]).nums(&[("rank", rank), ("exit", exit)]);
    a
}

/// What can be said before the file is read. `None`: read it.
pub fn before(name: &str, size: i64, folder: bool) -> Option<&'static str> {
    if name::unfinished(name) {
        Some("unfinished")
    } else if folder {
        cut::trim_end(&name::small(name), |c| c == '/').ends_with(".app").then_some("appfolder")
    } else {
        (size == 0).then_some("empty")
    }
}

pub fn entry(e: &Line) -> J {
    let keys = ["", "state", "day", "sday", "src", "id", "ver", "arch", "host", "", "", "file", "link"];
    let mut a = Fields::default();
    a.put("hash", J::Str(cat(&[e.which, e.f[0]]))).texts(&[("name", e.name())]).put("url", J::Str(e.url()));
    for (key, v) in keys.iter().zip(e.f) {
        if !key.is_empty() {
            a.texts(&[(key, v)]);
        }
    }
    a.done()
}

/// A file of the list as it came: not asked for yet, not loaded, or a text.
enum Got<'a> {
    NotYet,
    Failed,
    Text(&'a str),
}

struct Asked<'a> {
    got: &'a J,
    /// The piece that the whole fingerprint leads to.
    first: String,
    /// Pieces before this day are leftovers in some store on the way.
    earliest: String,
    /// Day and edition of the list as `now.json` says them. Empty: not known.
    day: String,
    edition: String,
    /// `now.json` was read, so a piece can be compared with it.
    sure: bool,
    last: bool,
    size: u64,
    /// The fingerprint without the signature part: not worked out yet, not possible, or 64 signs.
    part: Got<'a>,
}

/// Why there is no answer yet: these files are wanted, or wanted once more, or there will be none.
enum Stop {
    Want(Vec<String>),
    Again(Vec<String>),
    /// Work out the fingerprint of these parts of the file, one after the other.
    Count([(u64, u64); 3]),
    Fail,
}

impl Stop {
    fn say(self) -> Fields {
        let (key, paths) = match self {
            Stop::Want(v) => ("want", v),
            Stop::Again(v) => ("again", v),
            Stop::Count(parts) => {
                let mut a = Vec::new();
                for (from, to) in parts {
                    a.push(J::Arr(vec![J::Num(from as i64), J::Num(to as i64)]));
                }
                let mut f = Fields::default();
                f.put("count", J::Arr(a));
                return f;
            }
            Stop::Fail => return answer("listfail"),
        };
        let mut a = Vec::with_capacity(paths.len());
        for p in paths {
            a.push(J::Str(p));
        }
        let mut f = Fields::default();
        f.put(key, J::Arr(a));
        f
    }
}

impl<'a> Asked<'a> {
    fn file(&self, path: &str) -> Got<'a> {
        match self.got.get(path) {
            J::Str(s) => Got::Text(s),
            _ if self.got.has(path) => Got::Failed,
            _ => Got::NotYet,
        }
    }
    fn missing(&self, paths: &[&str]) -> Vec<String> {
        let mut v = Vec::new();
        for p in paths {
            if matches!(self.file(p), Got::NotYet) {
                v.push((*p).to_owned());
            }
        }
        v
    }
    /// Does this piece belong to the newest list? `Ok(true)`: no, although it was fetched once more. Then it is used, but not trusted fully:
    /// a report that came in meanwhile is not in it.
    fn behind(&self, path: &str, day: &str, edition: &str) -> Result<bool, Stop> {
        let old = day < self.earliest.as_str();
        // A piece of a later day than now.json is fine: then now.json is the leftover.
        let behind = old || !self.sure || day < self.day.as_str() || (day == self.day && edition != self.edition);
        match (behind, self.last) {
            (false, _) => Ok(false),
            (true, false) => {
                let mut v = vec!["now.json".to_owned(), self.first.clone()];
                if path != self.first {
                    v.push(path.to_owned());
                }
                Err(Stop::Again(v))
            }
            (true, true) if old => Err(Stop::Fail),
            (true, true) => Ok(true),
        }
    }

    fn piece(&self, hash: &'a str) -> Result<(Piece<'a>, bool), Stop> {
        let (path, which) = piece_path(hash);
        match self.file(&path) {
            Got::NotYet => Err(Stop::Want(vec![path])),
            Got::Failed => Err(Stop::Fail),
            Got::Text(t) => {
                let p = list::read_piece(t, which).map_err(|_| Stop::Fail)?;
                let behind = self.behind(&path, p.day, p.edition)?;
                Ok((p, behind))
            }
        }
    }

    /// The entry whose file has this name, if the list has one.
    fn same_name(&self, file: &str, signs: usize) -> Result<Option<Line<'a>>, Stop> {
        if file.is_empty() {
            return Ok(None);
        }
        let path = name_path(file, signs);
        let names = match self.file(&path) {
            Got::NotYet => return Err(Stop::Want(vec![path])),
            Got::Failed => return Err(Stop::Fail),
            Got::Text(t) => list::read_names(t, path.strip_suffix(".txt").unwrap_or(&path)).map_err(|_| Stop::Fail)?,
        };
        self.behind(&path, names.day, names.edition)?;
        let Some(hash) = names.find(&name::key(file)) else { return Ok(None) };
        let found = self.piece(hash)?.0.find(hash);
        if found.is_empty() {
            return Err(Stop::Fail); // the two pieces do not belong together
        }
        let tidied = name::tidy(file);
        let at = found.iter().position(|e| name::tidy(e.file()) == tidied).unwrap_or(0);
        Ok(found.into_iter().nth(at))
    }
}

fn piece_path(hash: &str) -> (String, &str) {
    let which = hash.get(..list::PIECE_SIGNS).unwrap_or("");
    (cat(&["p/", which, ".txt"]), which)
}

pub fn name_path(name: &str, signs: usize) -> String {
    cat(&["n/", name::key(name).get(..signs).unwrap_or(""), ".txt"])
}

/// Fields: name, size, hash (64 signs), head (first 4,096 bytes as hex, fewer are allowed), today, typed, got, last, part. `None`: the question itself is wrong.
pub fn decide(q: &J) -> Option<J> {
    let (file, hash) = (q.get("name").text()?, q.get("hash").text()?);
    let today = day::read(q.get("today").text()?)?;
    if !sha::is_hex(hash, 64) {
        return None;
    }
    let head = sha::unhex(q.get("head").str())?;
    let part = match q.get("part") {
        J::Str(s) if sha::is_hex(s, 64) => Got::Text(s),
        _ if q.has("part") => Got::Failed,
        _ => Got::NotYet,
    };
    let asked = Asked {
        got: q.get("got"),
        first: piece_path(hash).0,
        earliest: String::new(),
        day: String::new(),
        edition: String::new(),
        sure: false,
        last: q.get("last").yes(),
        size: q.get("size").num().unwrap_or(0).max(0) as u64,
        part,
    };
    let typed = q.get("typed").yes();
    let result = search(asked, file, hash, &head, today, typed).unwrap_or_else(|stop| match (stop, name::kind(file, &head)) {
        // "Do not open it" is right with and without a list.
        (Stop::Fail, Kind::Disguised(why)) => disguised(why),
        (stop, _) => stop.say(),
    });
    Some({ result }.done())
}

fn search<'a>(mut asked: Asked<'a>, file: &str, hash: &'a str, head: &[u8], today: i64, typed: bool) -> Result<Fields, Stop> {
    let (path, _) = piece_path(hash);
    let missing = asked.missing(&["now.json", &path]);
    if !missing.is_empty() {
        return Err(Stop::Want(missing));
    }
    let mut signs = 3;
    if let Got::Text(t) = asked.file("now.json") {
        if let Some(now @ J::Obj(_)) = crate::json::read(t) {
            if now.get("form").num() != Some(1) {
                return Err(Stop::Fail); // a later form of the list, which this version cannot read
            }
            let day = |k: &str| now.get(k).text().filter(|d| day::exact(d)).unwrap_or("").to_owned();
            (asked.earliest, asked.day, asked.edition, asked.sure) = (day("earliest"), day("day"), now.get("edition").str().to_owned(), true);
            signs = now.get("name_signs").num().filter(|n| (1..=8).contains(n)).unwrap_or(3) as usize;
        }
    }

    let (piece, behind) = asked.piece(hash)?;
    let list_day = day::read(piece.day).ok_or(Stop::Fail)?;
    let found = piece.find(hash);
    let mut result = match (pick(&found, list_day), name::kind(file, head)) {
        (Some(e), Kind::Disguised(why)) if !typed && e.state() != "withdrawn" => {
            let mut a = disguised(why);
            a.put("entry", entry(&e));
            a
        }
        (Some(e), _) => in_list(&asked, e, &found, signs, &Now { file, list_day, today, behind })?,
        (None, _) if typed => {
            let mut a = answer("unknown");
            a.put("entry", J::Null);
            a
        }
        (None, kind) => not_in_list(&asked, file, head, signs, kind)?,
    };
    result.texts(&[("listday", piece.day)]).yes("stale", today - list_day > STALE_DAYS);
    Ok(result)
}

/// "New" is counted from the day of the list, not from the visitor's clock. A list that stands still has not watched the file any longer,
/// and a wrong clock cannot make a new file look old.
fn is_new(e: &Line, list_day: i64) -> bool {
    !matches!(e.src(), "own" | "github") && day::read(e.day()).is_some_and(|d| list_day - d < NEW_DAYS)
}

/// The line that decides, if a fingerprint has several.
fn pick<'a>(found: &[Line<'a>], list_day: i64) -> Option<Line<'a>> {
    let mut best = None;
    for e in found {
        // A list that still has the file itself has not replaced it: somebody only put it into the wrong line first.
        let still = || found.iter().any(|x| x.state().is_empty() && x.src() == e.src());
        let order = match e.state() {
            "withdrawn" => 0,
            "replaced" if !still() => 1,
            "" if !is_new(e, list_day) && e.mark() != list::OTHER_MAKER => 2,
            "" if !is_new(e, list_day) => 3,
            "" => 4,
            "old" => 5,
            _ => continue,
        };
        if best.is_none_or(|(o, _)| order < o) {
            best = Some((order, *e));
        }
    }
    best.map(|b| b.1)
}

/// Reasons not to be sure of an entry, the weightiest first. With one of them "known" and "old" are gold and never 0.
fn doubts(e: &Line, list_day: i64, today: i64, behind: bool) -> Vec<&'static str> {
    let mut v = Vec::new();
    for (yes, what) in [
        (e.mark() == list::SAID_BAD && !e.state().is_empty(), "said"),
        (e.mark() == list::OTHER_MAKER && e.state().is_empty(), "maker"),
        (today - list_day > AGED_DAYS, "aged"),
        (behind, "behind"),
    ] {
        if yes {
            v.push(what);
        }
    }
    v
}

/// Is it worth telling how to look at the signature in Windows? Not for a file for the Mac.
fn signable(file: &str, src: &str) -> bool {
    let n = name::tidy(file);
    src != "cask" && !n.ends_with(".dmg") && !n.ends_with(".pkg")
}

struct Now<'a> {
    file: &'a str,
    list_day: i64,
    today: i64,
    behind: bool,
}

fn in_list(asked: &Asked, e: Line, all: &[Line], signs: usize, now: &Now) -> Result<Fields, Stop> {
    let Now { file, list_day, today, behind } = *now;
    let new = e.state().is_empty() && is_new(&e, list_day);
    let key = match e.state() {
        "" if new => "fresh",
        "" => "known",
        state => state,
    };
    // Other programs with the same file, each once.
    let mut told = vec![e];
    let mut also = Vec::new();
    for x in all {
        if !told.iter().any(|t| t.name() == x.name() && t.f[6] == x.f[6]) {
            told.push(*x);
            also.push(entry(x));
        }
    }
    let doubts = if key == "withdrawn" { Vec::new() } else { doubts(&e, list_day, today, behind) };
    let mut a = if matches!(key, "known" | "old") && !doubts.is_empty() { dressed(key, ("gold", 4, 4)) } else { answer(key) };
    a.put("entry", entry(&e)).put("also", J::Arr(also));
    let unsure = !doubts.is_empty();
    if unsure {
        a.put("doubts", J::Arr(doubts.into_iter().map(|d| J::Str(d.to_owned())).collect()));
    }
    if key == "replaced" || unsure {
        a.yes("sign", signable(file, e.src()));
    }
    if e.state().is_empty() {
        a.texts(&[("how", if matches!(e.src(), "own" | "github") { e.src() } else { "list" })]);
    }
    if new {
        let later = day::read(e.day()).unwrap_or(list_day) + NEW_DAYS;
        a.put("later", J::Str(day::write(later.max(today + 1))));
    }
    if key == "replaced" {
        // The file that took the place is only for the picture beside it. The answer stands without it.
        let now = match asked.same_name(e.file(), signs) {
            Err(Stop::Want(w)) => return Err(Stop::Want(w)),
            Ok(Some(n)) if n.state().is_empty() && n.same_place(&e) => entry(&n),
            _ => J::Null,
        };
        a.put("now", now);
    }
    Ok(a)
}

/// A name from `visitor.tsv`. One `*` may stand in it for the version, as in `firefox setup *.exe`: 162.0.2, 163.0b4, 140.7.0esr. Never for words.
fn fits(name: &str, wanted: &str) -> bool {
    let version = |v: &str| {
        let v = v.strip_suffix("esr").unwrap_or(v);
        v.bytes().next().is_some_and(|c| c.is_ascii_digit()) && v.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'a' | b'b'))
    };
    match cut::last(wanted, b'*') {
        Some((start, end)) => name.strip_prefix(start).and_then(|rest| rest.strip_suffix(end)).is_some_and(version),
        None => name == wanted,
    }
}

fn disguised(why: &str) -> Fields {
    let mut a = answer("disguised");
    a.texts(&[("why", why)]);
    a
}

/// Some makers write notes for each download into the signature part of a loader. Without that part it is the same for everybody,
/// and our own fetch has recorded it. This says "the same program", never "the same file": the program can read those notes.
fn same_program<'a>(asked: &Asked<'a>, head: &[u8]) -> Result<Option<Line<'a>>, Stop> {
    const MOST: u64 = 120_000_000; // the largest is Firefox's full installer with 97 MB
    if asked.size > MOST {
        return Ok(None);
    }
    let Some(parts) = pe::without_signature(head, asked.size) else { return Ok(None) };
    match asked.part {
        Got::NotYet => Err(Stop::Count(parts)),
        Got::Failed => Ok(None),
        Got::Text(hash) => Ok(asked.piece(hash)?.0.find_part(hash)),
    }
}

fn script(why: &str) -> Fields {
    let mut a = answer("script");
    a.texts(&[("why", why)]);
    a
}

fn not_in_list(asked: &Asked, file: &str, head: &[u8], signs: usize, kind: Kind) -> Result<Fields, Stop> {
    match kind {
        Kind::Disguised(why) => return Ok(disguised(why)),
        Kind::Other => return Ok(answer("noprogram")),
        // Some scripts are in the lists, so a changed one with such a name can be noticed. Without the names the answer stays "a script".
        Kind::Script("script") => {
            return match asked.same_name(file, signs) {
                Ok(Some(e)) if name::numbered(file) => {
                    let mut a = answer("nameclue");
                    a.put("entry", entry(&e)).yes("sign", signable(file, e.src()));
                    Ok(a)
                }
                Ok(_) | Err(Stop::Fail) => Ok(script("script")),
                Err(more) => Err(more),
            }
        }
        Kind::Script(why) => return Ok(script(why)),
        Kind::Program => {}
    }
    if let Some(e) = same_program(asked, head)? {
        let mut a = answer("part");
        a.put("entry", entry(&e)).yes("sign", true);
        return Ok(a);
    }
    let missing = asked.missing(&["visitor.tsv", &name_path(file, signs)]);
    if !missing.is_empty() {
        return Err(Stop::Want(missing));
    }
    let tidied = name::tidy(file);
    let loaded = match asked.file("visitor.tsv") {
        Got::Text(t) => list::read_visitors(t).ok(),
        _ => None,
    };
    let apps = loaded.unwrap_or_else(list::known_visitors);
    if let Some([_, name, signer, day, host]) = apps.iter().find(|a| fits(&tidied, a[0])) {
        let mut a = answer("visitor");
        a.put("app", texts(&[("name", name), ("signer", signer), ("day", day), ("host", host)])).yes("sign", !signer.is_empty());
        return Ok(a);
    }
    let same = asked.same_name(file, signs)?;
    let clue = same.is_some() && name::numbered(file);
    let mut a = answer(if clue { "nameclue" } else { "unknown" });
    a.put("entry", same.as_ref().map_or(J::Null, entry)).yes("phone", !clue && name::for_phones(file));
    if let Some(e) = same.filter(|_| clue) {
        a.yes("sign", signable(file, e.src()));
    }
    Ok(a)
}
