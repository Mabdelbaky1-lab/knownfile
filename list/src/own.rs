//! Our own daily look at small loaders that are in no list. Runs only on GitHub's computers (`KNOWNFILE_FETCH=yes`).
//! A file is fetched twice, counted, its signature is checked by Windows, and it is deleted. It is never started.
use crate::git::Error;
use crate::sha::{hex, sha, Sha};
use crate::text::{clean, day_number, day_text, host};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Loader {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub maker: String,
    pub file: String,
    /// The signer, or the first 16 signs of its SHA-256 if it is the name of a person.
    pub signer: String,
    pub address: String,
    /// The page has the address: words that must stand in it, one after the other.
    pub find: Vec<String>,
}

pub fn loaders(text: &str) -> Result<Vec<Loader>, Error> {
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() != 8 || !matches!(f[1], "same" | "visitor") || !f[6].starts_with("https://") {
                return Err(format!("loaders.tsv: wrong line: {l}").into());
            }
            let s = |i: usize| f[i].to_string();
            Ok(Loader { id: s(0), kind: s(1), name: s(2), maker: s(3), file: s(4), signer: s(5), address: s(6), find: f[7].split(' ').filter(|x| !x.is_empty()).map(str::to_string).collect() })
        })
        .collect()
}

fn curl(url: &str, to: &Path, most: &str) -> Result<String, Error> {
    let _ = std::fs::remove_file(to);
    let o = Command::new("curl").args(["-sSL", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "10", "--max-filesize", most, "-m", "240", "--retry", "2", "-A", "curl/8", "-w", "%{http_code} %{url_effective}", "-o"]).arg(to).arg("--").arg(url).output()?;
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    match s.split_once(' ') {
        Some(("200", end)) if o.status.success() => Ok(end.to_string()),
        _ => Err(format!("{} answered {} {}", host(url), clean(&s, 200), clean(&String::from_utf8_lossy(&o.stderr), 200)).into()),
    }
}

/// The first https address on the page that holds all words in this order.
fn find(page: &str, words: &[String]) -> Option<String> {
    page.match_indices("https://").map(|(i, _)| &page[i..]).map(|s| &s[..s.find(|c: char| c.is_whitespace() || "\"'<>\\".contains(c)).unwrap_or(s.len())]).find(|u| {
        let mut r = *u;
        words.iter().all(|w| match r.find(w.as_str()) {
            Some(i) => {
                r = &r[i + w.len()..];
                true
            }
            None => false,
        })
    }).map(|u| u.replace("&amp;", "&"))
}

fn print(p: &Path) -> Result<([u8; 32], u64), Error> {
    let (mut f, mut h, mut b, mut n) = (std::fs::File::open(p)?, Sha::new(), vec![0; 1 << 20], 0);
    loop {
        let k = f.read(&mut b)?;
        if k == 0 {
            return Ok((h.end(), n));
        }
        if n == 0 && !b[..k].starts_with(b"MZ") {
            return Err("this is no program for Windows".into());
        }
        n += k as u64;
        h.add(&b[..k]);
    }
}

/// Who signed it, if Windows says that the signature is valid.
fn signer(p: &Path) -> Result<String, Error> {
    let ps = "$s=Get-AuthenticodeSignature -LiteralPath $env:KF_FILE; \"$($s.Status)|$($s.SignerCertificate.GetNameInfo('SimpleName',$false))\"";
    let o = Command::new("pwsh").args(["-NoProfile", "-NonInteractive", "-Command", ps]).env("KF_FILE", p).output()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    match s.split_once('|') {
        Some(("Valid", n)) if !n.is_empty() => Ok(n.to_string()),
        _ => Err(format!("Windows does not find the signature valid: {}", clean(&s, 100)).into()),
    }
}

fn same_signer(want: &str, is: &str) -> bool {
    want == is || want == &hex(&sha(is.as_bytes()))[..16]
}

fn look(l: &Loader, dir: &Path) -> Result<([u8; 32], u64, String), Error> {
    let mut address = l.address.clone();
    if !l.find.is_empty() {
        let p = dir.join("page.txt");
        curl(&address, &p, "3000000")?;
        let page = String::from_utf8_lossy(&std::fs::read(&p)?).into_owned();
        address = find(&page, &l.find).ok_or_else(|| format!("no address with {:?} on the page of {}", l.find, host(&l.address)))?;
    }
    let mut first = None;
    for _ in 0..if l.kind == "same" { 2 } else { 1 } {
        let f = dir.join("fetched.exe");
        curl(&address, &f, "60000000")?;
        let p = print(&f)?;
        if p.1 < 50_000 {
            return Err(format!("only {} bytes", p.1).into());
        }
        if first.is_none() {
            let s = signer(&f)?;
            if !same_signer(&l.signer, &s) {
                return Err(format!("another signer than expected (first signs of its SHA-256: {})", &hex(&sha(s.as_bytes()))[..16]).into());
            }
        }
        std::fs::remove_file(&f)?;
        if first.is_some_and(|x| x != p) {
            return Err("two fetches gave two different files".into());
        }
        first = Some(p);
    }
    let (p, n) = first.ok_or("not fetched")?;
    Ok((p, n, host(&address)))
}

