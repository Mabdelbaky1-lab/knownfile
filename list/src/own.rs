//! Our own daily look at small loaders that are in no list. Runs only on GitHub's computers (`KNOWNFILE_FETCH=yes`).
//! A file is fetched twice, counted, its signature is checked by Windows, and it is deleted. It is never started.
//!
//! Some loaders carry data for each visitor in their signature part. Then no two are the same, but the fingerprint without that part is
//! (tried on 28 December 2026 with Chrome, Dropbox, Opera and Edge). Such lines have the list `own-part`.
use crate::git::Error;
use crate::sha::{hex, sha, Sha};
use knownfile_core::pe::Unsigned;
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

/// Some makers give a small old loader to unknown programs, so for those made for a visitor we say what a browser says.
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

fn curl(url: &str, to: &Path, most: &str, who: &str) -> Result<String, Error> {
    let _ = std::fs::remove_file(to);
    let o = Command::new("curl").args(["-sSL", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "10", "--max-filesize", most, "-m", "240", "--retry", "2", "-A", who, "-w", "%{http_code} %{url_effective}", "-o"]).arg(to).arg("--").arg(url).output()?;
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

/// What we keep of a file.
#[derive(PartialEq, Clone, Debug)]
struct Seen {
    /// Fingerprint of the whole file.
    whole: [u8; 32],
    /// Fingerprint without the signature part ("Authenticode"): the same for every visitor.
    part: [u8; 32],
    size: u64,
}

fn count(p: &Path) -> Result<Seen, Error> {
    let (mut f, mut h, mut u, mut b, mut n) = (std::fs::File::open(p)?, Sha::new(), Unsigned::new(), vec![0; 1 << 20], 0);
    loop {
        let k = f.read(&mut b)?;
        if k == 0 {
            let part = u.end().ok_or("the signature does not reach to the end of the file")?;
            return Ok(Seen { whole: h.end(), part, size: n });
        }
        if n == 0 && !b[..k].starts_with(b"MZ") {
            return Err("this is no program for Windows".into());
        }
        n += k as u64;
        h.add(&b[..k]);
        u.add(&b[..k]);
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

/// May this file stand in the list as fetched by us? `signer`: the name that Windows finds valid, or why not. `before`: the first of the two fetches.
fn accept(l: &Loader, p: &Seen, signer: &Result<String, String>, before: Option<&Seen>) -> Result<(), String> {
    if p.size < 50_000 {
        return Err(format!("only {} bytes", p.size));
    }
    // Windows counts the fingerprint without the signature part too, and finds the signature valid only if it is the signed one
    let s = signer.as_ref().map_err(Clone::clone)?;
    if !same_signer(&l.signer, s) {
        return Err(format!("another signer than expected (first signs of its SHA-256: {})", &hex(&sha(s.as_bytes()))[..16]));
    }
    if before.is_some_and(|x| x.part != p.part || (l.kind == "same" && x != p)) {
        return Err("two fetches gave two different files".into());
    }
    Ok(())
}

/// Fetches an address into a file and gives the address at the end of the way. The tests put something else in its place.
type Fetch<'a> = &'a dyn Fn(&str, &Path, &str, &str) -> Result<String, Error>;
type Signer<'a> = &'a dyn Fn(&Path) -> Result<String, Error>;

fn look(l: &Loader, dir: &Path, curl: Fetch, signer: Signer) -> Result<(Seen, String), Error> {
    let who = if l.kind == "visitor" { BROWSER } else { "curl/8" };
    let mut address = l.address.clone();
    if !l.find.is_empty() {
        let p = dir.join("page.txt");
        curl(&address, &p, "3000000", who)?;
        let page = String::from_utf8_lossy(&std::fs::read(&p)?).into_owned();
        address = find(&page, &l.find).ok_or_else(|| format!("no address with {:?} on the page of {}", l.find, host(&l.address)))?;
    }
    let mut first: Option<Seen> = None;
    for _ in 0..2 {
        let f = dir.join("fetched.exe");
        curl(&address, &f, "120000000", who)?;
        let p = count(&f)?;
        accept(l, &p, &signer(&f).map_err(|e| e.to_string()), first.as_ref())?;
        std::fs::remove_file(&f)?;
        first = Some(p);
    }
    Ok((first.ok_or("not fetched")?, host(&address)))
}

/// Puts what was found into the text of own.tsv: a new line, or a later day in the line that is there.
pub fn remember(own: &str, l: &Loader, kind: &str, print: &[u8; 32], size: u64, host: &str, today: i64) -> String {
    let (h, d) = (hex(print), day_text(today));
    let mut done = false;
    let mut out: Vec<String> = own
        .lines()
        .map(|t| {
            let f: Vec<&str> = t.split('\t').collect();
            if f.len() == 10 && f[0] == h && f[4] == l.id && f[9] == kind {
                done = true;
                return [f[0], f[1], f[2], &d, f[4], f[5], f[6], f[7], f[8], f[9]].join("\t");
            }
            t.to_string()
        })
        .collect();
    if !done {
        out.push([&h, &size.to_string(), &d, &d, &l.id, &l.name, &l.maker, host, &l.file, kind].join("\t"));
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
        let r = look(l, &dir, &curl, &signer);
        let _ = std::fs::remove_file(dir.join("fetched.exe"));
        match r {
            Ok((p, h)) => {
                if l.kind == "same" {
                    own = remember(&own, l, "whole", &p.whole, p.size, &h, today);
                }
                own = remember(&own, l, "part", &p.part, p.size, &h, today);
                eprintln!("{:<14} {:>9} bytes  {}  without signature {}", l.id, p.size, &hex(&p.whole)[..16], &hex(&p.part)[..16]);
                visitor = visitor.lines().map(|t| {
                    let mut f: Vec<String> = t.split('\t').map(str::to_string).collect();
                    if f.len() == 5 && !t.starts_with('#') && f[0] == l.file.to_lowercase() && f[2] == l.signer {
                        f[3] = day_text(today);
                    }
                    f.join("\t") + "\n"
                }).collect();
            }
            Err(e) => remarks.push(format!("{}: {e}", l.id)),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    // Somebody should hear about a loader that has not been seen for a month
    for l in list {
        let last = own.lines().map(|t| t.split('\t').collect::<Vec<_>>()).filter(|f| f.len() == 10 && f[4] == l.id).filter_map(|f| day_number(f[3])).max().unwrap_or(0);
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
        let a = remember("#head\n", &l, "whole", &[1; 32], 9, "a.com", 20_000);
        let b = remember(&a, &l, "whole", &[1; 32], 9, "a.com", 20_001);
        let c = remember(&b, &l, "whole", &[2; 32], 9, "a.com", 20_002);
        assert_eq!((a.lines().count(), b.lines().count(), c.lines().count()), (2, 2, 3));
        assert!(b.contains("2024-10-04\t2024-10-05"));
        let v = crate::join::own(&c).unwrap();
        assert_eq!((v[0].state.as_str(), v[1].state.as_str()), ("old", ""));
        let v = crate::join::own(&remember(&c, &l, "part", &[3; 32], 9, "a.com", 20_009)).unwrap();
        assert_eq!((v[1].state.as_str(), v[2].list.as_str()), ("", "own-part"), "the two kinds do not push each other out");
    }
    /// The whole way of a loader, with made-up files instead of the internet and a made-up Windows. No line may come out of it unless
    /// everything is right: what stands in the list as "fetched by us" is called known at once.
    #[test]
    fn only_the_right_signer_twice_the_same_and_not_too_small() {
        let small = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/part/1.bin")).unwrap();
        // the same loader with 60,000 more bytes before its signature part
        let grown = |fill: u8, note: u8| {
            let mut b = [&small[..5000], &vec![fill; 60_000], &small[5000..]].concat();
            b[216..220].copy_from_slice(&65_000u32.to_le_bytes());
            *b.last_mut().unwrap() = note;
            b
        };
        let dir = std::env::temp_dir().join(format!("kf-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let try_it = |kind: &str, files: [Vec<u8>; 2], signs: &dyn Fn() -> Result<String, Error>| {
            let l = Loader { id: "x".into(), kind: kind.into(), name: "X".into(), maker: "X".into(), file: "X.exe".into(), signer: "Good Maker".into(), address: "https://a.com/x".into(), find: vec![] };
            let n = std::cell::Cell::new(0);
            let r = look(&l, &dir, &|_, to, _, _| { std::fs::write(to, &files[n.replace(n.get() + 1)])?; Ok("https://b.com/x".into()) }, &|_| signs());
            r.map(|(p, h)| (p.size, h)).map_err(|e| e.to_string())
        };
        let (a, visitor, other) = (grown(b' ', 1), grown(b' ', 2), grown(b'x', 1));
        let good = || Ok("Good Maker".to_string());
        let size = a.len() as u64;
        assert_eq!(try_it("same", [a.clone(), a.clone()], &good), Ok((size, "a.com".to_string())));
        assert_eq!(try_it("visitor", [a.clone(), visitor.clone()], &good), Ok((size, "a.com".to_string())), "only the notes for the visitor differ");
        for (what, r) in [
            ("another signer", try_it("same", [a.clone(), a.clone()], &|| Ok("Bad Maker".into()))),
            ("another signer", try_it("visitor", [a.clone(), a.clone()], &|| Ok("Bad Maker".into()))),
            ("not find the signature", try_it("same", [a.clone(), a.clone()], &|| Err("Windows does not find the signature valid".into()))),
            ("two different", try_it("same", [a.clone(), visitor], &good)),
            ("two different", try_it("visitor", [a, other], &good)),
            ("only 5136 bytes", try_it("same", [small.clone(), small.clone()], &good)),
        ] {
            assert!(r.as_ref().is_err_and(|e| e.contains(what)), "{what}: {r:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn two_loaders_one_program() {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/part/");
        let seen: Vec<Seen> = ["1.bin", "2.bin"].iter().map(|f| count(&Path::new(d).join(f)).unwrap()).collect();
        let t = std::fs::read_to_string(format!("{d}expected.tsv")).unwrap();
        for (l, s) in t.lines().skip(1).zip(&seen) {
            assert_eq!(l.split('\t').skip(2).collect::<Vec<_>>(), [hex(&s.whole), hex(&s.part)]);
        }
        assert!(seen[0].part == seen[1].part && seen[0].whole != seen[1].whole);
        assert!(count(&Path::new(d).join("expected.tsv")).is_err());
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
