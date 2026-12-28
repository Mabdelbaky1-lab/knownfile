//! Joins all lists, chooses what is said about each fingerprint, and writes the pieces.
use crate::git::Error;
use crate::sha::{hex, sha, unhex, Sha};
use crate::sources::Source;
use crate::text::{clean, day_number, day_text, host};
use crate::timeline::State;
use knownfile_core::name::tidy;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

/// First 32 signs. Never fewer: with 16 a matching file could be made on purpose.
pub type Key = [u8; 16];
pub const NAME_SIGNS: usize = 3;
/// At most so many programs are named for one fingerprint.
const PROGRAMS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub key: Key,
    pub state: String,
    pub day: i64,
    pub sday: i64,
    pub list: String,
    pub id: String,
    pub version: String,
    pub arch: String,
    pub host: String,
    pub name: String,
    pub file: String,
    pub report: String,
}

impl Line {
    /// Field 11 was meant for the maker. In winget private persons stand there, and no answer needs it: it stays empty.
    pub fn text(&self) -> String {
        let sday = if self.state.is_empty() { String::new() } else { day_text(self.sday) };
        [&hex(&self.key)[3..], &self.state, &day_text(self.day), &sday, &self.list, &self.id, &self.version, &self.arch, &self.host, &self.name, "", &self.file, &self.report].join("\t")
    }
    /// Strict on purpose: the brakes use it to read what was written.
    pub fn read(piece: &str, l: &str) -> Result<Line, String> {
        let f: Vec<&str> = l.split('\t').collect();
        let bad = |w: &str| Err(format!("{w}: {l}"));
        if f.len() != 13 {
            return bad("not 13 fields");
        }
        let Some(key) = unhex::<16>(&format!("{piece}{}", f[0])).filter(|_| f[0].bytes().all(|b| !b.is_ascii_uppercase())) else { return bad("fingerprint") };
        if !matches!(f[1], "" | "old" | "replaced" | "withdrawn") {
            return bad("state");
        }
        let Some(day) = day_number(f[2]) else { return bad("day") };
        let sday = match (f[1], day_number(f[3])) {
            ("", None) if f[3].is_empty() => 0,
            ("", _) | (_, None) => return bad("day of the state"),
            (_, Some(d)) if d < day => return bad("the state is older than the entry"),
            (_, Some(d)) => d,
        };
        if f[4].is_empty() || f[5].is_empty() || f[9].is_empty() {
            return bad("list, name in the list or program is empty");
        }
        if f[4..].iter().any(|x| x.chars().count() > 220 || clean(x, 1000) != **x) {
            return bad("text is too long or holds hidden signs");
        }
        if !f[8].is_empty() && host(&format!("https://{}/", f[8])) != f[8] {
            return bad("host");
        }
        if (f[1] == "withdrawn") != f[12].starts_with("https://") {
            return bad("report");
        }
        let s = |i: usize| f[i].to_string();
        Ok(Line { key, state: s(1), day, sday, list: s(4), id: s(5), version: s(6), arch: s(7), host: s(8), name: s(9), file: s(11), report: s(12) })
    }
}

fn rank(list: &str) -> u8 {
    match list {
        "winget" => 0,
        "cask" => 1,
        "own" => 3,
        "own-part" => 4,
        _ => 2,
    }
}

fn plain(s: &str) -> String {
    let p: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if p.is_empty() { s.to_string() } else { p }
}

