//! Brings the history and today's state of each list together.
use crate::git::{self, Error, Log, Oid};
use crate::lists::{self, Manifest};
use crate::tar;
use crate::timeline::{self, Rec, State};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};

pub struct Source {
    pub list: String,
    pub head: String,
    /// Day of the newest change in the list itself.
    pub day: i64,
    pub recs: Vec<Rec>,
    pub flagged: HashSet<Oid>,
}

struct Clock(std::time::Instant, String);
impl Clock {
    fn new(n: &str) -> Clock {
        Clock(std::time::Instant::now(), n.into())
    }
    fn say(&mut self, what: &str) {
        eprintln!("{:<18} {:>6.1} s  {what}", self.1, self.0.elapsed().as_secs_f32());
        self.0 = std::time::Instant::now();
    }
}

fn all(log: &Log) -> HashSet<Oid> {
    log.commits.iter().flat_map(|c| c.changes.iter().filter_map(|x| x.1)).collect()
}

fn sorted(s: HashSet<Oid>) -> Vec<Oid> {
    let mut v: Vec<Oid> = s.into_iter().collect();
    v.sort_unstable();
    v
}

/// More than one in a hundred unreadable: the form of the list has changed, so its answers cannot be trusted.
fn too_many(what: &str, bad: usize, of: usize) -> Result<(), Error> {
    if bad * 100 > of {
        return Err(format!("{bad} of {of} {what}").into());
    }
    Ok(())
}

/// Homebrew and the Scoop buckets: the copy holds all contents, old and new.
pub fn small(list: &str, dir: &str, now: i64) -> Result<Source, Error> {
    let mut clock = Clock::new(list);
    let is_cask = list == "cask";
    let (place, end) = if is_cask { ("Casks", ".rb") } else { ("bucket", ".json") };
    let (head, day) = git::head(dir)?;
    let log = git::log(dir, place, now, |p| p.starts_with(place) && p.ends_with(end))?;
    clock.say(&format!("{} changes, {} files ever", log.commits.len(), log.paths.len()));
    // A content belongs to a name, and the name stands only in the path
    let mut token: HashMap<Oid, u32> = HashMap::new();
    for c in &log.commits {
        for &(p, o) in &c.changes {
            if let Some(o) = o {
                token.entry(o).or_insert(p);
            }
        }
    }
    let oids = sorted(token.keys().copied().collect());
    let name = |p: u32| log.paths[p as usize].rsplit('/').next().unwrap_or("").trim_end_matches(end).to_string();
    let mut contents: HashMap<Oid, Manifest> = HashMap::with_capacity(oids.len());
    let missing = git::blobs(dir, &oids, |i, b| {
        let (s, t) = (String::from_utf8_lossy(b), name(token[&oids[i]]));
        contents.insert(oids[i], if is_cask { lists::cask(&t, &s) } else { lists::scoop(&t, &s) });
    })?;
    if missing > 0 {
        return Err(format!("{missing} contents are missing in the copy of {list}").into());
    }
    let recs = timeline::run(&log, &contents);
    let live = recs.iter().filter(|r| r.state == State::Live).count();
    clock.say(&format!("{} contents, {} fingerprints ever, {live} today", oids.len(), recs.len()));
    let flagged = git::flagged(dir)?;
    Ok(Source { list: list.into(), head, day, recs, flagged })
}

