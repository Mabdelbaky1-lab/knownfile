//! knownfile-list: makes the list that the page and the command look into.
//!   build   reads the copies of all lists and writes the pieces
//!   check   the brakes: may this list go out?
//!   patch   puts reports.tsv into the last good list at once, without reading the big lists again
//!   last    is this copy of the last list the one that log.tsv names?
//!   own     fetches the small loaders (only on GitHub's computers)
mod brakes;
mod git;
mod join;
mod json;
mod lists;
mod own;
mod sha;
mod sources;
mod tar;
mod text;
mod timeline;

use git::Error;
use join::Line;
use sources::Source;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use text::{day_number, day_text};
use timeline::State;

struct Args(HashMap<String, String>);
impl Args {
    fn get(&self, k: &str) -> Result<&str, Error> {
        self.0.get(k).map(String::as_str).ok_or_else(|| format!("--{k} is missing").into())
    }
    fn read(&self, k: &str) -> Result<String, Error> {
        let p = self.get(k)?;
        std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}").into())
    }
    fn day(&self) -> Result<i64, Error> {
        day_number(self.get("day")?).ok_or_else(|| "--day 2026-12-28".into())
    }
}

const SCOOP: [&str; 6] = ["scoop-Main", "scoop-Extras", "scoop-Versions", "scoop-Nonportable", "scoop-Games", "scoop-Java"];

/// The last good list, but only if it is the one that log.tsv names as the last that went out.
/// It comes from a place where others may be able to put something, so it is counted again.
fn last_good(a: &Args) -> Result<(Vec<Line>, PathBuf), Error> {
    let dir = PathBuf::from(a.get("last")?);
    let log = a.read("log")?;
    let want = log.lines().filter_map(brakes::Row::read).rfind(|r| r.result == "published").ok_or("log.tsv names no list that went out")?.whole;
    let (lines, _, whole) = join::read(&dir)?;
    if whole != want {
        return Err("the last list is not the one that log.tsv names".into());
    }
    Ok((lines, dir))
}

/// Days of the sources as the last list says them.
fn last_days(dir: &Path) -> Result<BTreeMap<String, i64>, Error> {
    let j = json::read(&std::fs::read_to_string(dir.join("now.json"))?).ok_or("the last now.json cannot be read")?;
    let json::Json::Obj(v) = j.get("sources") else { return Err("the last now.json names no sources".into()) };
    Ok(v.iter().filter_map(|(k, d)| Some((k.clone(), day_number(d.text())?))).collect())
}