/// Puts what was found into the text of own.tsv: a new line, or a later day in the line that is there.
pub fn remember(own: &str, l: &Loader, print: &[u8; 32], size: u64, host: &str, today: i64) -> String {
    let (h, d) = (hex(print), day_text(today));
    let mut done = false;
    let mut out: Vec<String> = own
        .lines()
        .map(|t| {
            let f: Vec<&str> = t.split('\t').collect();
            if f.len() == 9 && f[0] == h && f[4] == l.id {
                done = true;
                return [f[0], f[1], f[2], &d, f[4], f[5], f[6], f[7], f[8]].join("\t");
            }
            t.to_string()
        })
        .collect();
    if !done {
        out.push([&h, &size.to_string(), &d, &d, &l.id, &l.name, &l.maker, host, &l.file].join("\t"));
    }
    out.join("\n") + "\n"
}

/// Gives back the new own.tsv, the new visitor.tsv and remarks. A loader that fails is left as it was.
pub fn run(list: &[Loader], own: &str, visitor: &str, today: i64, dir: PathBuf) -> Result<(String, String, Vec<String>), Error> {
    if std::env::var("KNOWNFILE_FETCH").as_deref() != Ok("yes") {
        return Err("programs are fetched only on GitHub's computers (KNOWNFILE_FETCH=yes)".into());
    }
    std::fs::create_dir_all(&dir)?;
    let (mut own, mut visitor, mut remarks) = (own.to_string(), visitor.to_string(), vec![]);
    for l in list {
        let r = look(l, &dir);
        let _ = std::fs::remove_file(dir.join("fetched.exe"));
        match r {
            Ok((p, n, h)) if l.kind == "same" => {
                own = remember(&own, l, &p, n, &h, today);
                eprintln!("{:<14} {n:>9} bytes  {}", l.id, &hex(&p)[..16]);
            }
            Ok((_, n, _)) => {
                visitor = visitor.lines().map(|t| {
                    let mut f: Vec<String> = t.split('\t').map(str::to_string).collect();
                    if f.len() == 5 && !t.starts_with('#') && f[0] == l.file.to_lowercase() && f[2] == l.signer {
                        f[3] = day_text(today);
                    }
                    f.join("\t") + "\n"
                }).collect();
                eprintln!("{:<14} {n:>9} bytes  signer as before", l.id);
            }
            Err(e) => remarks.push(format!("{}: {e}", l.id)),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    // Somebody should hear about a loader that has not been seen for a month
    for l in list.iter().filter(|l| l.kind == "same") {
        let last = own.lines().map(|t| t.split('\t').collect::<Vec<_>>()).filter(|f| f.len() == 9 && f[4] == l.id).filter_map(|f| day_number(f[3])).max().unwrap_or(0);
        if today - last > 30 {
            remarks.push(format!("{}: not seen since {}", l.id, day_text(last)));
        }
    }
    Ok((own, visitor, remarks))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remembers() {
        let l = Loader { id: "edge".into(), kind: "same".into(), name: "Microsoft Edge".into(), maker: "Microsoft".into(), file: "E.exe".into(), signer: "M".into(), address: "https://a.com/".into(), find: vec![] };
        let a = remember("#head\n", &l, &[1; 32], 9, "a.com", 20_000);
        let b = remember(&a, &l, &[1; 32], 9, "a.com", 20_001);
        let c = remember(&b, &l, &[2; 32], 9, "a.com", 20_002);
        assert_eq!((a.lines().count(), b.lines().count(), c.lines().count()), (2, 2, 3));
        assert!(b.contains("2024-10-04\t2024-10-05"));
        let v = crate::join::own(&c).unwrap();
        assert_eq!((v[0].state.as_str(), v[1].state.as_str()), ("old", ""));
    }
    #[test]
    fn finds_an_address() {
        let w = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let p = r#"<a href="https://x.com/other.exe"> <a href='https://sourceforge.net/p/pidgin-2.exe?a=1&amp;b=2'>"#;
        assert_eq!(find(p, &w("sourceforge.net pidgin .exe")).as_deref(), Some("https://sourceforge.net/p/pidgin-2.exe?a=1&b=2"));
        assert_eq!(find(p, &w("pidgin sourceforge.net")), None);
        assert!(same_signer("Spotify AB", "Spotify AB") && !same_signer("Spotify AB", "Spotify A") && same_signer(&hex(&sha(b"X"))[..16], "X"));
    }
    #[test]
    fn never_here() {
        if std::env::var("KNOWNFILE_FETCH").is_err() {
            assert!(run(&[], "", "", 0, std::env::temp_dir().join("kf-never")).is_err());
        }
    }
}
