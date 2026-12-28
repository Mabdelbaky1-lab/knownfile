//! Looks at the finished list as a stranger would, and says whether it may go out.
//! Hard brakes never open by themselves. Soft brakes open when the same new state has lasted for three days,
//! so that a list that has really changed its size does not hold us up for ever.
use crate::git::Error;
use crate::join::{self, Line};
use crate::sha::{hex, unhex};
use crate::text::{day_number, day_text};
use knownfile_core as core;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

pub const HEAD: &str = "#day\tresult\twhole list (SHA-256)\tfingerprints\twinget\tcask\tscoop\town\treplaced\twithdrawn\tnames\twinget day\tcask day\tscoop day\tremark";
const SHARE: f64 = 0.98; // of the day before
const FLOOR: [(usize, f64, &str); 3] = [(1, 300_000.0, "winget"), (2, 6_000.0, "cask"), (3, 4_000.0, "scoop")];
const NEW_A_DAY: f64 = 10_000.0; // normal: about 1,300
const REPLACED_A_DAY: f64 = 1_000.0; // files exchanged under the same version number
const PACKED: usize = 40_000; // bytes of one piece as it travels
const LEFT_OUT: usize = 100; // strange entries; normal: none
const DAYS_TO_OPEN: usize = 3;

#[derive(Clone, Debug)]
pub struct Row {
    pub day: i64,
    pub result: String,
    pub whole: String,
    /// fingerprints, winget, cask, scoop, own, replaced, withdrawn, names
    pub n: [f64; 8],
    pub rest: String,
}

impl Row {
    pub fn read(l: &str) -> Option<Row> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 15 {
            return None;
        }
        let mut n = [0.0; 8];
        for (i, x) in n.iter_mut().enumerate() {
            *x = f[i + 3].parse().ok()?;
        }
        Some(Row { day: day_number(f[0])?, result: f[1].into(), whole: f[2].into(), n, rest: f[11..].join("\t") })
    }
    pub fn text(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}", day_text(self.day), self.result, self.whole, self.n.map(|x| format!("{x:.0}")).join("\t"), self.rest)
    }
}

pub struct Rules {
    /// Small lists in tests have other sizes.
    pub floor: bool,
}

pub struct Answer {
    pub row: Row,
    pub hard: Vec<String>,
    pub soft: Vec<String>,
}

fn packed(p: &Path) -> Result<usize, Error> {
    let o = Command::new("gzip").arg("-9c").stdin(std::fs::File::open(p)?).stderr(Stdio::inherit()).output()?;
    if !o.status.success() || o.stdout.is_empty() {
        return Err("gzip failed".into());
    }
    Ok(o.stdout.len())
}