fn build(a: &Args) -> Result<(), Error> {
    let today = a.day()?;
    let end = (today + 1) * 86_400 - 1;
    let old = !a.0.contains_key("without-old");
    let read = |n: &str| -> Result<Source, Error> {
        let dir = a.get(n)?;
        if n == "winget" { sources::winget(dir, a.get("archive")?, end, old) } else { sources::small(n, dir, end) }
    };
    let mut names = vec!["winget", "cask"];
    names.extend(SCOOP);
    // side by side: they wait for git most of the time
    let got: Vec<(&str, Result<Source, Error>)> = std::thread::scope(|s| {
        let h: Vec<_> = names.iter().map(|n| (*n, s.spawn(|| read(n)))).collect();
        h.into_iter().map(|(n, h)| (n, h.join().unwrap_or_else(|_| Err("the reader broke down".into())))).collect()
    });

    let (mut lines, mut days, mut kept, mut good) = (vec![], BTreeMap::new(), vec![], vec![]);
    let mut before: Option<(Vec<Line>, BTreeMap<String, i64>)> = None;
    for (n, r) in got {
        match r {
            Ok(s) => {
                eprintln!("{n}: change {} of {}", &s.head[..12.min(s.head.len())], day_text(s.day));
                days.insert(n.to_string(), s.day);
                lines.extend(join::from_source(&s));
                good.push(s);
            }
            Err(e) => {
                // One list does not answer: its part of the last good list stays, with its old day. The others go on.
                eprintln!("{n}: FAILED: {e}");
                if before.is_none() {
                    let (l, dir) = last_good(a).map_err(|x| format!("{n} failed ({e}) and there is no last list to keep: {x}"))?;
                    before = Some((l, last_days(&dir)?));
                }
                let (l, d) = before.as_ref().unwrap();
                let d = *d.get(n).ok_or_else(|| format!("{n} failed ({e}) and is not in the last list"))?;
                lines.extend(l.iter().filter(|l| l.list == n && l.state != "withdrawn").cloned());
                days.insert(n.to_string(), d);
                kept.push(format!("{n} kept from {}: {}", day_text(d), text::clean(&e.to_string(), 120)));
            }
        }
    }
    if good.is_empty() {
        return Err("no list answered".into());
    }
    days.insert("own".into(), today);
    // The oldest day of the six buckets counts for Scoop as a whole
    if let Some(d) = SCOOP.iter().filter(|n| kept.iter().any(|k| k.starts_with(*n))).filter_map(|n| days.get(*n)).min().copied().or_else(|| SCOOP.iter().filter_map(|n| days.get(*n)).max().copied()) {
        days.insert("scoop".into(), d);
    }
    let reports = join::until(join::reports(&a.read("reports")?)?, today);
    lines.extend(join::own(&a.read("own")?)?);
    lines.extend(reports.iter().cloned());
    join::clear(&mut lines, &a.read("read")?)?;

    if let Ok(p) = a.get("facts") {
        std::fs::write(p, facts(&good, today))?;
    }
    if let Ok(p) = a.get("proposals") {
        std::fs::write(p, proposals(&good, &reports, &a.read("read")?, &|sday| today - sday <= 60))?;
    }
    if let Ok(p) = a.get("earlier") {
        std::fs::write(p, proposals(&good, &reports, &a.read("read")?, &|sday| today - sday > 60))?;
    }
    if let Ok(p) = a.get("remark") {
        std::fs::write(p, kept.join("; "))?;
    }
    let (c, whole) = join::write(Path::new(a.get("out")?), lines, &join::Meta { today, sources: &days, visitor: &a.read("visitor")? })?;
    eprintln!("{} fingerprints, {} lines, {} file names, {whole}\n{:?}", c.fingerprints, c.lines, c.names, c.by);
    Ok(())
}

/// Taken off by a change whose text speaks of malware. For a person to read: until then the page says that nobody has read it yet.
/// Was it bad? Then the line goes into reports.tsv, with the address of the report. Was it nothing? Then fingerprint, day and address go into read.tsv.
fn proposals(good: &[Source], known: &[Line], read: &str, when: &dyn Fn(i64) -> bool) -> String {
    let have: HashSet<_> = known.iter().map(|l| l.key).collect();
    let mut o = vec![];
    for s in good {
        for r in s.recs.iter().filter(|r| r.state != State::Live && when(r.sday) && !have.contains(&r.print[..16]) && !read.contains(&sha::hex(&r.print))) {
            let Some(g) = r.gone.filter(|g| s.flagged.contains(g)) else { continue };
            let (print, day, sday, link) = (sha::hex(&r.print), day_text(r.day), day_text(r.sday), join::change(&s.list, &g));
            let f: [&str; 12] = [&print, &day, &sday, &s.list, &r.id, &r.item.version, &r.item.arch, &r.item.host, &r.name, "", &r.item.file, &link];
            o.push(f.join("\t") + "\n");
        }
    }
    o.sort_by(|a, b| b.split('\t').nth(2).cmp(&a.split('\t').nth(2)).then(a.cmp(b)));
    o.concat()
}

/// Numbers for the limits of the brakes.
fn facts(good: &[Source], today: i64) -> String {
    let mut o = String::new();
    for s in good {
        let (mut new, mut rep, mut n) = (BTreeMap::<i64, usize>::new(), BTreeMap::<i64, usize>::new(), [0; 3]);
        for r in &s.recs {
            n[r.state as usize] += 1;
            if today - r.day <= 365 {
                *new.entry(r.day).or_insert(0) += 1;
            }
            if r.state == State::Replaced && today - r.sday <= 365 {
                *rep.entry(r.sday).or_insert(0) += 1;
            }
        }
        let f = |m: &BTreeMap<i64, usize>| {
            let mut v: Vec<usize> = m.values().copied().collect();
            v.sort_unstable();
            format!("middle {} most {:?}", v.get(v.len() / 2).unwrap_or(&0), v.iter().rev().take(5).collect::<Vec<_>>())
        };
        let nameless = s.recs.iter().filter(|r| r.item.file.is_empty()).count();
        let long = s.recs.iter().filter(|r| r.gone.is_some_and(|g| s.flagged.contains(&g))).count();
        o += &format!("{}: change {} of {}; there {} replaced {} old {}; without file name {nameless}; without host {}; new a day in the last year: {}; replaced a day: {}; taken off with a word like malware: {long}\n", s.list, s.head, day_text(s.day), n[0], n[1], n[2], s.recs.iter().filter(|r| r.item.host.is_empty()).count(), f(&new), f(&rep));
    }
    o
}

