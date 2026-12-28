//! The values that must come out (SPEC, chapter 7), and the made-up files of samples/.
mod common;
use common::*;
use knownfile_core::json::{self, J};
use knownfile_core::list::{read_names, read_piece, Entry, Line};
use knownfile_core::sha::{hex, unhex, Sha};
use knownfile_core::{cloth, day, github, name};

const SEVEN_ZIP: &str = "9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec";
const DAY: &str = "2026-12-28";

#[test]
fn fingerprint() {
    assert_eq!(hex(&Sha::of(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(hex(&Sha::of(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    let million = vec![b'a'; 1_000_000];
    for step in [1, 63, 64, 65, 1000, 1_000_000] {
        let mut s = Sha::new();
        million.chunks(step).for_each(|c| s.add(c));
        assert_eq!(hex(&s.end()), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0", "steps of {step}");
    }
}

#[test]
fn the_sample_files() {
    let table = std::fs::read_to_string(samples().join("expected.tsv")).unwrap();
    let mut n = 0;
    for line in table.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        let name = json::read(f[1]).unwrap().str().to_owned();
        let content = std::fs::read(samples().join("files").join(f[0])).unwrap();
        let before = ask({
            let mut q = json::Fields::default();
            q.texts(&[("do", "before"), ("name", &name)]).nums(&[("size", content.len() as i64)]);
            q.done()
        });
        let this = file(&name, &content);
        assert_eq!(this.hash, f[3]);
        let key = match before.get("key").text() {
            Some(k) => k.to_owned(),
            None => decide(&this, DAY, &from_samples).0.get("key").str().to_owned(),
        };
        assert_eq!(key, f[2], "{line}");
        n += 1;
    }
    assert_eq!(n, 41);
}

#[test]
fn names_as_in_the_list() {
    let table = std::fs::read_to_string(samples().join("names.tsv")).unwrap();
    for line in table.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        let (from, to) = (json::read(f[0]).unwrap(), json::read(f[1]).unwrap());
        if from.str() == "a (1).tar.gz" {
            assert_eq!(name::tidy(from.str()), "a.tar.gz"); // agreed with the list: both endings count as one
            continue;
        }
        assert_eq!(name::tidy(from.str()), to.str());
        assert_eq!(name::key(from.str()), f[2]);
    }
    for (from, to) in [
        ("Setup - Copy (2).exe", "setup.exe"),
        ("Setup - Copy - Copy.exe", "setup.exe"),
        ("Setup - نسخة (2).exe", "setup.exe"),
        ("Setup (٢).exe", "setup.exe"),
        ("(1).exe", ".exe"),
        ("a().exe", "a().exe"),
        ("a (1b).exe", "a (1b).exe"),
        ("", ""),
        (".", "."),
        ("...", "..."),
        ("برنامج (1).EXE", "برنامج.exe"),
    ] {
        assert_eq!(name::tidy(from), to);
        assert_eq!(name::tidy(&name::tidy(from)), name::tidy(from));
    }
}

fn real(path: &str) -> Option<String> {
    match path {
        "now.json" => Some(r#"{"form":1,"day":"2026-12-28","earliest":"2026-12-28","name_signs":3}"#.to_owned()),
        "visitor.tsv" => from_samples(path),
        _ => std::fs::read_to_string(samples().join("real").join(path)).ok(),
    }
}

fn by_hash(hash: &str, today: &str) -> (J, Vec<String>) {
    decide(&File { name: "x.exe".into(), hash: hash.into(), head: b"MZ\0\0".to_vec(), content: vec![] }, today, &real)
}

#[test]
fn real_entries() {
    let (a, asked) = by_hash(SEVEN_ZIP, DAY);
    let e = a.get("entry");
    assert_eq!((a.get("key").str(), a.get("how").str(), a.get("tone").str(), a.get("exit").num()), ("known", "list", "blue", Some(0)));
    assert_eq!(
        (e.get("src").str(), e.get("day").str(), e.get("name").str(), e.get("ver").str()),
        ("winget", "2026-11-07", "7-Zip", "26.06")
    );
    assert_eq!(e.get("url").str(), "https://github.com/microsoft/winget-pkgs/tree/master/manifests/7/7zip/7zip/26.06");
    assert_eq!(asked, ["now.json", "p/9b6.txt"]);

    let zeros = "0".repeat(32);
    for (first, day, state_day, issue) in [
        ("53366338d258b8538ec1e7c673655de7", "2026-11-22", "2026-11-26", "489061"),
        ("10740116534a16fb23a5fd373d0f043b", "2026-09-08", "2026-10-15", "452788"),
    ] {
        let a = by_hash(&(first.to_owned() + &zeros), DAY).0;
        let e = a.get("entry");
        assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("withdrawn", "red", Some(5)));
        assert_eq!((e.get("day").str(), e.get("sday").str()), (day, state_day));
        assert_eq!(e.get("link").str(), format!("https://github.com/microsoft/winget-pkgs/issues/{issue}"));
    }
    // one sign less that fits is no match
    let near = "9b697f65ecc2d9b0152f5ee96d72dde4".to_owned() + &zeros;
    assert_eq!(by_hash(&near, DAY).0.get("key").str(), "listfail"); // no name piece here: no answer, not "unknown"
}

fn piece(which: &str, day: &str, lines: &[&str]) -> String {
    let mut lines = lines.to_vec();
    lines.sort();
    format!("#knownfile 1 {which} {day} {}\n{}", lines.len(), lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}

/// A small list around one file. `lines` without the fingerprint; `{}` stands for its rest.
fn around(f: &File, lines: &[&str], list_day: &str, today: &str) -> J {
    let which = &f.hash[..3];
    let lines: Vec<String> = lines.iter().map(|l| l.replace("{}", &f.hash[3..32])).collect();
    let text = piece(which, list_day, &lines.iter().map(String::as_str).collect::<Vec<_>>());
    let path = format!("p/{which}.txt");
    decide(f, today, &|p| match p {
        "now.json" => Some(format!(r#"{{"form":1,"day":"{list_day}","earliest":"2020-01-01","name_signs":3}}"#)),
        p if p == path => Some(text.clone()),
        p if p.starts_with("n/") => Some(piece(p.trim_end_matches(".txt"), list_day, &[])),
        _ => None,
    })
    .0
}

fn doubts(a: &J) -> String {
    a.get("doubts").list().iter().map(J::str).collect::<Vec<_>>().join(" ")
}

const CURRENT: &str = "{}\t\t2026-01-01\t\twinget\tA.B\t1.0\tx64\ta.org\tProgram\t\tb-1.0.exe\t";
const YOUNG: &str = "{}\t\t2026-12-27\t\tscoop-Main\tb\t1.0\t\ta.org\tb\t\tb-1.0.exe\t";
const OLD: &str = "{}\told\t2025-01-01\t\tcask\tb\t0.9\t\ta.org\tOther\t\tb-0.9.dmg\t";
const REPLACED: &str = "{}\treplaced\t2026-11-02\t2026-11-20\twinget\tA.B\t1.0\tx64\ta.org\tProgram\t\tb-1.0.exe\t";
const WITHDRAWN: &str = "{}\twithdrawn\t2026-11-22\t2026-11-26\twinget\tC.D\t1.0\tx64\ta.org\tProgram\t\tb-1.0.exe\thttps://a.org/1";

#[test]
fn several_lines_for_one_fingerprint() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let key = |lines: &[&str]| around(&f, lines, DAY, DAY).get("key").str().to_owned();
    assert_eq!(key(&[CURRENT]), "known");
    assert_eq!(key(&[YOUNG]), "fresh");
    assert_eq!(key(&[YOUNG, CURRENT]), "known"); // one list has watched it for a year
    assert_eq!(key(&[OLD]), "old");
    assert_eq!(key(&[OLD, YOUNG]), "fresh");
    assert_eq!(key(&[OLD, CURRENT]), "known");
    assert_eq!(key(&[REPLACED]), "replaced");
    assert_eq!(key(&[REPLACED, YOUNG]), "replaced"); // another list does not make up for it
    assert_eq!(key(&[REPLACED, CURRENT]), "known"); // the same list still has the file
    for others in [&[CURRENT][..], &[YOUNG], &[OLD], &[REPLACED], &[CURRENT, YOUNG, OLD, REPLACED]] {
        let mut all = others.to_vec();
        all.push(WITHDRAWN);
        assert_eq!(key(&all), "withdrawn");
    }
    let a = around(&f, &[CURRENT, CURRENT, OLD, YOUNG], DAY, DAY);
    let also: Vec<&str> = a.get("also").list().iter().map(|e| e.get("name").str()).collect();
    assert_eq!(also, ["b", "Other"], "other programs, each once, without the first one");
}

#[test]
fn seven_days() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let at = |came: &str, list_day: &str, today: &str| around(&f, &[&YOUNG.replace("2026-12-27", came)], list_day, today);
    assert_eq!(at("2026-12-22", DAY, DAY).get("key").str(), "fresh"); // 6 days
    assert_eq!(at("2026-12-21", DAY, DAY).get("key").str(), "known"); // 7 days
    assert_eq!(at("2026-12-22", DAY, DAY).get("later").str(), "2026-12-29");
    assert_eq!(at("", DAY, DAY).get("key").str(), "known"); // day not known
    assert_eq!(at("2027-01-05", DAY, DAY).get("key").str(), "fresh"); // after the day of the list
                                                                      // A clock that runs years ahead does not make a new file look old, one that stands still changes nothing.
    assert_eq!(at("2026-12-27", DAY, "2031-01-01").get("key").str(), "fresh");
    assert_eq!(at("2026-12-01", DAY, "2009-01-01").get("key").str(), "known");
    // Two weeks later nobody can say whether the file is still on the list. The year is the case of a project that nobody looks after any more.
    for (today, tone, exit) in [("2027-01-11", "blue", 0), ("2027-01-12", "gold", 4), ("2027-12-28", "gold", 4)] {
        let a = at("2026-12-01", DAY, today);
        assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("known", tone, Some(exit)), "{today}");
        assert_eq!(doubts(&a), if exit == 0 { "" } else { "aged" });
        let a = around(&f, &[OLD], DAY, today);
        assert_eq!((a.get("key").str(), a.get("exit").num()), ("old", Some(exit)), "{today}");
        assert_eq!(around(&f, &[WITHDRAWN], DAY, today).get("key").str(), "withdrawn");
    }
    // The list has stood still for ten days: say so, and do not send people back to a day that is over.
    let a = at("2026-12-17", "2026-12-18", DAY);
    assert_eq!((a.get("key").str(), a.get("stale").yes(), a.get("later").str()), ("fresh", true, "2026-12-29"));
    assert!(!at("2026-12-01", "2026-12-26", DAY).get("stale").yes());
    assert!(at("2026-12-01", "2026-12-25", DAY).get("stale").yes());
    for own in ["own", "github"] {
        let a = around(&f, &[&YOUNG.replace("scoop-Main", own)], DAY, DAY);
        assert_eq!((a.get("key").str(), a.get("how").str()), ("known", own));
    }
}

#[test]
fn another_file_took_its_place() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let (which, new) = (f.hash[..3].to_owned(), "abc".to_owned() + &"1".repeat(29));
    let key = name::key("b-1.0.exe");
    let run = |new_line: &str, names: bool| {
        decide(&f, DAY, &|p| match p {
            _ if p == format!("p/{which}.txt") => Some(piece(&which, DAY, &[&REPLACED.replace("{}", &f.hash[3..32])])),
            "p/abc.txt" => Some(piece("abc", DAY, &[&new_line.replace("{}", &new[3..])])),
            _ if p.starts_with("n/") && names => Some(piece(&format!("n/{}", &key[..3]), DAY, &[&format!("{key}\t{new}")])),
            _ => None,
        })
        .0
    };
    let a = run(CURRENT, true);
    assert_eq!((a.get("key").str(), a.get("now").get("hash").str()), ("replaced", new.as_str()));
    for (line, names) in [(CURRENT, false), (OLD, true), ("broken", true), (&*CURRENT.replace("A.B", "X.Y"), true)] {
        let a = run(line, names);
        assert_eq!(a.get("key").str(), "replaced", "the answer stands without the other one");
        assert!(a.get("now").is_null());
    }
}

#[test]
fn a_leftover_piece_is_fetched_again_once() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let which = f.hash[..3].to_owned();
    for (second, key) in [(DAY, "known"), ("2026-12-27", "listfail")] {
        let times = std::cell::Cell::new(0);
        let (a, asked) = decide(&f, DAY, &|p| match p {
            "now.json" => Some(r#"{"form":1,"earliest":"2026-12-28"}"#.into()),
            _ if p == format!("p/{which}.txt") => {
                times.set(times.get() + 1);
                Some(piece(&which, if times.get() == 1 { "2026-12-20" } else { second }, &[&CURRENT.replace("{}", &f.hash[3..32])]))
            }
            _ => None,
        });
        assert_eq!((a.get("key").str(), asked.len()), (key, 4), "the day and the piece, both twice");
    }
    // a later form of the list is not guessed at
    let a = decide(&f, DAY, &|p| if p == "now.json" { Some(r#"{"form":2}"#.into()) } else { real(p) }).0;
    assert_eq!(a.get("key").str(), "listfail");
}

/// A report came in, and some store on the way still holds the piece from before it.
#[test]
fn a_piece_from_before_the_report() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let which = f.hash[..3].to_owned();
    let now = r#"{"form":1,"day":"2026-12-28","earliest":"2026-12-26","edition":"0000000b"}"#;
    let old = |day: &str| piece(&which, day, &[&CURRENT.replace("{}", &f.hash[3..32])]);
    let new = piece(&which, DAY, &[&WITHDRAWN.replace("{}", &f.hash[3..32])]).replacen(" 1\n", " 1 0000000b\n", 1);
    let same_day = old(DAY).replacen(" 1\n", " 1 0000000a\n", 1);
    for first in [old("2026-12-26"), old("2026-12-27"), same_day.clone(), old(DAY)] {
        // the second question goes past the store
        let times = std::cell::Cell::new(0);
        let look = |second: &str| {
            times.set(0);
            decide(&f, DAY, &|p| match p {
                "now.json" => Some(now.into()),
                _ if p.starts_with("p/") => {
                    times.set(times.get() + 1);
                    Some(if times.get() == 1 { first.clone() } else { second.to_owned() })
                }
                _ => None,
            })
            .0
        };
        assert_eq!(look(&new).get("key").str(), "withdrawn");
        let a = look(&first);
        assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("known", "gold", Some(4)), "still the old one: never blue");
        assert_eq!(doubts(&a), "behind");
    }
    // now.json did not come: nobody knows whether the piece is the newest
    let a = decide(&f, DAY, &|p| p.starts_with("p/").then(|| old(DAY))).0;
    assert_eq!((a.get("key").str(), a.get("exit").num(), doubts(&a).as_str()), ("known", Some(4), "behind"));
    // now.json is the older of the two: that is fine
    let a = decide(&f, DAY, &|p| Some(if p == "now.json" { now.replace("-28", "-27") } else { old(DAY) })).0;
    assert_eq!((a.get("key").str(), a.get("exit").num()), ("known", Some(0)));
}

/// The program is real and on the list, the name is the lie.
#[test]
fn a_disguise_that_a_list_knows() {
    let kinds: [(&str, &[u8]); 7] = [
        ("invoice-2026.pdf.exe", b"MZ\0 one"),
        ("photo\u{202e}gnp.exe", b"MZ\0 one"),
        ("contract.pdf", b"MZ\0 one"),
        ("\u{62f}\u{639}\u{648}\u{629}.pdf.apk", b"PK\x03\x04 one"),
        ("photo.jpg.iso", b"one"),
        ("invoice.docm.exe", b"MZ\0 one"),
        ("bill.pdf.settingcontent-ms", b"one"),
    ];
    for (name, content) in kinds {
        let f = file(name, content);
        for line in [CURRENT, YOUNG, OLD, REPLACED] {
            let a = around(&f, &[line], DAY, DAY);
            assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("disguised", "red", Some(5)), "{name}");
            assert!(["Program", "b", "Other"].contains(&a.get("entry").get("name").str()));
        }
        let a = around(&f, &[CURRENT, WITHDRAWN], DAY, DAY);
        assert_eq!(a.get("key").str(), "withdrawn", "the report comes first");
        assert!(around(&f, &[], DAY, DAY).get("entry").is_null());
    }
}

/// Marks that the daily job sets.
#[test]
fn entries_with_a_mark() {
    let f = file("b-1.0.exe", b"MZ\0 one");
    let marked = |line: &str, mark: &str| line.replace("\tProgram\t\t", &format!("\tProgram\t{mark}\t")).replace("\tOther\t\t", &format!("\tOther\t{mark}\t"));
    let look = |lines: &[&str]| {
        let a = around(&f, lines, DAY, DAY);
        (a.get("key").str().to_owned(), a.get("tone").str().to_owned(), a.get("exit").num(), doubts(&a))
    };
    let is = |key: &str, tone: &str, exit, doubts: &str| (key.to_owned(), tone.to_owned(), Some(exit), doubts.to_owned());
    let (stranger, said) = (marked(CURRENT, "maker"), marked(OLD, "said"));
    assert_eq!(look(&[&stranger]), is("known", "gold", 4, "maker"));
    assert_eq!(look(&[&stranger, &CURRENT.replace("A.B", "C.D")]), is("known", "blue", 0, ""), "the older publisher has the same file");
    assert_eq!(look(&[&said]), is("old", "gold", 4, "said"));
    assert_eq!(look(&[OLD]), is("old", "steel", 0, ""));
    assert_eq!(look(&[&marked(REPLACED, "said")]), is("replaced", "gold", 4, "said"));
    assert_eq!(look(&[&marked(WITHDRAWN, "said")]).0, "withdrawn");
}

#[test]
fn a_script_that_a_list_knows_by_name() {
    for (name, content, listed, key, why) in [
        ("Tool3-24.5.0-arm64.sh", &b"#!/bin/sh\nother"[..], true, "nameclue", ""),
        ("Tool3-24.5.0-arm64.sh", b"#!/bin/sh\nother", false, "script", "script"),
        ("install.sh", b"#!/bin/sh\nother", true, "script", "script"),
        ("x.msc", b"<?xml", true, "script", "starter"),
        ("x.docm", b"PK\x03\x04", true, "script", "macros"),
    ] {
        let (f, there) = (file(name, content), "abc".to_owned() + &"1".repeat(29));
        let k = name::key(name);
        let look = |names: bool| {
            decide(&f, DAY, &|p| match p {
                "now.json" => Some(r#"{"form":1}"#.into()),
                "p/abc.txt" => Some(piece("abc", DAY, &[&CURRENT.replace("{}", &there[3..])])),
                p if p.starts_with("n/") => names.then(|| piece(&format!("n/{}", &k[..3]), DAY, &if listed { vec![format!("{k}\t{there}")] } else { vec![] }.iter().map(String::as_str).collect::<Vec<_>>())),
                p => Some(piece(&p[2..5], DAY, &[])),
            })
            .0
        };
        let a = look(true);
        assert_eq!((a.get("key").str(), a.get("why").str()), (key, why), "{name}");
        assert_eq!(look(false).get("key").str(), "script", "without the names it stays a script");
    }
}

#[test]
fn files_for_phones() {
    for (name, phone) in [("game-1.2.apk", true), ("game.XAPK", true), ("game.ipa", true), ("game.exe", false), ("game.zip", false)] {
        let a = around(&file(name, b"PK\x03\x04 x"), &[], DAY, DAY);
        assert_eq!((a.get("key").str(), a.get("phone").yes()), ("unknown", phone), "{name}");
    }
}

#[test]
fn two_copies_prove_nothing() {
    let h = "a".repeat(64);
    let a = one(&[("do", "compare"), ("a", &h), ("b", &h)]);
    assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("same", "grey", Some(3)));
}

#[test]
fn loaders_with_a_version_in_the_name() {
    let table = "#knownfile 1 visitor 2026-12-28 2\nfirefox setup *.exe\tMozilla Firefox\tMozilla Corporation\t2026-12-28\twww.firefox.com\nx.exe\tX\t\t2026-12-28\tx.org\n";
    for (name, key) in [
        ("Firefox Setup 162.0.2.exe", "visitor"),
        ("Firefox Setup 162.0.2 (1).exe", "visitor"),
        ("X.exe", "visitor"),
        ("Firefox Setup 162.0.2.msi", "unknown"),
        ("My Firefox Setup 1.0.exe", "unknown"),
        ("firefox setup.exe", "unknown"),
        // the star stands for a version, not for any words
        ("Firefox Setup 163.0b4.exe", "visitor"),
        ("Firefox Setup 140.7.0esr.exe", "visitor"),
        ("Firefox Setup 999 (free).exe", "unknown"),
        ("Firefox Setup crack.exe", "unknown"),
        ("Firefox Setup .exe", "unknown"),
        ("xx.exe", "unknown"),
    ] {
        let f = file(name, b"MZ\0\0 made anew");
        let a = decide(&f, DAY, &|p| match p {
            "now.json" => None,
            "visitor.tsv" => Some(table.into()),
            _ => Some(piece(p.trim_start_matches("p/").trim_end_matches(".txt"), DAY, &[])),
        })
        .0;
        assert_eq!(a.get("key").str(), key, "{name}");
    }
}

#[test]
fn what_name_and_first_bytes_say() {
    use name::Kind::*;
    let mz = b"MZ\x90\0";
    for (n, head, kind) in [
        ("invoice.pdf.exe", &b"x"[..], Disguised("endings")),
        ("invoice.pdf (1).exe", b"x", Disguised("endings")),
        ("Invoice.PDF                       .SCR", b"x", Disguised("endings")),
        ("Invoice.pdf\u{2800}\u{3164}\u{200b}.exe", b"x", Disguised("endings")),
        ("Invoice.pdf______.exe", b"x", Disguised("endings")),
        ("فاتورة.pdf.exe", b"x", Disguised("endings")),
        ("paper.pdf", mz, Disguised("inside")),
        ("photo.JPG", b"\x7fELF", Disguised("inside")),
        ("photo\u{202e}gnp.exe", b"x", Disguised("turned")),
        ("photo\u{202e}gnp.bat", b"x", Disguised("turned")),
        ("photo\u{202e}exe.png", b"\x89PNG", Other),
        ("prices.csv", b"MZN;100;200", Other),
        ("prices.csv", mz, Disguised("inside")),
        ("run.bat", b"@echo off", Script("script")),
        ("install", b"#!/bin/sh\n", Script("script")),
        ("tool-installer.run", b"#!/bin/sh\n", Program),
        ("tool", b"\xcf\xfa\xed\xfe", Program),
        ("tool", b"\xca\xfe\xba\xbe\0\0\0\x02", Program),
        ("Main.class", b"\xca\xfe\xba\xbe\0\0\0\x41", Other),
        ("download", b"PK\x03\x04", Program),
        ("letter.docx", b"PK\x03\x04", Other),
        ("setup.exe", b"", Program),
        ("notes", b"hello", Other),
        ("", b"", Other),
        ("exe", b"", Other),
        ("برنامج.exe", b"x", Program),
        // a phone program that is dressed as an invitation, and everything else that installs or holds a program
        ("دعوة زفاف.pdf.apk", b"PK\x03\x04", Disguised("endings")),
        ("photo.jpg.apk", b"PK\x03\x04", Disguised("endings")),
        ("photo.jpg.xapk", b"PK\x03\x04", Disguised("endings")),
        ("invoice.pdf.jar", b"PK\x03\x04", Disguised("endings")),
        ("invoice.pdf.iso", b"", Disguised("endings")),
        ("invoice.pdf.img", b"", Disguised("endings")),
        ("invoice.pdf.vhdx", b"", Disguised("endings")),
        ("invoice.pdf.dmg", b"", Disguised("endings")),
        ("invoice.pdf.pkg", b"xar!", Disguised("endings")),
        ("invoice.pdf.msix", b"PK\x03\x04", Disguised("endings")),
        ("invoice.pdf.appx", b"PK\x03\x04", Disguised("endings")),
        ("invoice.pdf.py", b"", Disguised("endings")),
        ("invoice.pdf.command", b"", Disguised("endings")),
        ("invoice.pdf.reg", b"", Disguised("endings")),
        ("invoice.pdf.msc", b"<?xm", Disguised("endings")),
        ("invoice.pdf.settingcontent-ms", b"", Disguised("endings")),
        ("invoice.docm.exe", mz, Disguised("endings")),
        ("invoice.zip.exe", mz, Disguised("endings")),
        ("invoice.htm.exe", mz, Disguised("endings")),
        ("tool-1.2.apk", b"PK\x03\x04", Program),
        ("PortableGit-2.56.7z.exe", mz, Program),
        ("template.html.js", b"", Script("script")),
        ("build.zip.py", b"", Script("script")),
        ("report.pdf.url", b"", Script("starter")), // browsers name a link after its paper
        ("report.pdf.zip", b"PK\x03\x04", Program),
        ("report.msc", b"<?xm", Script("starter")),
        ("help.chm", b"ITSF", Script("starter")),
        ("setup.application", b"<?xm", Script("starter")),
        ("x.appref-ms", b"", Script("starter")),
        ("x.settingcontent-ms", b"", Script("starter")),
        ("x.jnlp", b"", Script("starter")),
        ("x.workflow", b"", Script("starter")),
        ("x.mobileconfig", b"<?xm", Script("starter")),
        ("x.docm", b"PK\x03\x04", Script("macros")),
        ("x.xlsm", b"PK\x03\x04", Script("macros")),
        ("addin.xll", mz, Program),
        ("x.air", b"PK\x03\x04", Program),
    ] {
        assert_eq!(name::kind(n, head), kind, "{n}");
    }
    for n in [
        "7z2606-x64.exe",
        "vlc-3.0.24-win64.exe",
        "npp.8.9.9.1.Installer.x64.exe",
        "jre-8u431-windows-x64.exe",
        "Git-2.56.1.2-64-bit.exe",
        "PDFCreator-6_3_1-Setup.exe",
    ] {
        assert!(name::numbered(n), "{n}");
    }
    for n in [
        "Docker.dmg",
        "DiscordSetup.exe",
        "OfficeSetup.exe",
        "LosslessCut-mac-x64.dmg",
        "tool-x86_64.exe",
        "tool-aarch64.dmg",
        "app-win32.zip",
        "ChromeSetup (125).exe",
        "vc_redist.x64.exe",
        "365-setup.exe",
    ] {
        assert!(!name::numbered(n), "{n}");
    }
}

#[test]
fn the_name_an_address_gives() {
    for (address, n) in [
        ("https://x.org/Firefox%20Setup%20162.0.2.exe?a=1#b", "Firefox Setup 162.0.2.exe"),
        ("https://downloads.sourceforge.net/project/keepass/KeePass-2.62-Setup.exe/download", "KeePass-2.62-Setup.exe"),
        ("https://x.org/", ""),
        ("https://x.org", ""),
        ("", ""),
        ("https://x.org/a%2Fb.exe", "a_b.exe"),
        ("https://x.org/100%.exe", "100%.exe"),
        ("https://x.org/%", "%"),
        ("https://x.org/%D9%85%D9%84%D9%81.exe", "ملف.exe"),
        ("https://x.org/%ff.exe", "\u{fffd}.exe"),
        ("https://x.org/a%C3%.exe", "a\u{fffd}%.exe"),
    ] {
        assert_eq!(name::from_address(address), n);
    }
}

#[test]
fn typed_fingerprints() {
    let line = format!("{SEVEN_ZIP} *7z2606-x64.exe");
    let gaps = SEVEN_ZIP.as_bytes().chunks(8).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(" ");
    for t in [
        SEVEN_ZIP,
        &SEVEN_ZIP.to_uppercase(),
        &format!("sha256:{SEVEN_ZIP}"),
        &format!("  {SEVEN_ZIP}\n"),
        &line,
        &gaps,
        &format!("SHA256 (7z.exe) = {SEVEN_ZIP}"),
    ] {
        assert_eq!(one(&[("do", "fingerprint"), ("text", t)]).get("hash").str(), SEVEN_ZIP, "{t}");
    }
    let two = format!("{SEVEN_ZIP}\n{}", "a".repeat(64));
    for (t, n) in
        [("", 0), ("abc", 3), (&SEVEN_ZIP[1..], 63), (&format!("{SEVEN_ZIP}0"), 65), (&"g".repeat(64), 64), (&two, 128), ("ملف", 3)]
    {
        let a = one(&[("do", "fingerprint"), ("text", t)]);
        assert!(a.get("hash").is_null());
        assert_eq!(a.get("n").num(), Some(n), "{t}");
    }
    // typed: a miss is a miss, no name is asked for
    let q = format!(
        r#"{{"do":"decide","name":"","hash":"9b6{}","typed":true,"today":"{DAY}","got":{{"now.json":{},"p/9b6.txt":{}}}}}"#,
        "0".repeat(61),
        J::Str(real("now.json").unwrap()).write(),
        J::Str(real("p/9b6.txt").unwrap()).write()
    );
    let a = json::read(&knownfile_core::ask(&q)).unwrap();
    assert_eq!((a.get("key").str(), a.get("listday").str()), ("unknown", DAY));
}

#[test]
fn pattern() {
    let [a, b] = cloth::motifs(SEVEN_ZIP).unwrap();
    // worked out by hand from the signs 9b 69 7f 65 ec c2 d9 b0
    let rows = ["#..##.##", ".##.#..#", ".#######", ".##..#.#", "###.##..", "##....#.", "##.##..#", "#.##...."];
    for y in 0..16 {
        let r = rows[y.min(15 - y)].as_bytes();
        for x in 0..16 {
            let (cell, c) = (a[y].as_bytes()[x], x.min(15 - x));
            assert_eq!(cell != b'.', r[c] == b'#', "row {y}, column {x}");
            let inner = (7 - y.min(15 - y)) + (7 - c) < 6;
            assert!(cell == b'.' || (cell == b'i') == inner);
        }
    }
    assert_ne!(a, b);
    for bad in ["", "9b", &"g".repeat(32), &"é".repeat(16), &("+".to_owned() + &"1".repeat(31))] {
        assert!(cloth::motifs(bad).is_none());
    }
}

#[test]
fn days() {
    for (text, n) in [("1970-01-01", 0), ("2000-02-29", 11016), ("2026-12-28", 20815), ("0000-03-01", -719468), ("9999-12-31", 2932896)] {
        assert_eq!(day::read(text), Some(n));
        assert_eq!(day::write(n), text);
    }
    for n in -5000..60000 {
        assert_eq!(day::read(&day::write(n)), Some(n));
    }
    for bad in
        ["2026-02-30", "2026-13-01", "2026-00-01", "2026-1-01", "2026-12-28 ", "+026-12-28", "", "٢٠٢٦-12-28", "2026-12-32", "1900-02-29"]
    {
        assert_eq!(day::read(bad), None, "{bad}");
    }
    assert_eq!(day::read("2026-12-28T10:00:00Z"), Some(20815));
    assert!(!day::exact("2026-12-28T10:00:00Z"));
}

#[test]
fn typed_addresses() {
    for t in [
        "ShareX/ShareX",
        "github.com/ShareX/ShareX",
        "https://github.com/ShareX/ShareX",
        " HTTPS://GitHub.com/ShareX/ShareX/ ",
        "www.github.com/ShareX/ShareX",
        "https://github.com/ShareX/ShareX.git",
        "git@github.com:ShareX/ShareX.git",
        "https://github.com/ShareX/ShareX/releases/download/v1/x.exe",
        "https://github.com/ShareX/ShareX#readme",
        "https://github.com/ShareX/ShareX?tab=readme",
        "\u{200e}github.com/ShareX/ShareX\u{200f}",
    ] {
        assert_eq!(github::repo_of(t).as_deref(), Some("ShareX/ShareX"), "{t}");
    }
    for t in [
        "",
        "ShareX",
        "github.com",
        "github.com/ShareX",
        "github.com/ShareX/",
        "github.com//ShareX",
        "https://evil.com/a/b",
        "https://evil.com/github.com/a/b",
        "https://github.com.evil.com/a/b",
        "https://github.com@evil.com/a/b",
        "evil.com/b",
        "a/b/c",
        "a/..",
        "github.com/a/..",
        "github.com/a/.",
        "github.com/../b",
        "github.com/a/b%2f..",
        "github.com/ShаreX/ShareX",
        "a b/c",
        "a/b\nc",
        "www.a/b",
        "https://a/b",
        "github.com/a/.git",
        &format!("{}/b", "a".repeat(40)),
        &format!("a/{}", "b".repeat(101)),
    ] {
        assert_eq!(github::repo_of(t), None, "{t}");
    }
    let a = one(&[("do", "repo"), ("text", "github.com/ShareX/ShareX")]);
    assert_eq!(a.get("project").str(), "https://api.github.com/repos/ShareX/ShareX");
    assert_eq!(a.get("releases").str(), "https://api.github.com/repos/ShareX/ShareX/releases?per_page=20&page=1");
    assert_eq!(one(&[("do", "repo"), ("text", "x")]).get("error").str(), "notgh");
}

#[test]
fn lines_are_written_as_they_are_read() {
    for which in ["842", "107", "9b6", "221", "533"] {
        let text = real(&format!("p/{which}.txt")).unwrap();
        let p = read_piece(&text, which).unwrap();
        let lines: Vec<String> = p.entries().map(|e| e.line().unwrap()).collect();
        assert!(!lines.is_empty());
        assert_eq!(lines, text.lines().skip(1).collect::<Vec<_>>());
    }
    for e in std::fs::read_dir(samples().join("list/v1/n")).unwrap() {
        let path = e.unwrap().path();
        let which = format!("n/{}", path.file_stem().unwrap().to_str().unwrap());
        read_names(&std::fs::read_to_string(&path).unwrap(), &which).unwrap();
    }
    let text = real("p/533.txt").unwrap();
    let good = read_piece(&text, "533").unwrap().entries().next().unwrap();
    let bad = |change: &dyn Fn(&mut Entry)| {
        let mut e = good.clone();
        change(&mut e);
        e.line().is_err()
    };
    assert!(bad(&|e| e.link.clear()), "no 'do not open' without a report");
    assert!(bad(&|e| e.link = "javascript:alert(1)".into()));
    assert!(bad(&|e| e.link = "http://a.org/1".into()));
    assert!(bad(&|e| e.state = "bad".into()));
    assert!(bad(&|e| e.state_day.clear()));
    assert!(bad(&|e| e.day = "2026-02-30".into()));
    assert!(bad(&|e| e.name = "a\tb".into()));
    assert!(bad(&|e| e.name = "a\nb".into()));
    assert!(bad(&|e| e.hash.make_ascii_uppercase()));
    assert!(bad(&|e| e.mark = "Some Maker".into()));
    assert!(bad(&|e| e.src.clear()));
}

#[test]
fn addresses_of_entries() {
    let e = |src: &str, id: &str, ver: &str| {
        let mut f = [""; 13];
        (f[4], f[5], f[6]) = (src, id, ver);
        Line { which: "000", f }.url()
    };
    assert_eq!(
        e("winget", "Notepad++.Notepad++", "8.9"),
        "https://github.com/microsoft/winget-pkgs/tree/master/manifests/n/Notepad%2b%2b/Notepad%2b%2b/8.9"
    );
    assert_eq!(e("cask", "blender", "5"), "https://formulae.brew.sh/cask/blender");
    assert_eq!(e("scoop-Main", "7zip", "5"), "https://github.com/ScoopInstaller/Main/blob/master/bucket/7zip.json");
    assert_eq!(e("github", "a/b", "5"), "https://github.com/a/b/releases");
    for (src, id, ver) in [
        ("winget", "a..b", "1"),
        ("winget", "A.B", ".."),
        ("github", "a/../b", "1"),
        ("own", "x", "1"),
        ("winget", "", "1"),
        ("cask", "..", "1"),
    ] {
        assert_eq!(e(src, id, ver), "", "{src} {id}");
    }
    assert_eq!(e("cask", "a/../../b?c#d", "1"), "https://formulae.brew.sh/cask/a%2f..%2f..%2fb%3fc%23d");
}

#[test]
fn hex_both_ways() {
    assert_eq!(unhex("00fF"), Some(vec![0, 255]));
    assert_eq!(unhex("0"), None);
    assert_eq!(unhex("0g"), None);
    assert_eq!(unhex("éé"), None);
}

/// Loaders that a maker makes anew for each visitor: the same program, never the same file.
#[test]
fn without_the_signature_part() {
    let table = std::fs::read_to_string(samples().join("part/expected.tsv")).unwrap();
    let rows: Vec<Vec<&str>> = table.lines().skip(1).map(|l| l.split('\t').collect()).collect();
    assert_eq!(rows.len(), 2);
    for r in &rows {
        let content = std::fs::read(samples().join("part").join(r[0])).unwrap();
        let f = file(r[1], &content);
        assert_eq!(f.hash, r[2]);
        let (a, asked) = decide(&f, "2026-12-28", &from_samples);
        assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("part", "steel", Some(4)), "{r:?}");
        assert_eq!(a.get("entry").get("hash").str(), &r[3][..32]);
        assert_eq!(asked.len(), 3, "the day, two pieces, and no name: {asked:?}");

        // the whole program has to be the same: every place that is not the checksum, the entry in the table or the signature
        let end = content.len() - 136;
        for at in [10, 151, 156, 215, 224, 4095, 4096, end - 1] {
            let mut c = content.clone();
            c[at] ^= 1;
            assert_ne!(decide(&file(r[1], &c), "2026-12-28", &around_part).0.get("key").str(), "part", "changed at {at}");
        }
        // something behind the signature, no signature, the name of a paper
        let more = [&content[..], b"x"].concat();
        assert_ne!(decide(&file(r[1], &more), "2026-12-28", &around_part).0.get("key").str(), "part");
        assert_ne!(decide(&file(r[1], &content[..end]), "2026-12-28", &around_part).0.get("key").str(), "part");
        assert_eq!(decide(&file("invoice.pdf", &content), "2026-12-28", &around_part).0.get("key").str(), "disguised");
        // the piece did not load: no answer, never a weaker one
        let gone = |p: &str| if p.starts_with(&format!("p/{}", &r[3][..3])) { None } else { around_part(p) };
        assert_eq!(decide(&f, "2026-12-28", &gone).0.get("key").str(), "listfail");
    }
    // The two kinds of lines never stand in for each other.
    let part = rows[0][3];
    let whole = File { name: "x.exe".into(), hash: part.into(), head: b"MZ".to_vec(), content: vec![] };
    assert_eq!(decide(&whole, "2026-12-28", &around_part).0.get("key").str(), "unknown");
    let content = std::fs::read(samples().join("part/1.bin")).unwrap();
    let other = |p: &str| around_part(p).map(|t| t.replace("\town-part\t", "\twinget\t"));
    assert_eq!(decide(&file("x.exe", &content), "2026-12-28", &other).0.get("key").str(), "unknown");
}

/// The samples, and an empty piece for every other place.
fn around_part(path: &str) -> Option<String> {
    let now = json::read(&from_samples("now.json").unwrap()).unwrap();
    from_samples(path)
        .or_else(|| Some(format!("#knownfile 1 {} 2026-12-28 0 {}\n", path.trim_start_matches("p/").trim_end_matches(".txt"), now.get("edition").str())))
}
