//! The order of the decisions.
//!
//! 1. unfinished, empty, opened program (before the file is read)
//! 2. in the list: withdrawn, replaced, fresh, known, old
//! 3. disguised  4. script, no program  5. loader made for each visitor  6. same name in the list  7. unknown

use crate::json::{cat, texts, Fields, J};
use crate::list::{self, Entry, Piece};
use crate::name::{self, Kind};
use crate::{day, sha};
use alloc::{borrow::ToOwned, string::String, vec, vec::Vec};

/// An entry counts as new for so many days of the list.
const NEW_DAYS: i64 = 7;
/// Older than this, and the page says that the list is old.
const STALE_DAYS: i64 = 2;

/// Colour, place in the folder view (0 first) and exit code that belong to an answer.
pub fn look(key: &str) -> (&'static str, i64, i64) {
    match key {
        "withdrawn" => ("red", 0, 5),
        "disguised" => ("red", 1, 5),
        "nameclue" => ("gold", 2, 4),
        "replaced" => ("gold", 3, 4),
        "fresh" => ("gold", 4, 4),
        "listfail" => ("grey", 5, 2),
        "script" => ("grey", 6, 3),
        "visitor" => ("grey", 7, 3),
        "unknown" => ("grey", 8, 3),
        "old" => ("steel", 9, 0),
        "known" | "project" | "same" => ("blue", 10, 0),
        "noproject" | "diff" => ("gold", 3, 4),
        "noprogram" => ("grey", 11, 3),
        _ => ("grey", 12, 2), // unfinished, empty, appfolder
    }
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
        name::small(name).trim_end_matches('/').ends_with(".app").then_some("appfolder")
    } else {
        (size == 0).then_some("empty")
    }
}

pub fn entry(e: &Entry) -> J {
    texts(&[
        ("hash", &e.hash),
        ("state", &e.state),
        ("day", &e.day),
        ("sday", &e.state_day),
        ("src", &e.src),
        ("id", &e.id),
        ("ver", &e.ver),
        ("arch", &e.arch),
        ("host", &e.host),
        ("name", if e.name.is_empty() { &e.id } else { &e.name }),
        ("maker", &e.maker),
        ("file", &e.file),
        ("link", &e.link),
        ("url", &e.url()),
    ])
}

/// A file of the list as it came: not asked for yet, not loaded, or a text.
enum Got<'a> {
    NotYet,
    Failed,
    Text(&'a str),
}

struct Asked<'a> {
    got: &'a J,
    /// Pieces before this day are leftovers in some store on the way.
    earliest: String,
    last: bool,
}

/// Why there is no answer yet: these files are wanted, or wanted once more, or there will be none.
enum Stop {
    Want(Vec<String>),
    Again(String),
    Fail,
}

impl Stop {
    fn say(self) -> Fields {
        let (key, paths) = match self {
            Stop::Want(v) => ("want", v),
            Stop::Again(p) => ("again", vec![p]),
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
    fn too_old(&self, day: &str) -> bool {
        day < self.earliest.as_str()
    }

    fn piece(&self, hash: &str) -> Result<Piece<'a>, Stop> {
        let (path, which) = piece_path(hash);
        match self.file(&path) {
            Got::NotYet => Err(Stop::Want(vec![path])),
            Got::Failed => Err(Stop::Fail),
            Got::Text(t) => {
                let p = list::read_piece(t, which).map_err(|_| Stop::Fail)?;
                match (self.too_old(p.day), self.last) {
                    (false, _) => Ok(p),
                    (true, false) => Err(Stop::Again(path)),
                    (true, true) => Err(Stop::Fail),
                }
            }
        }
    }

    /// The entry whose file has this name, if the list has one.
    fn same_name(&self, file: &str, signs: usize) -> Result<Option<Entry>, Stop> {
        if file.is_empty() {
            return Ok(None);
        }
        let path = name_path(file, signs);
        let names = match self.file(&path) {
            Got::NotYet => return Err(Stop::Want(vec![path])),
            Got::Failed => return Err(Stop::Fail),
            Got::Text(t) => list::read_names(t, path.strip_suffix(".txt").unwrap_or(&path)).map_err(|_| Stop::Fail)?,
        };
        if self.too_old(names.day) {
            return Err(if self.last { Stop::Fail } else { Stop::Again(path) });
        }
        let Some(hash) = names.find(&name::key(file)) else { return Ok(None) };
        let mut found = self.piece(hash)?.find(hash);
        if found.is_empty() {
            return Err(Stop::Fail); // the two pieces do not belong together
        }
        let tidied = name::tidy(file);
        let at = found.iter().position(|e| name::tidy(&e.file) == tidied).unwrap_or(0);
        Ok(Some(found.swap_remove(at)))
    }
}

fn piece_path(hash: &str) -> (String, &str) {
    let which = hash.get(..list::PIECE_SIGNS).unwrap_or("");
    (cat(&["p/", which, ".txt"]), which)
}

pub fn name_path(name: &str, signs: usize) -> String {
    cat(&["n/", name::key(name).get(..signs).unwrap_or(""), ".txt"])
}

/// Fields: name, hash (64 signs), head (first bytes as hex), today, typed, got, last. `None`: the question itself is wrong.
pub fn decide(q: &J) -> Option<J> {
    let (file, hash) = (q.get("name").text()?, q.get("hash").text()?);
    let today = day::read(q.get("today").text()?)?;
    if !sha::is_hex(hash, 64) {
        return None;
    }
    let head = sha::unhex(q.get("head").str())?;
    let asked = Asked { got: q.get("got"), earliest: String::new(), last: q.get("last").yes() };
    let typed = q.get("typed").yes();
    Some(search(asked, file, hash, &head, today, typed).unwrap_or_else(Stop::say).done())
}

fn search(mut asked: Asked, file: &str, hash: &str, head: &[u8], today: i64, typed: bool) -> Result<Fields, Stop> {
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
            asked.earliest = now.get("earliest").text().filter(|d| day::exact(d)).unwrap_or("").to_owned();
            signs = now.get("name_signs").num().filter(|n| (1..=8).contains(n)).unwrap_or(3) as usize;
        }
    }

    let piece = asked.piece(hash)?;
    let list_day = day::read(piece.day).ok_or(Stop::Fail)?;
    let mut result = match pick(piece.find(hash), list_day) {
        Some((e, others)) => in_list(&asked, e, &others, list_day, today, signs)?,
        None if typed => {
            let mut a = answer("unknown");
            a.put("entry", J::Null);
            a
        }
        None => not_in_list(&asked, file, head, signs)?,
    };
    result.texts(&[("listday", piece.day)]).yes("stale", today - list_day > STALE_DAYS);
    Ok(result)
}