fn patch(a: &Args) -> Result<(), Error> {
    let (mut lines, last) = last_good(a)?;
    let now = json::read(&std::fs::read_to_string(last.join("now.json"))?).ok_or("the last now.json cannot be read")?;
    let today = day_number(now.get("day").text()).ok_or("the last now.json has no day")?;
    lines.retain(|l| l.state != "withdrawn");
    lines.extend(join::until(join::reports(&a.read("reports")?)?, today));
    join::clear(&mut lines, &a.read("read")?)?;
    let (c, whole) = join::write(Path::new(a.get("out")?), lines, &join::Meta { today, sources: &last_days(&last)?, visitor: &a.read("visitor")? })?;
    eprintln!("the list of {} with {} reports: {} fingerprints, {whole}", day_text(today), c.by.iter().filter(|x| x.0.ends_with("withdrawn")).map(|x| x.1).sum::<usize>(), c.fingerprints);
    Ok(())
}

/// Exit code 0: may go out. 3: stopped by a brake. The line for log.tsv goes to `--row`.
fn check(a: &Args) -> Result<i32, Error> {
    let twin = a.get("twin").ok().map(PathBuf::from);
    let remark = a.read("remark").unwrap_or_default();
    let r = brakes::check(Path::new(a.get("out")?), twin.as_deref(), &a.read("log")?, &a.read("fixed")?, &a.read("reports")?, &remark, &brakes::Rules { floor: !a.0.contains_key("small") })?;
    let all: Vec<String> = r.hard.iter().map(|x| format!("HARD {x}")).chain(r.soft.iter().map(|x| format!("soft {x}"))).collect();
    let mut row = r.row;
    row.result = if all.is_empty() { "published" } else { "stopped" }.into();
    if !all.is_empty() {
        let why = text::clean(&all.join("; "), 400);
        row.rest = if row.rest.ends_with('\t') { row.rest + &why } else { format!("{}; {why}", row.rest) };
    }
    if let Ok(p) = a.get("row") {
        std::fs::write(p, row.text() + "\n")?;
    }
    println!("{}", row.text());
    for x in &all {
        eprintln!("{x}");
    }
    Ok(if all.is_empty() { 0 } else { 3 })
}

fn own(a: &Args) -> Result<(), Error> {
    let l = own::loaders(&a.read("loaders")?)?;
    let (o, v, r) = own::run(&l, &a.read("own")?, &a.read("visitor")?, a.day()?, PathBuf::from(a.get("tmp")?))?;
    std::fs::write(a.get("own")?, o)?;
    std::fs::write(a.get("visitor")?, v)?;
    for r in &r {
        println!("{r}");
    }
    Ok(())
}

fn main() {
    let mut it = std::env::args().skip(1);
    let command = it.next().unwrap_or_default();
    let mut a = Args(HashMap::new());
    let mut it = it.peekable();
    while let Some(k) = it.next() {
        let Some(k) = k.strip_prefix("--") else {
            eprintln!("not understood: {k}");
            std::process::exit(2);
        };
        let v = if it.peek().is_some_and(|v| !v.starts_with("--")) { it.next().unwrap() } else { String::new() };
        a.0.insert(k.to_string(), v);
    }
    let r = match command.as_str() {
        "build" => build(&a).map(|()| 0),
        "check" => check(&a),
        "patch" => patch(&a).map(|()| 0),
        "last" => last_good(&a).map(|_| 0),
        "own" => own(&a).map(|()| 0),
        "head" => {
            println!("{}", brakes::HEAD);
            Ok(0)
        }
        _ => Err("commands: build, check, patch, last, own (see list/README.md)".into()),
    };
    match r {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("STOPPED: {e}");
            std::process::exit(2);
        }
    }
}
