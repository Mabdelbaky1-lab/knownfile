//! Damaged pieces, wrong answers, odd names. The rule: something missing or damaged never gives a weaker answer.
mod common;
use common::*;
use knownfile_core::json::{self, texts, Fields, J};
use knownfile_core::list::{read_names, read_piece};
use knownfile_core::{github, name};

const DAY: &str = "2026-12-28";

fn sample(n: &str, name: &str) -> File {
    file(name, &std::fs::read(samples().join("files").join(n)).unwrap())
}

/// The answer when one file of the list has this text instead.
fn with(f: &File, path: &str, text: Option<&str>) -> String {
    let a = decide(f, DAY, &|p| if p == path { text.map(str::to_owned) } else { from_samples(p) }).0;
    a.get("key").str().to_owned()
}

#[test]
fn a_piece_cut_at_any_place() {
    for (n, name, key) in [("01.bin", "HelloTool-2.4.1-setup.exe", "known"), ("07.bin", "x.exe", "withdrawn"), ("11.bin", "x.exe", "known")]
    {
        let f = sample(n, name);
        let path = format!("p/{}.txt", &f.hash[..3]);
        let text = from_samples(&path).unwrap();
        assert_eq!(with(&f, &path, Some(&text)), key);
        for end in (0..text.len()).filter(|i| text.is_char_boundary(*i)) {
            assert_eq!(with(&f, &path, Some(&text[..end])), "listfail", "cut at {end}");
        }
        for start in (1..text.len()).filter(|i| text.is_char_boundary(*i)) {
            assert_eq!(with(&f, &path, Some(&text[start..])), "listfail", "begins at {start}");
        }
        for bad in ["", "\n", "<!DOCTYPE html>\n<title>404</title>\n", "{}", "null"] {
            assert_eq!(with(&f, &path, Some(bad)), "listfail");
        }
        assert_eq!(with(&f, &path, None), "listfail");
        for changed in
            [text.replace('\n', "\r\n"), format!("\u{feff}{text}"), text.replace(" 1 ", " 2 "), format!("{text}\n"), format!("{text}x\n")]
        {
            assert_eq!(with(&f, &path, Some(&changed)), "listfail");
        }
    }
}

/// One wrong byte anywhere: either the same answer, or no answer. Only inside the fingerprint itself can the reader not see it,
/// because a line with another fingerprint is a good line. There https has to protect the piece.
#[test]
fn a_piece_with_one_wrong_byte() {
    let f = sample("07.bin", "HelloTool-2.2.0-setup.exe");
    let path = format!("p/{}.txt", &f.hash[..3]);
    let text = from_samples(&path).unwrap();
    let mark = text.find(&f.hash[3..32]).unwrap();
    let mut weaker = 0;
    for at in 0..text.len() {
        for byte in [0u8, b'\t', b'\n', b' ', b'0', b'9', b'a', b'z', 0x7f] {
            let mut b = text.clone().into_bytes();
            if b[at] == byte {
                continue;
            }
            b[at] = byte;
            let Ok(changed) = String::from_utf8(b) else { continue };
            let key = with(&f, &path, Some(&changed));
            if !(mark..mark + 29).contains(&at) {
                assert!(["withdrawn", "listfail"].contains(&key.as_str()), "byte {at} = {byte}: {key}");
            } else {
                weaker += usize::from(key != "listfail");
            }
        }
    }
    println!("wrong byte inside the fingerprint, not seen: {weaker}");
}

