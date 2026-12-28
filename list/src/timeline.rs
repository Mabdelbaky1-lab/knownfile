//! Goes through the changes of one list from the first to the last and finds out for every fingerprint:
//! since when it is there, whether it is still there, and if not, whether another one took its place.
use crate::git::{Log, Oid};
use crate::lists::{Item, Manifest, Print};
use crate::text::ending;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Live,
    Replaced,
    Old,
}

#[derive(Debug, Clone)]
pub struct Rec {
    pub print: Print,
    pub state: State,
    pub day: i64,
    pub sday: i64,
    pub id: String,
    pub name: String,
    pub maker: String,
    pub item: Item,
    /// The change that took it away.
    pub gone: Option<Oid>,
}

struct Track {
    since: i64,
    end: Option<(usize, i64)>,
    content: Oid,
    nth: u32,
}

/// A break of a few days (moved to another folder, taken back and forth) does not begin a new time on the list.
const BREAK: i64 = 3;

/// So many different files under one version number: it is a test version that is made anew every day.
const ROLLING: usize = 4;

/// Words that stand where a version number should be, and test versions: another file under them is nothing special.
fn no_version(id: &str, v: &str) -> bool {
    let id = id.to_ascii_lowercase();
    !v.bytes().any(|b| b.is_ascii_digit()) || ["nightly", "insider", "canary", "twilight", "developeredition", "daily"].iter().any(|w| id.contains(w) || v.to_ascii_lowercase().contains(w))
}

fn slot(id: &str, i: &Item) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new(); // always the same keys, so the same result every day
    (id.to_lowercase(), &i.version, &i.arch, &i.part, ending(&i.file).to_ascii_lowercase()).hash(&mut h);
    h.finish()
}