/// "New" is counted from the day of the list, not from the visitor's clock. A list that stands still has not watched the file any longer,
/// and a wrong clock cannot make a new file look old.
fn is_new(e: &Entry, list_day: i64) -> bool {
    !matches!(e.src.as_str(), "own" | "github") && day::read(&e.day).is_some_and(|d| list_day - d < NEW_DAYS)
}

/// The entry that decides, and the others with the same fingerprint.
fn pick(mut found: Vec<Entry>, list_day: i64) -> Option<(Entry, Vec<Entry>)> {
    let mut best: Option<(u8, usize)> = None;
    for (i, e) in found.iter().enumerate() {
        // A list that still has the file itself has not replaced it: somebody only put it into the wrong line first.
        let still = || found.iter().any(|x| x.state.is_empty() && x.src == e.src);
        let order = match e.state.as_str() {
            "withdrawn" => 0,
            "replaced" if !still() => 1,
            "" if !is_new(e, list_day) => 2,
            "" => 3,
            "old" => 4,
            _ => continue,
        };
        if best.is_none_or(|b| order < b.0) {
            best = Some((order, i));
        }
    }
    let e = found.remove(best?.1);
    Some((e, found))
}

fn in_list(asked: &Asked, e: Entry, others: &[Entry], list_day: i64, today: i64, signs: usize) -> Result<Fields, Stop> {
    let new = e.state.is_empty() && is_new(&e, list_day);
    let key = match e.state.as_str() {
        "" if new => "fresh",
        "" => "known",
        state => state,
    };
    // Other programs with the same file, each once.
    let mut titles = vec![e.title()];
    let mut also = Vec::new();
    for x in others {
        let t = x.title();
        if !titles.contains(&t) {
            titles.push(t);
            also.push(entry(x));
        }
    }
    let mut a = answer(key);
    a.put("entry", entry(&e)).put("also", J::Arr(also));
    if e.state.is_empty() {
        a.texts(&[("how", if matches!(e.src.as_str(), "own" | "github") { &e.src } else { "list" })]);
    }
    if new {
        let later = day::read(&e.day).unwrap_or(list_day) + NEW_DAYS;
        a.put("later", J::Str(day::write(later.max(today + 1))));
    }
    if key == "replaced" {
        // The file that took the place is only for the picture beside it. The answer stands without it.
        let now = match asked.same_name(&e.file, signs) {
            Err(Stop::Want(w)) => return Err(Stop::Want(w)),
            Ok(Some(n)) if n.state.is_empty() && n.hash != e.hash && n.src == e.src && n.id == e.id && n.ver == e.ver => entry(&n),
            _ => J::Null,
        };
        a.put("now", now);
    }
    Ok(a)
}

fn not_in_list(asked: &Asked, file: &str, head: &[u8], signs: usize) -> Result<Fields, Stop> {
    let kind = name::kind(file, head);
    let mut a = answer(match kind {
        Kind::Disguised(_) => "disguised",
        Kind::Script => "script",
        Kind::Other => "noprogram",
        Kind::Program => "",
    });
    if let Kind::Disguised(why) = kind {
        a.texts(&[("why", why)]);
    }
    if kind != Kind::Program {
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
    if let Some([_, name, signer, day, host]) = apps.iter().find(|a| a[0] == tidied) {
        a = answer("visitor");
        a.put("app", texts(&[("name", name), ("signer", signer), ("day", day), ("host", host)]));
        return Ok(a);
    }
    let same = asked.same_name(file, signs)?;
    a = answer(if same.is_some() && name::numbered(file) { "nameclue" } else { "unknown" });
    a.put("entry", same.as_ref().map_or(J::Null, entry));
    Ok(a)
}