/// What is said about one fingerprint. Input: everything that the lists say or said about it.
fn choose(mut v: Vec<Line>, today: i64) -> Vec<Line> {
    if v.iter().any(|l| l.state == "withdrawn") {
        v.retain(|l| l.state == "withdrawn");
    } else if v.iter().any(|l| l.state.is_empty()) {
        // One list has replaced the file a short time ago, another still has it under the same version: the careful one counts.
        // This is how it looks when a bad file is found and not all lists know it yet.
        let careful = v.iter().any(|r| r.state == "replaced" && today - r.sday <= 30 && v.iter().any(|l| l.state.is_empty() && l.list != r.list && plain(&l.version) == plain(&r.version)) && !v.iter().any(|l| l.state.is_empty() && l.list == r.list));
        v.retain(|l| if careful { l.state == "replaced" } else { l.state.is_empty() });
    } else if v.iter().any(|l| l.state == "replaced") {
        v.retain(|l| l.state == "replaced");
    }
    // A list that has known it for longer than a week goes before one that has just taken it in
    v.sort_by(|a, b| (today - a.day < 7, rank(&a.list), &a.list, a.day, &a.id, &a.version).cmp(&(today - b.day < 7, rank(&b.list), &b.list, b.day, &b.id, &b.version)));
    let first = v[0].list.clone();
    let mut names = HashSet::new();
    // Scoop has only short names such as libreoffice-pre. If winget or Homebrew has just taken the same file in, its name helps.
    let better = |l: &Line| first.starts_with("scoop-") && matches!(l.list.as_str(), "winget" | "cask");
    v.retain(|l| (l.list == first || better(l)) && names.insert(plain(&l.name)));
    v.truncate(PROGRAMS);
    v
}

/// The fingerprint to which a file name leads: the newest file of the program that had this name first.
/// A name that many programs use (setup.exe) says nothing and is left out.
fn names(lines: &[Line]) -> BTreeMap<[u8; 8], Key> {
    let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, l) in lines.iter().enumerate() {
        if !l.file.is_empty() && l.list != "own-part" && matches!(l.state.as_str(), "" | "old") {
            by.entry(tidy(&l.file)).or_default().push(i);
        }
    }
    let mut out = BTreeMap::new();
    for (n, v) in by {
        let live = v.iter().any(|&i| lines[i].state.is_empty());
        let v: Vec<&Line> = v.into_iter().map(|i| &lines[i]).filter(|l| l.state.is_empty() == live).collect();
        let best = v.iter().map(|l| rank(&l.list)).min().unwrap_or(0);
        let v: Vec<&Line> = v.into_iter().filter(|l| rank(&l.list) == best).collect();
        let family = |l: &Line| if l.list == "winget" { l.id.split('.').next().unwrap_or("").to_lowercase() } else { l.id.to_lowercase() };
        let families: HashSet<String> = v.iter().map(|l| family(l)).collect();
        if families.len() > 3 {
            continue;
        }
        let Some(oldest) = v.iter().min_by_key(|l| (l.day, family(l))) else { continue };
        let f = family(oldest);
        if let Some(l) = v.iter().filter(|l| family(l) == f).min_by_key(|l| (-l.day, l.id.len(), l.id.clone(), l.key)) {
            let k: [u8; 8] = sha(n.as_bytes())[..8].try_into().unwrap();
            out.insert(k, l.key);
        }
    }
    out
}

/// reports.tsv: written by a person who has read the report. Any mistake in it stops the job.
pub fn reports(text: &str) -> Result<Vec<Line>, Error> {
    let mut out = vec![];
    for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 12 {
            return Err(format!("reports.tsv: a line needs 12 fields, not {}: {l}", f.len()).into());
        }
        let print = unhex::<32>(f[0]).ok_or_else(|| format!("reports.tsv: no whole fingerprint: {l}"))?;
        // Written and read once more, so that the same strict rules hold as for every other line
        let h = hex(&print);
        let t = [&h[3..32], "withdrawn", f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10], f[11]].join("\t");
        out.push(Line::read(&h[..3], &t).map_err(|e| format!("reports.tsv: {e}"))?);
    }
    Ok(out)
}

/// A report can be of today although the list is of yesterday (or the clock of the writer is ahead).
/// The list keeps its day, and nothing in it is later than that.
pub fn until(mut v: Vec<Line>, today: i64) -> Vec<Line> {
    for l in &mut v {
        l.day = l.day.min(today);
        l.sday = l.sday.min(today);
    }
    v
}