/// winget is big: the copy has no contents. Today's come as one archive, the old ones are asked for by number.
pub fn winget(dir: &str, archive: &str, now: i64, old: bool) -> Result<Source, Error> {
    let mut clock = Clock::new("winget");
    let (head, day) = git::head(dir)?;
    let mut log = git::log(dir, "manifests", now, |p| p.ends_with(".yaml") && (!p.contains(".locale.") || p.ends_with(".locale.en-US.yaml")))?;
    clock.say(&format!("{} changes, {} files ever", log.commits.len(), log.paths.len()));

    // X.yaml beside X.installer.yaml only says which files belong together. Words stand in X.locale.*.yaml.
    let dir_of = |p: &str| p.rsplit_once('/').map_or(String::new(), |x| x.0.to_string());
    let mut words_at: HashMap<String, Oid> = HashMap::new();
    let mut beside: HashSet<String> = HashSet::new();
    let paths = std::mem::take(&mut log.paths);
    for c in &mut log.commits {
        for &(p, o) in &c.changes {
            let path = &paths[p as usize];
            if path.ends_with(".installer.yaml") {
                if o.is_some() { beside.insert(dir_of(path)) } else { beside.remove(&dir_of(path)) };
            }
        }
        c.changes.retain_mut(|(p, o)| {
            let path = &paths[*p as usize];
            if path.contains(".locale.") {
                if let Some(o) = o {
                    words_at.insert(dir_of(path), *o);
                }
                return false;
            }
            if !path.ends_with(".installer.yaml") && beside.contains(&dir_of(path)) {
                *o = None; // was perhaps everything in one file before
            }
            true
        });
    }
    log.paths = paths;

    let mut live: HashMap<u32, Oid> = HashMap::new();
    for c in &log.commits {
        for &(p, o) in &c.changes {
            match o {
                Some(o) => live.insert(p, o),
                None => live.remove(&p),
            };
        }
    }
    let at: HashMap<&str, Oid> = live.iter().map(|(&p, &o)| (log.paths[p as usize].as_str(), o)).collect();
    clock.say(&format!("{} files today", at.len()));

    // today's state
    let mut child = Command::new("gzip").args(["-dc", archive]).stdout(Stdio::piped()).spawn()?;
    let mut contents: HashMap<Oid, Manifest> = HashMap::new();
    let mut words: HashMap<String, (String, String)> = HashMap::new();
    let mut found = 0;
    let n = tar::each(std::io::BufReader::with_capacity(1 << 20, child.stdout.take().unwrap()), |p| p.starts_with("manifests/") && p.ends_with(".yaml"), |p, b| {
        let s = String::from_utf8_lossy(b);
        if p.contains(".locale.") {
            if let Some(w) = lists::winget_words(&s, false) {
                words.insert(dir_of(p), w);
            }
        } else if let Some(&o) = at.get(p) {
            found += 1;
            contents.insert(o, lists::winget(&s));
        }
    })?;
    if !child.wait()?.success() {
        return Err("the archive of winget is damaged".into());
    }
    if found != at.len() {
        return Err(format!("the archive of winget has {found} of the {} files that its history names", at.len()).into());
    }
    let (bad, good) = contents.values().fold((0, 0), |(b, g), m| (b + m.bad, g + m.items.len()));
    clock.say(&format!("{n} files in the archive, {good} entries, {bad} without a readable fingerprint"));
    too_many("entries of winget have no readable fingerprint", bad, good)?;

    // old contents
    let mut need = all(&log);
    need.retain(|o| !contents.contains_key(o));
    let mut lost = 0;
    if old {
        let need = sorted(need);
        git::fetch(dir, &need)?;
        clock.say(&format!("{} old contents fetched", need.len()));
        lost = git::blobs(dir, &need, |i, b| {
            contents.insert(need[i], lists::winget(&String::from_utf8_lossy(b)));
        })?;
        too_many("old contents of winget are missing", lost, need.len())?;
    }

    // Names. First the words beside the entry, then those of the newest version with the same name, then those of long ago.
    let mut by_id: HashMap<String, (String, String)> = HashMap::new();
    let mut order: Vec<(&str, Oid)> = at.iter().map(|(p, o)| (*p, *o)).collect();
    order.sort_unstable();
    for (p, o) in order {
        let w = words.get(&dir_of(p)).cloned();
        let Some(m) = contents.get_mut(&o) else { continue };
        if let Some((n, k)) = w {
            by_id.insert(m.id.to_lowercase(), (n.clone(), k.clone()));
            (m.name, m.maker) = (n, k);
        }
    }
    if old {
        let mut ask: HashMap<Oid, String> = HashMap::new();
        for c in &log.commits {
            for &(p, o) in &c.changes {
                let Some(m) = o.and_then(|o| contents.get(&o)) else { continue };
                if m.name.is_empty() && !m.items.is_empty() && !by_id.contains_key(&m.id.to_lowercase()) {
                    if let Some(o) = words_at.get(&dir_of(&log.paths[p as usize])) {
                        ask.insert(*o, m.id.to_lowercase());
                    }
                }
            }
        }
        let v = sorted(ask.keys().copied().collect());
        git::fetch(dir, &v)?;
        git::blobs(dir, &v, |i, b| {
            if let Some(w) = lists::winget_words(&String::from_utf8_lossy(b), true) {
                by_id.insert(ask[&v[i]].clone(), w);
            }
        })?;
        clock.say(&format!("{} old names asked for", v.len()));
    }
    let mut nameless = 0;
    for m in contents.values_mut().filter(|m| m.name.is_empty()) {
        match by_id.get(&m.id.to_lowercase()) {
            Some((n, k)) => (m.name, m.maker) = (n.clone(), k.clone()),
            None => {
                nameless += usize::from(!m.items.is_empty());
                m.name = lists::last_word(&m.id);
            }
        }
    }
    let recs = timeline::run(&log, &contents);
    let today = recs.iter().filter(|r| r.state == State::Live).count();
    clock.say(&format!("{} fingerprints ever, {today} today, {lost} old contents lost, {nameless} without a name", recs.len()));
    let flagged = git::flagged(dir)?;
    clock.say(&format!("{} changes speak of malware or a break-in", flagged.len()));
    Ok(Source { list: "winget".into(), head, day, recs, flagged })
}
