//! Asks the program `git` for the history of a list. The copies are bare: no file is laid out on the disk.
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::process::{Command, Stdio};

pub type Oid = [u8; 20];
pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Commit {
    pub hash: Oid,
    /// Day (since 1970), never before that of the commit under it and never in the future.
    pub day: i64,
    /// Which file (number in `Log::paths`) now has which content; None: the file is gone.
    pub changes: Vec<(u32, Option<Oid>)>,
}

pub struct Log {
    pub paths: Vec<String>,
    /// Oldest first.
    pub commits: Vec<Commit>,
}

fn git(dir: &str) -> Command {
    let mut c = Command::new("git");
    c.args(["-c", "core.quotePath=false", "-C", dir]).env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C");
    c
}

pub fn head(dir: &str) -> Result<(String, i64), Error> {
    let o = git(dir).args(["log", "-1", "--format=%H %ct"]).stderr(Stdio::inherit()).output()?;
    let s = String::from_utf8_lossy(&o.stdout);
    let (h, t) = s.trim().split_once(' ').ok_or("no newest change found")?;
    Ok((h.to_string(), t.parse::<i64>()? / 86_400))
}

/// Somebody can write any date into a change. So a day never goes back below that of the change before it,
/// and a day in the future does not count. Input oldest first, in seconds.
fn days(stamps: &[i64], now: i64) -> Vec<i64> {
    let mut last = 0;
    stamps
        .iter()
        .map(|&t| {
            if t <= now {
                last = last.max(t);
            }
            last / 86_400
        })
        .collect()
}

/// Every change of the main line that touches `place`, with the files that `wanted` lets through.
pub fn log(dir: &str, place: &str, now: i64, wanted: impl Fn(&str) -> bool) -> Result<Log, Error> {
    let mut child = git(dir).args(["log", "--first-parent", "-m", "--no-renames", "--raw", "--no-abbrev", "--format=@%ct %H", "HEAD", "--", place]).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
    let mut r = BufReader::with_capacity(1 << 20, child.stdout.take().unwrap());
    let (mut ids, mut l) = (HashMap::<String, u32>::new(), Log { paths: vec![], commits: vec![] });
    let mut stamps = vec![];
    let mut line = vec![];
    loop {
        line.clear();
        if r.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let Ok(s) = std::str::from_utf8(&line) else { continue };
        let s = s.trim_end_matches('\n');
        if let Some(c) = s.strip_prefix('@') {
            let (t, h) = c.split_once(' ').ok_or("strange line from git")?;
            stamps.push(t.parse::<i64>()?);
            l.commits.push(Commit { hash: crate::sha::unhex(h).ok_or("strange line from git")?, day: 0, changes: vec![] });
        } else if let Some(c) = s.strip_prefix(':') {
            // :100644 100644 old new M<tab>path
            let Some((a, path)) = c.split_once('\t') else { continue };
            if path.starts_with('"') || !wanted(path) {
                continue;
            }
            let f: Vec<&str> = a.split(' ').collect();
            if f.len() != 5 {
                return Err(format!("strange line from git: {s}").into());
            }
            let file = f[1].starts_with("100"); // no links, no other projects inside
            let new = if f[4].starts_with('D') || !file { None } else { crate::sha::unhex(f[3]) };
            let n = match ids.get(path) {
                Some(&n) => n,
                None => {
                    let n = l.paths.len() as u32;
                    l.paths.push(path.to_string());
                    ids.insert(path.to_string(), n);
                    n
                }
            };
            l.commits.last_mut().ok_or("strange answer from git")?.changes.push((n, new));
        }
    }
    if !child.wait()?.success() {
        return Err("git log failed".into());
    }
    l.commits.reverse();
    stamps.reverse();
    for (c, d) in l.commits.iter_mut().zip(days(&stamps, now)) {
        c.day = d;
    }
    Ok(l)
}