/// `twin`: the same list, built a second time.
pub fn check(dir: &Path, twin: Option<&Path>, log: &str, fixed: &str, reports: &str, remark: &str, rules: &Rules) -> Result<Answer, Error> {
    let now = crate::json::read(&std::fs::read_to_string(dir.join("now.json"))?).ok_or("now.json cannot be read")?;
    let day = day_number(now.get("day").text()).ok_or("now.json has no day")?;
    let mut a = Answer { row: Row { day, result: String::new(), whole: "-".into(), n: [0.0; 8], rest: String::new() }, hard: vec![], soft: vec![] };
    let source = |k: &str| {
        let v = now.get("sources").get(k).text();
        if v.is_empty() { "-".to_string() } else { v.to_string() }
    };
    a.row.rest = format!("{}\t{}\t{}\t{}", source("winget"), source("cask"), source("scoop"), crate::text::clean(remark, 300));

    // 1. form: every line is read again, strictly
    let (lines, names, whole) = match join::read(dir) {
        Ok(x) => x,
        Err(e) => {
            a.hard.push(format!("form: {e}"));
            return Ok(a);
        }
    };
    if now.get("whole").text() != whole {
        a.hard.push("form: now.json does not belong to these pieces".into());
    }
    let c = join::count(&lines);
    let sum = |end: &str| c.by.iter().filter(|(k, _)| k.ends_with(end)).map(|x| *x.1).sum::<usize>() as f64;
    let one = |k: &str| *c.by.get(k).unwrap_or(&0) as f64;
    a.row.n = [c.fingerprints as f64, one("winget"), one("cask"), one("scoop"), one("own"), sum(" replaced"), sum(" withdrawn"), names as f64];
    a.row.whole = whole.clone();
    let left_out = now.get("left_out").text().parse::<usize>().unwrap_or(usize::MAX);
    if left_out > LEFT_OUT {
        a.hard.push(format!("form: {left_out} entries had a form that the page could not read and were left out"));
    }
    if let Some(l) = lines.iter().find(|l| l.day > day || l.sday > day) {
        a.hard.push(format!("form: an entry of tomorrow: {}", l.text()));
    }

    // and once more with the reader that page and command use
    for p in 0..4096 {
        let p = format!("{p:03x}");
        let (t, n) = (std::fs::read_to_string(dir.join("p").join(format!("{p}.txt")))?, std::fs::read_to_string(dir.join("n").join(format!("{p}.txt")))?);
        if let Some(e) = core::list::read_piece(&t, &p).err().or(core::list::read_names(&n, &format!("n/{p}")).err()) {
            a.hard.push(format!("form: the page could not read {p}: {e}"));
            break;
        }
    }
    if let Err(e) = core::list::read_visitors(&std::fs::read_to_string(dir.join("visitor.tsv"))?) {
        a.hard.push(format!("form: the page could not read visitor.tsv: {e}"));
    }

    // 2. the same input must give the same bytes
    if let Some(t) = twin {
        match join::read(t) {
            Ok((_, _, w)) if w == whole => {}
            Ok(_) => a.hard.push("twice: the second try gave other bytes".into()),
            Err(e) => a.hard.push(format!("twice: {e}")),
        }
    }

    // 3. old fingerprints that we know by heart
    let mut by: HashMap<&[u8], &Line> = HashMap::new();
    for l in &lines {
        by.entry(&l.key).or_insert(l);
    }
    let (mut n, mut other) = (0, vec![]);
    for f in fixed.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('\t').collect::<Vec<_>>()) {
        let (Some(p), Some(d), 5) = (f.first().and_then(|p| unhex::<16>(p)), f.get(1).and_then(|d| day_number(d)), f.len()) else { return Err("fixed.tsv has a wrong line".into()) };
        n += 1;
        match by.get(&p[..]) {
            None => a.hard.push(format!("fixed: {} ({}) is missing", &f[0][..16], f[4])),
            Some(l) if l.day > d || !l.list.starts_with(f[2]) || l.host != f[3] || l.name != f[4] => other.push(format!("{} is now: {}", f[4], l.text().replace('\t', " "))),
            Some(_) => {}
        }
    }
    if n == 0 {
        a.hard.push("fixed: the file with the old fingerprints is empty".into());
    }
    if other.len() * 5 > n {
        a.hard.push(format!("fixed: {} of {n} say something else, for example {}", other.len(), other[0]));
    }

    // 4. every report must have arrived
    for r in join::reports(reports)? {
        if by.get(&r.key[..]).is_none_or(|l| l.state != "withdrawn" || l.report != r.report || l.name != r.name) {
            a.hard.push(format!("reports: {} is not marked as taken off", hex(&r.key)));
        }
    }

    // 5. size of a piece: the biggest ones, packed
    let mut sizes = vec![];
    for k in ["p", "n"] {
        for e in std::fs::read_dir(dir.join(k))? {
            let e = e?;
            sizes.push((e.metadata()?.len(), e.path()));
        }
    }
    sizes.sort();
    for (_, p) in sizes.iter().rev().take(25) {
        let k = packed(p)?;
        if k > PACKED {
            a.hard.push(format!("size: {} has {k} bytes packed", p.display()));
            break;
        }
    }

    // 6. compared with the last list that went out
    if rules.floor {
        for (i, least, name) in FLOOR {
            if a.row.n[i] < least {
                a.hard.push(format!("less: {name} has only {:.0} fingerprints", a.row.n[i]));
            }
        }
    }
    let rows: Vec<Row> = log.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| Row::read(l).ok_or_else(|| format!("log.tsv has a wrong line: {l}"))).collect::<Result<_, _>>()?;
    let Some(at) = rows.iter().rposition(|r| r.result == "published") else { return Ok(a) };
    let last = &rows[at];
    for (i, name) in [(0, "all lists together"), (1, "winget"), (2, "cask"), (3, "scoop"), (7, "file names")] {
        if a.row.n[i] < last.n[i] * SHARE {
            a.soft.push(format!("less: {name} has {:.0} fingerprints, on {} there were {:.0}", a.row.n[i], day_text(last.day), last.n[i]));
        }
    }
    let days = (day - last.day).clamp(1, 10) as f64;
    if a.row.n[0] > last.n[0] + NEW_A_DAY * days {
        a.soft.push(format!("flood: {:.0} new fingerprints since {}", a.row.n[0] - last.n[0], day_text(last.day)));
    }
    if a.row.n[5] > last.n[5] + REPLACED_A_DAY * days {
        a.soft.push(format!("exchanged: {:.0} files got another fingerprint under the same version since {}", a.row.n[5] - last.n[5], day_text(last.day)));
    }
    if day < last.day {
        a.hard.push(format!("day: this list is older than the one of {}", day_text(last.day)));
    }
    if !a.soft.is_empty() {
        // the same state on other days before: it is no accident of one day
        let near = |r: &Row| r.n.iter().zip(&a.row.n).all(|(x, y)| (x - y).abs() <= 0.02 * y.max(1000.0));
        let mut d: Vec<i64> = rows[at + 1..].iter().rev().take_while(|r| r.result == "stopped" && !r.rest.contains("HARD") && near(r)).map(|r| r.day).filter(|d| *d < day).collect();
        d.dedup();
        if d.len() + 1 >= DAYS_TO_OPEN {
            a.row.rest += &format!("{}let through on day {}: {}", if a.row.rest.ends_with('\t') { "" } else { "; " }, d.len() + 1, a.soft.join("; "));
            a.soft.clear();
        }
    }
    Ok(a)
}