/// own.tsv: what we fetched ourselves. The newest file of each loader is there, the ones before are old.
pub fn own(text: &str) -> Result<Vec<Line>, Error> {
    let mut v: Vec<(Line, i64)> = vec![];
    for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 10 || !matches!(f[9], "whole" | "part") {
            return Err(format!("own.tsv: a line needs 10 fields, the last is whole or part: {l}").into());
        }
        let print = unhex::<32>(f[0]).ok_or("own.tsv: no whole fingerprint")?;
        let last = day_number(f[3]).ok_or("own.tsv: no day")?;
        let h = hex(&print);
        let list = if f[9] == "whole" { "own" } else { "own-part" };
        let t = [&h[3..32], "", f[2], "", list, f[4], "", "", f[7], f[5], "", f[8], ""].join("\t");
        v.push((Line::read(&h[..3], &t).map_err(|e| format!("own.tsv: {e}"))?, last));
    }
    let newest: HashMap<(String, String), i64> = v.iter().fold(HashMap::new(), |mut m, (l, d)| {
        let e = m.entry((l.id.clone(), l.list.clone())).or_insert(*d);
        *e = (*e).max(*d);
        m
    });
    Ok(v.into_iter()
        .map(|(mut l, last)| {
            if last < newest[&(l.id.clone(), l.list.clone())] {
                l.state = "old".into();
                l.sday = last;
            }
            l
        })
        .collect())
}

pub fn from_source(s: &Source) -> Vec<Line> {
    s.recs
        .iter()
        .map(|r| Line {
            key: r.print[..16].try_into().unwrap(),
            state: match r.state { State::Live => "", State::Old => "old", State::Replaced => "replaced" }.into(),
            day: r.day,
            sday: r.sday,
            list: s.list.clone(),
            id: r.id.clone(),
            version: r.item.version.clone(),
            arch: r.item.arch.clone(),
            host: r.item.host.clone(),
            name: r.name.clone(),
            file: r.item.file.clone(),
            report: String::new(),
        })
        .filter(|l| !l.id.is_empty() && !l.name.is_empty())
        .collect()
}

#[derive(Default)]
pub struct Counts {
    pub fingerprints: usize,
    pub lines: usize,
    pub names: usize,
    /// "winget", "winget old" and so on
    pub by: BTreeMap<String, usize>,
}

pub fn count(lines: &[Line]) -> Counts {
    let mut c = Counts { lines: lines.len(), ..Default::default() };
    let mut last = None;
    for l in lines {
        if last == Some(l.key) {
            continue;
        }
        last = Some(l.key);
        c.fingerprints += 1;
        let family = l.list.split('-').next().unwrap_or("");
        *c.by.entry(format!("{family}{}{}", if l.state.is_empty() { "" } else { " " }, l.state)).or_insert(0) += 1;
    }
    c
}

pub struct Meta<'a> {
    pub today: i64,
    pub sources: &'a BTreeMap<String, i64>,
    pub visitor: &'a str,
}