pub fn run(log: &Log, contents: &HashMap<Oid, Manifest>) -> Vec<Rec> {
    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut live: HashMap<u32, (Oid, usize)> = HashMap::new();
    let mut count: HashMap<(u32, Print), i32> = HashMap::new();
    let mut slots: HashMap<(u64, Print), i32> = HashMap::new();
    let mut opened: HashMap<u64, Vec<(usize, Print)>> = HashMap::new();
    let mut tracks: HashMap<(u32, Print), Track> = HashMap::new();
    let none = Manifest::default();
    let read = |o: &Oid| contents.get(o).unwrap_or(&none);

    for (ci, c) in log.commits.iter().enumerate() {
        let mut d: HashMap<(u32, Print), (i32, Oid, u32)> = HashMap::new();
        let mut ds: HashMap<(u64, Print), i32> = HashMap::new();
        for &(path, new) in &c.changes {
            let old = match new {
                Some(o) => live.insert(path, (o, ci)),
                None => live.remove(&path),
            };
            for (oid, n) in [(old.map(|x| x.0), -1), (new, 1)] {
                let Some(oid) = oid else { continue };
                let m = read(&oid);
                let next = ids.len() as u32;
                let id = *ids.entry(m.id.to_lowercase()).or_insert(next);
                for (k, i) in m.items.iter().enumerate() {
                    let e = d.entry((id, i.print)).or_insert((0, oid, k as u32));
                    e.0 += n;
                    if n > 0 {
                        (e.1, e.2) = (oid, k as u32);
                    }
                    *ds.entry((slot(&m.id, i), i.print)).or_insert(0) += n;
                }
            }
        }
        for (k, (n, oid, nth)) in d {
            let v = count.entry(k).or_insert(0);
            let before = *v;
            *v += n;
            if before == 0 && *v > 0 {
                let t = tracks.entry(k).or_insert(Track { since: c.day, end: None, content: oid, nth });
                if let Some((_, e)) = t.end.take() {
                    if c.day - e > BREAK {
                        t.since = c.day;
                    }
                }
                (t.content, t.nth) = (oid, nth);
            } else if before > 0 && *v == 0 {
                if let Some(t) = tracks.get_mut(&k) {
                    t.end = Some((ci, c.day));
                }
            }
        }
        for (k, n) in ds {
            let v = slots.entry(k).or_insert(0);
            let before = *v;
            *v += n;
            if before == 0 && *v > 0 {
                opened.entry(k.0).or_default().push((ci, k.1));
            }
        }
    }
    // What is there today is shown as it is written today: the newest file of the list wins.
    let mut now: Vec<(usize, &str, Oid)> = live.iter().map(|(&p, &(o, ci))| (ci, log.paths[p as usize].as_str(), o)).collect();
    now.sort_unstable();
    for (_, _, o) in now {
        let m = read(&o);
        let Some(&id) = ids.get(&m.id.to_lowercase()) else { continue };
        for (k, i) in m.items.iter().enumerate() {
            if let Some(t) = tracks.get_mut(&(id, i.print)) {
                (t.content, t.nth) = (o, k as u32);
            }
        }
    }
    let mut out: Vec<Rec> = tracks
        .into_iter()
        .map(|((_, print), t)| {
            let m = read(&t.content);
            let mut item = m.items[t.nth as usize].clone();
            let (state, sday, gone) = match t.end {
                None => (State::Live, 0, None),
                Some((ci, day)) => {
                    let other = !no_version(&m.id, &item.version)
                        && opened.get(&slot(&m.id, &item)).is_some_and(|v| v.iter().any(|(c, p)| *c >= ci && *p != print) && v.iter().map(|x| x.1).collect::<std::collections::HashSet<_>>().len() < ROLLING);
                    (if other { State::Replaced } else { State::Old }, day, Some(log.commits[ci].hash))
                }
            };
            // One file for several kinds of computer: name them all
            let mut arch: Vec<&str> = vec![];
            for i in m.items.iter().filter(|i| i.print == print) {
                if !i.arch.is_empty() && !arch.contains(&i.arch.as_str()) && arch.len() < 4 {
                    arch.push(&i.arch);
                }
            }
            item.arch = arch.join(", ");
            Rec { print, state, day: t.since, sday, id: m.id.clone(), name: m.name.clone(), maker: m.maker.clone(), item, gone }
        })
        .collect();
    out.sort_unstable_by(|a, b| (&a.print, &a.id).cmp(&(&b.print, &b.id)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Commit;

    fn m(id: &str, v: &str, prints: &[(u8, &str)]) -> Manifest {
        Manifest { id: id.into(), name: id.into(), items: prints.iter().map(|&(p, a)| Item { print: [p; 32], version: v.into(), arch: a.into(), part: String::new(), host: "a.com".into(), file: format!("{v}.exe") }).collect(), ..Default::default() }
    }

    /// changes: (day, [(path, content number or 0 for gone)])
    fn play(contents: &[Manifest], changes: &[(i64, &[(u32, u8)])]) -> Vec<(u8, State, i64, i64, String)> {
        let map = contents.iter().enumerate().map(|(i, m)| ([i as u8 + 1; 20], m.clone())).collect();
        let log = Log { paths: (0..9).map(|n| n.to_string()).collect(), commits: changes.iter().enumerate().map(|(i, (day, c))| Commit { hash: [i as u8; 20], day: *day, changes: c.iter().map(|&(p, n)| (p, (n > 0).then_some([n; 20]))).collect() }).collect() };
        run(&log, &map).into_iter().map(|r| (r.print[0], r.state, r.day, r.sday, r.item.version)).collect()
    }

    #[test]
    fn one_file_for_two_kinds_of_computer() {
        let map = HashMap::from([([1; 20], m("a", "1", &[(1, "x64"), (1, ""), (1, "arm64"), (1, "x64")]))]);
        let log = Log { paths: vec!["p".into()], commits: vec![Commit { hash: [0; 20], day: 9, changes: vec![(0, Some([1; 20]))] }] };
        assert_eq!(run(&log, &map)[0].item.arch, "x64, arm64");
    }

    #[test]
    fn states() {
        use State::*;
        // a new version pushes the old one out: old, no accusation
        assert_eq!(play(&[m("a", "1", &[(1, "x64")]), m("a", "2", &[(2, "x64")])], &[(10, &[(0, 1)]), (20, &[(0, 2)])]), [(1, Old, 10, 20, "1".into()), (2, Live, 20, 0, "2".into())]);
        // another file under the same version: replaced, and the new one counts from its own day
        assert_eq!(play(&[m("a", "1", &[(1, "x64")]), m("a", "1", &[(2, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 2)])]), [(1, Replaced, 10, 14, "1".into()), (2, Live, 14, 0, "1".into())]);
        // taken off first, the other file comes days later: replaced too
        assert_eq!(play(&[m("a", "1", &[(1, "x64")]), m("a", "1", &[(2, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 0)]), (16, &[(0, 2)])])[0], (1, Replaced, 10, 14, "1".into()));
        // another kind of computer is another file
        assert_eq!(play(&[m("a", "1", &[(1, "x64")]), m("a", "1", &[(2, "arm64")])], &[(10, &[(0, 1)]), (14, &[(0, 2)])])[0].1, Old);
        // one of two files goes, the other was there before: nobody took its place
        assert_eq!(play(&[m("a", "1", &[(1, "x64"), (2, "x64")]), m("a", "1", &[(2, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 2)])]), [(1, Old, 10, 14, "1".into()), (2, Live, 10, 0, "1".into())]);
        // moved to another folder in one change, big letters in the name: still there, day stays
        assert_eq!(play(&[m("a", "1", &[(1, "x64")]), m("A", "1", &[(1, "x64")])], &[(10, &[(0, 1)]), (14, &[(1, 2), (0, 0)])]), [(1, Live, 10, 0, "1".into())]);
        // gone for a day: same time on the list; gone for a month: a new one
        assert_eq!(play(&[m("a", "1", &[(1, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 0)]), (15, &[(0, 1)])])[0].2, 10);
        assert_eq!(play(&[m("a", "1", &[(1, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 0)]), (44, &[(0, 1)])])[0].2, 44);
        // a test version that is another file every day accuses nobody, neither by its name nor by its habit
        assert_eq!(play(&[m("Nice.App.Nightly", "1", &[(1, "x64")]), m("Nice.App.Nightly", "1", &[(2, "x64")])], &[(10, &[(0, 1)]), (14, &[(0, 2)])])[0].1, Old);
        let daily: Vec<Manifest> = (1..5).map(|n| m("a", "1", &[(n, "x64")])).collect();
        assert_eq!(play(&daily, &[(10, &[(0, 1)]), (11, &[(0, 2)]), (12, &[(0, 3)]), (13, &[(0, 4)])]).iter().map(|x| x.1).collect::<Vec<_>>(), [Old, Old, Old, Live]);
        assert_eq!(play(&daily[..3], &[(10, &[(0, 1)]), (11, &[(0, 2)]), (12, &[(0, 3)])])[0].1, Replaced);
        // "latest" is no version
        assert_eq!(play(&[m("a", "latest", &[(1, "")]), m("a", "latest", &[(2, "")])], &[(10, &[(0, 1)]), (14, &[(0, 2)])])[0].1, Old);
    }
}