#[test]
fn a_name_piece_that_is_damaged() {
    let f = sample("12.bin", "HelloTool-2.4.1-setup.exe");
    let key = name::key(&f.name);
    let path = format!("n/{}.txt", &key[..3]);
    let text = from_samples(&path).unwrap();
    assert_eq!(with(&f, &path, Some(&text)), "nameclue");
    for end in 0..text.len() {
        assert_eq!(with(&f, &path, Some(&text[..end])), "listfail");
    }
    for bad in [None, Some(""), Some("404: Not Found\n")] {
        assert_eq!(with(&f, &path, bad), "listfail");
    }
    // the name is there, but the piece it points to does not have the entry
    let elsewhere = format!("#knownfile 1 n/{} {DAY} 1\n{key}\t{}\n", &key[..3], "7d5".to_owned() + &"0".repeat(29));
    assert_eq!(with(&f, &path, Some(&elsewhere)), "listfail");
    // visitor.tsv may be missing or damaged: then the built-in ones count
    let v = sample("19.bin", "ChromeSetup.exe");
    for bad in [None, Some(""), Some("#knownfile 1 visitor 2026-12-28 9\n"), Some("x")] {
        assert_eq!(with(&v, "visitor.tsv", bad), "visitor");
        assert_eq!(with(&f, "visitor.tsv", bad), "nameclue");
    }
    for bad in [None, Some(""), Some("[]"), Some("{"), Some("<html>")] {
        assert_eq!(with(&f, "now.json", bad), "nameclue");
    }
    for later in ["{}", r#"{"form":2}"#, r#"{"form":"1"}"#] {
        assert_eq!(with(&f, "now.json", Some(later)), "listfail");
    }
    for odd in [
        r#"{"form":1,"name_signs":0}"#,
        r#"{"form":1,"name_signs":-1}"#,
        r#"{"form":1,"name_signs":999999999999999999999}"#,
        r#"{"form":1,"earliest":"x"}"#,
        r#"{"form":1,"earliest":5}"#,
    ] {
        assert_eq!(with(&f, "now.json", Some(odd)), "nameclue");
    }
    assert_eq!(with(&f, "now.json", Some(r#"{"form":1,"earliest":"2027-01-01"}"#)), "listfail"); // all pieces too old
    assert_eq!(with(&f, "now.json", Some(r#"{"form":1,"name_signs":4}"#)), "listfail");
    // no such piece
}

/// Without a list there is no answer, except where the shape alone says "do not open".
#[test]
fn no_list_at_all() {
    for (name, content, key) in [
        ("tool.exe", &b"MZ\0\0"[..], "listfail"),
        ("run.bat", b"x", "listfail"),
        ("notes.txt", b"x", "listfail"),
        ("ChromeSetup.exe", b"MZ\0\0", "listfail"),
        ("invoice.pdf.exe", b"MZ\0\0", "disguised"),
        ("paper.pdf", b"MZ\0\0", "disguised"),
        ("photo\u{202e}gnp.exe", b"MZ\0\0", "disguised"),
    ] {
        let f = file(name, content);
        for page in [None, Some("<html>".to_owned()), Some(format!("#knownfile 1 {} 2020-01-01 0\n", &f.hash[..3]))] {
            let a = decide(&f, DAY, &|p| if p.starts_with("p/") { page.clone() } else { from_samples(p) }).0;
            assert_eq!(a.get("key").str(), key, "{name}");
            assert!(a.get("listday").is_null());
        }
    }
}

#[test]
fn random_damage_never_stops_the_core() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let texts: Vec<(String, String)> = ["p/533", "p/842", "p/9b6"]
        .iter()
        .map(|p| (p[2..].to_owned(), std::fs::read_to_string(samples().join("real").join(p.to_string() + ".txt")).unwrap()))
        .collect();
    for _ in 0..200_000 {
        let (which, text) = &texts[dice.below(texts.len())];
        let mut b = text.clone().into_bytes();
        for _ in 0..1 + dice.below(4) {
            if b.is_empty() {
                break;
            }
            let at = dice.below(b.len());
            match dice.below(4) {
                0 => b[at] = dice.next() as u8,
                1 => drop(b.remove(at)),
                2 => b.insert(at, *b"\t\n #0a\xd9"[dice.below(7)..].first().unwrap()),
                _ => b.truncate(at.max(1)),
            }
        }
        let t = String::from_utf8_lossy(&b);
        if let Ok(p) = read_piece(&t, which) {
            for e in p.entries() {
                assert_eq!(
                    read_piece(&format!("#knownfile 1 {which} {DAY} 1\n{}\n", e.line().unwrap()), which).unwrap().entries().next(),
                    Some(e)
                );
            }
        }
        let _ = read_names(&t, "n/9b6");
        let _ = json::read(&t);
    }
}

const SIGNS: [char; 40] = [
    'a',
    'Z',
    '0',
    '9',
    '.',
    '.',
    ' ',
    '-',
    '_',
    '(',
    ')',
    '/',
    '\\',
    '"',
    '<',
    '&',
    '\0',
    '\n',
    '\t',
    '\u{7f}',
    '\u{85}',
    '\u{a0}',
    'é',
    'İ',
    'ß',
    'Σ',
    'ς',
    'ا',
    'ة',
    '٣',
    'ש',
    '漢',
    'ไ',
    'ि',
    '\u{200d}',
    '\u{202e}',
    '\u{2066}',
    '\u{feff}',
    '👩',
    '\u{10ffff}',
];
const PARTS: [&str; 14] =
    [".exe", ".pdf", ".EXE", ".tar.gz", " (1)", " (٢)", " - Copy", " - نسخة", "setup", "برنامج", "x86_64", "365", ".crdownload", "1.2"];

fn odd_name(dice: &mut Dice) -> String {
    let mut s = String::new();
    for _ in 0..dice.below(9) {
        if dice.below(2) == 0 {
            s.push(SIGNS[dice.below(SIGNS.len())]);
        } else {
            s.push_str(PARTS[dice.below(PARTS.len())]);
        }
    }
    s
}

#[test]
fn odd_names() {
    let mut dice = Dice(42);
    let heads: [&[u8]; 7] = [b"", b"M", b"MZ", b"MZ\0\0", b"\x7fELF", b"\xca\xfe\xba\xbe\0", b"#!"];
    for _ in 0..200_000 {
        let n = odd_name(&mut dice);
        let t = name::tidy(&n);
        assert_eq!(name::tidy(&t), t, "tidied twice: {n:?}");
        assert!(!t.chars().any(char::is_control));
        assert_eq!(name::seen(&n).chars().count(), n.chars().count());
        assert!(!name::seen(&n).chars().any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c)));
        let head = heads[dice.below(heads.len())];
        let kind = name::kind(&n, head);
        if name::program_inside(head, &n) {
            assert!(matches!(kind, name::Kind::Program | name::Kind::Disguised(_) | name::Kind::Script(_)), "{n:?}");
        }
        name::numbered(&n);
        name::unfinished(&n);
        github::repo_of(&n);
        name::from_address(&format!("https://x.org/{n}"));
        // the same name goes through the whole way and comes back unharmed
        let a = one(&[("do", "tidy"), ("name", &n)]);
        assert_eq!(a.get("tidy").str(), t);
    }
    let long = "ا".repeat(500_000) + " (1).exe";
    assert_eq!(name::tidy(&long).chars().count(), 500_004);
    assert_eq!(name::tidy(&("x".to_owned() + &" (1)".repeat(20_000) + ".exe")), "x.exe");
}

#[test]
fn json_that_is_none() {
    for bad in [
        "",
        " ",
        "{",
        "}",
        "[1,]",
        "{,}",
        "{\"a\"}",
        "{\"a\":}",
        "{a:1}",
        "'a'",
        "\"a",
        "\"\\x\"",
        "\"\\u12g4\"",
        "\"\\u12\"",
        "\"\n\"",
        "01",
        "-",
        "1.",
        ".5",
        "1e",
        "+1",
        "nul",
        "true false",
        "[1 2]",
        "\u{feff}{}",
        "[1]]",
        "\"\\",
        "\"\\u\"",
        "\"\\ud800\\u12\"",
    ] {
        assert_eq!(json::read(bad), None, "{bad:?}");
    }
    for (text, v) in [
        ("0", J::Num(0)),
        ("-5", J::Num(-5)),
        ("12.75e3", J::Num(12)),
        ("99999999999999999999", J::Num(i64::MAX)),
        (" [ ] ", J::Arr(vec![])),
        ("\"\\ud83d\\ude00\"", J::Str("😀".into())),
        ("\"\\ud83d\"", J::Str("\u{fffd}".into())),
        ("\"\\ud83dx\"", J::Str("\u{fffd}x".into())),
        ("\"\\ud800\\u0041\"", J::Str("\u{fffd}A".into())),
        ("\"\\/\"", J::Str("/".into())),
    ] {
        assert_eq!(json::read(text), Some(v), "{text}");
    }
    assert_eq!(json::read(r#"{"a":1,"a":2}"#).unwrap().get("a").num(), Some(2));
    for open in ["[", "{\"a\":"] {
        assert_eq!(json::read(&open.repeat(1_000_000)), None); // deep nesting is refused, not followed
    }
    assert!(json::read(&("[".repeat(64) + &"]".repeat(64))).is_some());
    for n in [0, 7, -1, 10, i64::MAX, i64::MIN + 1, 1_000_000_007] {
        assert_eq!(J::Num(n).write(), n.to_string());
    }
    for q in [
        "",
        "{}",
        "[]",
        r#"{"do":1}"#,
        r#"{"do":"nothing"}"#,
        r#"{"do":"decide"}"#,
        r#"{"do":"decide","name":"a","hash":"b","today":"2026-12-28"}"#,
        r#"{"do":"cells","hash":"zz"}"#,
    ] {
        assert_eq!(knownfile_core::ask(q), r#"{"error":"ask"}"#, "{q}");
    }
    assert_eq!(texts(&[("a", "</script>\u{202e}")]).write(), "{\"a\":\"\\u003c/script>\\u202e\"}");
}

// ---- GitHub ----

const HASH: &str = "5e943b8200000000000000000000000000000000000000000000000000828f4e";

fn project(stars: i64, created: &str) -> String {
    format!(
        r#"{{"full_name":"Maker/Tool","created_at":"{created}T10:00:00Z","stargazers_count":{stars},"fork":false,"default_branch":"main"}}"#
    )
}
fn release(tag: &str, assets: &[(&str, &str)]) -> String {
    let a: Vec<String> =
        assets.iter().map(|(n, d)| format!(r#"{{"name":{},"digest":{d},"download_count":7}}"#, J::Str(n.to_string()).write())).collect();
    format!(r#"{{"tag_name":"{tag}","draft":false,"published_at":"2026-12-01T09:00:00Z","assets":[{}]}}"#, a.join(","))
}
fn answer(status: i64, body: &str, more: &[(&str, &str)]) -> J {
    let mut f = Fields::default();
    f.nums(&[("status", status)]).texts(&[("body", body)]).texts(more);
    f.done()
}
fn look(name: &str, hash: &str, project: J, releases: Vec<J>) -> J {
    let mut f = Fields::default();
    f.texts(&[("do", "github"), ("repo", "maker/tool"), ("name", name), ("hash", hash), ("today", DAY)]);
    f.put("project", project).put("releases", J::Arr(releases));
    ask(f.done())
}
fn quick(name: &str, releases: &[String]) -> J {
    look(name, HASH, answer(200, &project(5000, "2019-01-01"), &[]), vec![answer(200, &format!("[{}]", releases.join(",")), &[])])
}

#[test]
fn github_answers() {
    let good = format!("\"sha256:{HASH}\"");
    let other = format!("\"sha256:{}\"", "a".repeat(64));
    let near = format!("\"sha256:{}5\"", &HASH[..63]); // 63 signs are the same
    let a = quick("tool-1.7.zip", &[release("v2", &[("tool-2.zip", &other)]), release("v1.7", &[("x", "null"), ("tool-1.7.zip", &good)])]);
    let g = a.get("g");
    assert_eq!((a.get("key").str(), a.get("tone").str(), a.get("exit").num()), ("project", "blue", Some(0)));
    assert_eq!(
        (g.get("tag").str(), g.get("downloads").num(), g.get("files").num(), g.get("compared").num()),
        ("v1.7", Some(7), Some(3), Some(2))
    );
    assert_eq!((g.get("repo").str(), g.get("renamed").yes()), ("Maker/Tool", false));

    // nothing but all 64 signs counts
    for d in [
        &near,
        &format!("\"sha256:{}\"", &HASH[..32]),
        &format!("\"sha512:{HASH}\""),
        &format!("\"{HASH}\""),
        "null",
        "5",
        "{}",
        "\"\"",
        &format!("\"sha256:{HASH}0\""),
    ] {
        let a = quick("Tool-1.7 (1).zip", &[release("v1.7", &[("tool-1.7.zip", d)])]);
        assert_eq!((a.get("key").str(), a.get("exit").num()), ("noproject", Some(4)), "{d}");
        assert_eq!(a.get("g").get("same").str().is_empty(), d != near, "same name only with a fingerprint: {d}");
    }
    assert_eq!(
        quick("t.zip", &[release("v1", &[("t.zip", &good.to_uppercase().replace("SHA256", "sha256"))])]).get("key").str(),
        "project"
    );
    // a draft is not published
    assert_eq!(
        quick("t.zip", &[release("v1", &[("t.zip", &good)]).replace("false", "true"), release("v0", &[("a", "null")])]).get("key").str(),
        "noproject"
    );

    // GitHub's own archive of the source has no fingerprint there
    for (n, source) in [
        ("tool-1.7.zip", true),
        ("tool-v1.7.tar.gz", true),
        ("Tool-main.zip", true),
        ("tool-1.8.zip", false),
        ("tool.zip", false),
        ("other-1.7.zip", false),
    ] {
        let a = quick(n, &[release("v1.7", &[("x.exe", &other)])]);
        assert_eq!(a.get("g").get("source").yes(), source, "{n}");
    }
    // Young or little known, a version that nobody has tried yet, a name that leads elsewhere. Blue is only for projects that many know.
    let v = release("v1", &[("t", &good)]);
    let since = |day: &str, downloads: i64| {
        v.replace("2026-12-01T", &format!("{day}T")).replace("\"download_count\":7", &format!("\"download_count\":{downloads}"))
    };
    for (stars, created, version, young, new, tone) in [
        (19, "2010-01-01", &v, true, false, "gold"),
        (20, "2010-01-01", &v, false, false, "steel"),
        (9000, "2026-10-01", &v, true, false, "gold"),
        (9000, "2026-09-29", &v, false, false, "steel"),
        (9000, "2025-12-29", &v, false, false, "steel"), // 364 days
        (9000, "2025-12-28", &v, false, false, "blue"),
        (999, "2010-01-01", &v, false, false, "steel"),
        (1000, "2010-01-01", &v, false, false, "blue"),
        (20, "2026-09-29", &since("2026-12-27", 3), false, true, "gold"),
        (9000, "2010-01-01", &since("2026-12-22", 99), false, true, "gold"),
        (9000, "2010-01-01", &since("2026-12-22", 100), false, false, "blue"),
        (9000, "2010-01-01", &since("2026-12-21", 3), false, false, "blue"),
    ] {
        let a = look("t", HASH, answer(200, &project(stars, created), &[]), vec![answer(200, &format!("[{version}]"), &[])]);
        assert_eq!(
            (a.get("g").get("young").yes(), a.get("g").get("new").yes(), a.get("tone").str(), a.get("exit").num()),
            (young, new, tone, Some(if tone == "blue" { 0 } else { 4 })),
            "{stars} {created} {version}"
        );
    }
    // more pages
    let page = |n: usize| format!("[{}]", vec![release("v", &[("a", &other)]); n].join(","));
    let ok = |b: &str| answer(200, b, &[]);
    let p = || ok(&project(50, "2019-01-01"));
    assert_eq!(
        look("t", HASH, p(), vec![ok(&page(20))]).get("more").str(),
        "https://api.github.com/repos/Maker/Tool/releases?per_page=20&page=2"
    );
    let a = look("t", HASH, p(), vec![ok(&page(20)), ok(&page(19))]);
    assert!(a.get("more").is_null());
    assert_eq!((a.get("g").get("versions").num(), a.get("g").get("files").num()), (Some(39), Some(39)));
}

#[test]
fn github_gives_something_else() {
    let good = format!("[{}]", release("v1", &[("t", &format!("\"sha256:{HASH}\""))]));
    let p = project(50, "2019-01-01");
    let error = |project: J, releases: J| look("t", HASH, project, vec![releases]).get("error").str().to_owned();
    let ok = |b: &str| answer(200, b, &[]);
    assert_eq!(error(ok(&p), ok(&good)), "");
    for (status, body, more, e) in [
        (404, "", &[][..], "none"),
        (451, "", &[], "none"),
        (403, "", &[("remaining", "0"), ("reset", "1798480800")], "limit"),
        (429, "", &[("remaining", "12")], "limit"),
        (403, "", &[("remaining", "12")], "net"),
        (0, "", &[], "net"),
        (500, "", &[], "net"),
        (304, "", &[], "net"),
        (200, "", &[], "net"),
        (200, "<html>", &[], "net"),
        (200, "[]", &[], "net"),
        (200, "{}", &[], "net"),
        (200, r#"{"full_name":"a/../b","created_at":"2019-01-01T00:00:00Z","stargazers_count":1}"#, &[], "net"),
        (200, r#"{"full_name":"a/b","created_at":"x","stargazers_count":1}"#, &[], "net"),
        (200, r#"{"full_name":"a/b","created_at":"2019-01-01T00:00:00Z","stargazers_count":"1"}"#, &[], "net"),
    ] {
        assert_eq!(error(answer(status, body, more), ok(&good)), e, "{status} {body}");
    }
    let limit = look("t", HASH, answer(403, "", &[("reset", "1798480800")]), vec![ok(&good)]);
    assert_eq!(limit.get("reset").num(), Some(1_798_480_800));
    for (body, e) in [
        ("[]", "norel"),
        ("{}", "net"),
        ("", "net"),
        (&good[..good.len() - 1], "net"),
        ("[1,null,\"x\",[]]", "norel"),
        (r#"[{"assets":{}},{"assets":[null,3]}]"#, ""),
    ] {
        assert_eq!(error(ok(&p), ok(body)), e, "{body}");
    }
    assert_eq!(error(ok(&p), answer(404, "", &[])), "norel");
    // the second page fails: no answer from half the files
    let a = look("t", HASH, ok(&p), vec![ok(&good), answer(500, "", &[])]);
    assert_eq!(a.get("error").str(), "net");
    // a moved project says so
    let moved = p.replace("Maker/Tool", "New/Home");
    let a = look("t", HASH, ok(&moved), vec![ok(&good)]);
    assert_eq!((a.get("g").get("repo").str(), a.get("g").get("renamed").yes()), ("New/Home", true));
    let a = look("t", HASH, ok(&moved.replace(":50,", ":5000,")), vec![ok(&good)]);
    assert_eq!((a.get("g").get("typed").str(), a.get("tone").str(), a.get("exit").num()), ("maker/tool", "steel", Some(4)));

    let mut dice = Dice(7);
    for _ in 0..20_000 {
        let mut b = good.clone().into_bytes();
        for _ in 0..1 + dice.below(3) {
            let at = dice.below(b.len());
            b[at] = b"\"{}[]:,x0\\ \n"[dice.below(12)];
        }
        let changed = String::from_utf8(b).unwrap();
        let a = look("t", HASH, ok(&p), vec![ok(&changed)]);
        if a.get("key").str() == "project" {
            assert!(changed.contains(HASH), "found although GitHub did not say it");
        }
    }
}

#[test]
fn a_very_large_answer() {
    let other = format!("\"sha256:{}\"", "a".repeat(64));
    let names: Vec<String> = (0..60_000).map(|i| format!("file-{i}.zip")).collect();
    let assets: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), other.as_str())).collect();
    let r = release("v1", &assets);
    assert!(r.len() > 6_000_000);
    let a = quick("t.zip", &[r]);
    assert_eq!((a.get("key").str(), a.get("g").get("compared").num()), ("noproject", Some(60_000)));
}