/// Writes everything below `out`. The same input gives the same bytes.
pub fn write(out: &Path, all: Vec<Line>, m: &Meta) -> Result<(Counts, String), Error> {
    let mut by: BTreeMap<Key, Vec<Line>> = BTreeMap::new();
    for l in all {
        by.entry(l.key).or_default().push(l);
    }
    let mut lines: Vec<Line> = by.into_values().flat_map(|v| choose(v, m.today)).collect();
    // One strange entry of other people must not hold up the whole list: what the strict readers would refuse stays out.
    let n = lines.len();
    lines.retain(|l| {
        let (k, t) = (hex(&l.key), l.text());
        let good = Line::read(&k[..3], &t).is_ok() && knownfile_core::list::read_piece(&format!("#knownfile 1 {} 2026-12-28 1\n{t}\n", &k[..3]), &k[..3]).is_ok();
        if !good {
            eprintln!("left out: {}", t.replace('\t', " | "));
        }
        good
    });
    let left_out = n - lines.len();
    let names = names(&lines);
    let mut c = count(&lines);
    c.names = names.len();
    let day = day_text(m.today);
    let mut whole = Sha::new();
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out.join("p"))?;
    std::fs::create_dir_all(out.join("n"))?;
    let mut i = 0;
    for p in 0..4096u32 {
        let from = i;
        while i < lines.len() && u32::from(lines[i].key[0]) << 4 | u32::from(lines[i].key[1] >> 4) == p {
            i += 1;
        }
        let mut t = format!("#knownfile 1 {p:03x} {day} {}\n", i - from);
        for l in &lines[from..i] {
            t += &l.text();
            t.push('\n');
        }
        whole.add(t.as_bytes());
        std::fs::write(out.join("p").join(format!("{p:03x}.txt")), t)?;
    }
    let names: Vec<(String, Key)> = names.into_iter().map(|(k, v)| (hex(&k), v)).collect();
    let mut i = 0;
    for p in 0..1u32 << (4 * NAME_SIGNS) {
        let p = format!("{p:0NAME_SIGNS$x}");
        let from = i;
        while i < names.len() && names[i].0.starts_with(&p) {
            i += 1;
        }
        let mut t = format!("#knownfile 1 n/{p} {day} {}\n", i - from);
        for (k, v) in &names[from..i] {
            t += &format!("{k}\t{}\n", hex(v));
        }
        whole.add(t.as_bytes());
        std::fs::write(out.join("n").join(format!("{p}.txt")), t)?;
    }
    let rows: Vec<&str> = m.visitor.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if rows.iter().any(|l| l.split('\t').count() != 5 || clean(&l.replace('\t', " "), 1000) != l.replace('\t', " ")) {
        return Err("visitor.tsv: a line needs 5 fields of plain text".into());
    }
    let t = format!("#knownfile 1 visitor {day} {}\n", rows.len()) + &rows.iter().map(|r| format!("{r}\n")).collect::<String>();
    whole.add(t.as_bytes());
    std::fs::write(out.join("visitor.tsv"), t)?;
    let whole = hex(&whole.end());
    let q = |v: Vec<String>| v.join(",\n");
    let j = format!(
        "{{\n \"form\": 1,\n \"day\": \"{day}\",\n \"earliest\": \"{}\",\n \"name_signs\": {NAME_SIGNS},\n \"fingerprints\": {},\n \"lines\": {},\n \"names\": {},\n \"left_out\": {left_out},\n \"sources\": {{\n{}\n }},\n \"by\": {{\n{}\n }},\n \"whole\": \"{whole}\"\n}}\n",
        day_text(m.today - 2),
        c.fingerprints,
        c.lines,
        c.names,
        q(m.sources.iter().map(|(k, d)| format!("  \"{k}\": \"{}\"", day_text(*d))).collect()),
        q(c.by.iter().map(|(k, n)| format!("  \"{k}\": {n}")).collect()),
    );
    std::fs::write(out.join("now.json"), j)?;
    Ok((c, whole))
}

/// Reads a piece the way the page has to: whole and from the right place, or not at all.
pub fn read_piece<'a>(name: &str, text: &'a str) -> Result<(String, Vec<&'a str>), String> {
    let bad = |w: &str| Err(format!("piece {name}: {w}"));
    let Some((first, rest)) = text.split_once('\n') else { return bad("no first line") };
    let f: Vec<&str> = first.split(' ').collect();
    if f.len() != 5 || f[0] != "#knownfile" || f[1] != "1" || f[2] != name || day_number(f[3]).is_none() {
        return bad("wrong first line");
    }
    if !rest.is_empty() && !rest.ends_with('\n') {
        return bad("cut off");
    }
    let l: Vec<&str> = rest.lines().collect();
    if f[4].parse() != Ok(l.len()) {
        return bad("wrong number of lines");
    }
    Ok((f[3].to_string(), l))
}