const WORDS: &[&str] = &["malware", "malicious", "trojan", "trojans", "virus", "viruses", "compromised", "infected", "backdoor", "backdoored", "hijacked", "hacked", "infostealer", "ransomware"];

fn suspicious(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w.to_lowercase().as_str()))
}

/// Changes whose text speaks of malware or a break-in. Only a hint for a person.
pub fn flagged(dir: &str) -> Result<HashSet<Oid>, Error> {
    let mut child = git(dir).args(["log", "--first-parent", "--format=%x01%H%n%B", "HEAD"]).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
    let mut r = BufReader::with_capacity(1 << 20, child.stdout.take().unwrap());
    let (mut o, mut part) = (HashSet::new(), vec![]);
    while r.read_until(1, &mut part)? > 0 {
        let s = String::from_utf8_lossy(&part);
        if let Some((h, text)) = s.trim_end_matches('\u{1}').split_once('\n') {
            if let (Some(h), true) = (crate::sha::unhex(h), suspicious(text)) {
                o.insert(h);
            }
        }
        part.clear();
    }
    if !child.wait()?.success() {
        return Err("git log failed".into());
    }
    Ok(o)
}

/// Reads the contents one after the other. Gives back how many were not there.
pub fn blobs(dir: &str, oids: &[Oid], mut f: impl FnMut(usize, &[u8])) -> Result<usize, Error> {
    let mut child = git(dir).args(["cat-file", "--batch", "--buffer"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
    let mut w = BufWriter::new(child.stdin.take().unwrap());
    let mut r = BufReader::with_capacity(1 << 20, child.stdout.take().unwrap());
    let mut missing = 0;
    std::thread::scope(|s| -> Result<(), Error> {
        s.spawn(move || {
            for o in oids {
                if writeln!(w, "{}", crate::sha::hex(o)).is_err() {
                    break;
                }
            }
        });
        let (mut line, mut buf) = (String::new(), vec![]);
        for i in 0..oids.len() {
            line.clear();
            r.read_line(&mut line)?;
            let p: Vec<&str> = line.trim_end().split(' ').collect();
            match p[..] {
                [_, "missing"] => missing += 1,
                [_, kind, n] => {
                    buf.resize(n.parse::<usize>()? + 1, 0);
                    r.read_exact(&mut buf)?;
                    if kind == "blob" {
                        f(i, &buf[..buf.len() - 1]);
                    }
                }
                _ => return Err(format!("strange answer from git: {line:?}").into()),
            }
        }
        Ok(())
    })?;
    if !child.wait()?.success() {
        return Err("git cat-file failed".into());
    }
    Ok(missing)
}

/// Fetches contents that a copy without contents does not have, the way git itself does it.
pub fn fetch(dir: &str, oids: &[Oid]) -> Result<(), Error> {
    for part in oids.chunks(20_000) {
        let mut good = false;
        for try_ in 0..4 {
            if try_ > 0 {
                std::thread::sleep(std::time::Duration::from_secs(15 << try_));
            }
            let mut child = git(dir).args(["-c", "fetch.negotiationAlgorithm=noop", "-c", "gc.auto=0", "-c", "maintenance.auto=false", "fetch", "-q", "origin", "--no-tags", "--no-write-fetch-head", "--recurse-submodules=no", "--filter=blob:none", "--stdin"]).stdin(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
            {
                let mut w = BufWriter::new(child.stdin.take().unwrap());
                for o in part {
                    let _ = writeln!(w, "{}", crate::sha::hex(o));
                }
            }
            if child.wait()?.success() {
                good = true;
                break;
            }
        }
        if !good {
            return Err("the old contents could not be fetched".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_can_date_a_change_back() {
        let d = 86_400;
        assert_eq!(days(&[10 * d, 3 * d, 12 * d, 99 * d, 13 * d], 20 * d), [10, 10, 12, 12, 13]);
    }
    #[test]
    fn words() {
        assert!(suspicious("Remove version: contains Trojan (#12)"));
        assert!(!suspicious("New version: Avast.Antivirus, VirusTotal"));
    }
}