/// All lines of a finished list, and the fingerprint over the whole.
pub fn read(dir: &Path) -> Result<(Vec<Line>, usize, String), Error> {
    let (mut out, mut names, mut whole) = (vec![], 0, Sha::new());
    let mut days = HashSet::new();
    for p in 0..4096 {
        let p = format!("{p:03x}");
        let t = std::fs::read_to_string(dir.join("p").join(format!("{p}.txt")))?;
        whole.add(t.as_bytes());
        let (d, l) = read_piece(&p, &t)?;
        days.insert(d);
        for l in l {
            out.push(Line::read(&p, l)?);
        }
    }
    if let Some(w) = out.windows(2).find(|w| w[0].key > w[1].key) {
        return Err(format!("the order is wrong at {}", w[1].text()).into());
    }
    let keys: HashSet<Key> = out.iter().map(|l| l.key).collect();
    for p in 0..1 << (4 * NAME_SIGNS) {
        let p = format!("{p:0NAME_SIGNS$x}");
        let t = std::fs::read_to_string(dir.join("n").join(format!("{p}.txt")))?;
        whole.add(t.as_bytes());
        let (d, l) = read_piece(&format!("n/{p}"), &t)?;
        days.insert(d);
        names += l.len();
        for l in l {
            let good = l.split_once('\t').is_some_and(|(a, b)| a.starts_with(&p) && unhex::<8>(a).is_some() && unhex::<16>(b).is_some_and(|k| keys.contains(&k)));
            if !good {
                return Err(format!("a name leads nowhere: {l}").into());
            }
        }
    }
    let t = std::fs::read_to_string(dir.join("visitor.tsv"))?;
    whole.add(t.as_bytes());
    days.insert(read_piece("visitor", &t)?.0);
    if days.len() != 1 {
        return Err("the pieces are of different days".into());
    }
    Ok((out, names, hex(&whole.end())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(state: &str, list: &str, id: &str, version: &str, day: i64, sday: i64) -> Line {
        Line { key: [7; 16], state: state.into(), day, sday, list: list.into(), id: id.into(), version: version.into(), arch: String::new(), host: "a.com".into(), name: id.into(), file: format!("{id}-{version}.exe"), report: if state == "withdrawn" { "https://a.com/1".into() } else { String::new() } }
    }
    fn said(v: Vec<Line>) -> Vec<String> {
        choose(v, 1000).into_iter().map(|l| format!("{} {} {}", l.state, l.list, l.id)).collect()
    }

    #[test]
    fn one_answer_for_each_fingerprint() {
        // still in one list, moved on in another: known
        assert_eq!(said(vec![line("old", "cask", "a", "1", 1, 5), line("", "winget", "A.A", "1", 9, 0)]), [" winget A.A"]);
        // two programs in one list: both; the same program in two lists: once; the same name twice: once
        assert_eq!(said(vec![line("", "winget", "B", "1", 9, 0), line("", "winget", "A", "1", 9, 0), line("", "scoop-Main", "c", "1", 9, 0), line("", "winget", "b", "1", 10, 0)]), [" winget A", " winget B"]);
        // a report beats everything
        assert_eq!(said(vec![line("", "winget", "A", "1", 9, 0), line("withdrawn", "winget", "A", "1", 9, 12)]), ["withdrawn winget A"]);
        // replaced last week in Homebrew, Scoop still has it under the same version: careful
        assert_eq!(said(vec![line("replaced", "cask", "a", "1.0", 9, 995), line("", "scoop-Main", "a", "1.0", 9, 0)]), ["replaced cask a"]);
        // long ago, or under another version: known
        assert_eq!(said(vec![line("replaced", "cask", "a", "1.0", 9, 900), line("", "scoop-Main", "a", "1.0", 9, 0)]), [" scoop-Main a"]);
        assert_eq!(said(vec![line("replaced", "cask", "a", "1.0", 9, 995), line("", "scoop-Main", "a", "1.1", 9, 0)]), [" scoop-Main a"]);
        // the same, but winget has a name that says more: both, the one that is known for longer first
        assert_eq!(said(vec![line("", "winget", "Good Office", "1", 999, 0), line("", "scoop-Main", "office-pre", "1", 9, 0)]), [" scoop-Main office-pre", " winget Good Office"]);
        // known for long in Scoop, since yesterday in winget: not new
        assert_eq!(said(vec![line("", "winget", "A", "1", 999, 0), line("", "scoop-Main", "a", "1", 9, 0)]), [" scoop-Main a"]);
    }

    #[test]
    fn names_lead_to_the_first_owner() {
        let mk = |k: u8, id: &str, file: &str, day: i64, state: &str| Line { key: [k; 16], file: file.into(), ..line(state, "winget", id, "1", day, day) };
        let get = |v: &[Line], n: &str| names(v).get(&sha(n.as_bytes())[..8]).map(|k| k[0]);
        // somebody takes the name of a known file later: the name still leads to the first one, there to its newest file
        let v = [mk(1, "Good.App", "App.exe", 10, ""), mk(2, "Good.App", "app (1).exe", 20, ""), mk(3, "Bad.App", "App.exe", 30, "")];
        assert_eq!(get(&v, "app.exe"), Some(2));
        // many languages with one name: the one with the shortest name
        assert_eq!(get(&[mk(1, "Mozilla.Firefox.ar", "F 1.exe", 10, ""), mk(2, "Mozilla.Firefox", "F 1.exe", 10, "")], "f 1.exe"), Some(2));
        // setup.exe belongs to nobody
        assert_eq!(get(&[mk(1, "A.A", "setup.exe", 1, ""), mk(2, "B.B", "setup.exe", 1, ""), mk(3, "C.C", "setup.exe", 1, ""), mk(4, "D.D", "setup.exe", 1, "")], "setup.exe"), None);
        // an old one only if there is none of today; never one that was replaced
        assert_eq!(get(&[mk(1, "A.A", "a.exe", 1, "old"), mk(2, "A.A", "a.exe", 1, "")], "a.exe"), Some(2));
        assert_eq!(get(&[mk(1, "A.A", "a.exe", 1, "old")], "a.exe"), Some(1));
        assert_eq!(get(&[mk(1, "A.A", "a.exe", 1, "replaced")], "a.exe"), None);
    }

    #[test]
    fn a_strange_entry_does_not_hold_up_the_others() {
        let d = std::env::temp_dir().join(format!("kf-strange-{}", std::process::id()));
        let odd = Line { key: [8; 16], arch: "arm, ".into(), ..line("", "cask", "b", "1", 9, 0) };
        let days = BTreeMap::from([("cask".to_string(), 9)]);
        write(&d, vec![line("", "winget", "A.A", "1", 9, 0), odd], &Meta { today: 1000, sources: &days, visitor: "" }).unwrap();
        let (l, names, _) = read(&d).unwrap();
        let now = std::fs::read_to_string(d.join("now.json")).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!((l.len(), l[0].id.as_str(), names), (1, "A.A", 1));
        assert!(now.contains("\"left_out\": 1,"));
    }

    #[test]
    fn a_line_with_a_fault_is_refused() {
        let good = line("replaced", "winget", "A.A", "1", 9, 12);
        let t = good.text();
        assert_eq!(Line::read("070", &t), Ok(good));
        for (from, to) in [("replaced", "safe"), ("1970-01-10", "1970-13-10"), ("1970-01-13", "1970-01-01"), ("1970-01-13", ""), ("a.com", "A.com"), ("a.com", "a.com/x"), ("A.A-1.exe", "A\u{202e}.exe"), ("\twinget\t", "\t\t"), ("\t1\t", "\t1\t1\t"), ("0707", "070G")] {
            let b = t.replacen(from, to, 1);
            assert_ne!(b, t);
            assert!(Line::read("070", &b).is_err(), "{from} -> {to}");
        }
        assert!(reports("nothing").is_err());
    }

    #[test]
    fn the_newest_own_file_is_known_the_one_before_is_old() {
        let h = |c: &str| c.repeat(64);
        let t = format!("{}\t5\t2026-12-01\t2026-12-05\tedge\tMicrosoft Edge\tMicrosoft\tgo.microsoft.com\tMicrosoftEdgeSetup.exe\twhole\n{}\t5\t2026-12-06\t2026-12-28\tedge\tMicrosoft Edge\tMicrosoft\tgo.microsoft.com\tMicrosoftEdgeSetup.exe\twhole\n", h("a"), h("b"));
        let v = own(&t).unwrap();
        assert_eq!((v[0].state.as_str(), day_text(v[0].sday).as_str(), v[1].state.as_str()), ("old", "2026-12-05", ""));
    }
}
