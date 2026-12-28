//! Small helpers for text that other people wrote: clean it, take addresses apart, tidy file names, count days.

/// Signs that nobody sees or that turn the reading direction. They never get into the list.
fn hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// One line, single spaces, nothing hidden, at most `max` signs.
pub fn clean(s: &str, max: usize) -> String {
    let mut o = String::with_capacity(s.len().min(max * 2));
    let mut n = 0;
    for w in s.split(|c: char| c.is_whitespace()) {
        let mut first = true;
        for c in w.chars().filter(|&c| !hidden(c)) {
            if first && n > 0 {
                if n + 1 >= max {
                    return o;
                }
                o.push(' ');
                n += 1;
            }
            first = false;
            if n >= max {
                return o;
            }
            o.push(c);
            n += 1;
        }
    }
    o
}

/// The rule for "same file name" of page, command and list: small letters, without " (1)" and " - Copy".
/// samples/names.tsv holds examples; core/ must give the same.
pub fn tidy(name: &str) -> String {
    let shown: String = name.chars().map(|c| if matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { '\u{fffd}' } else { c }).collect();
    let mut n = shown.to_lowercase();
    if let Some(dot) = n.rfind('.') {
        let end = &n[dot + 1..];
        if !end.is_empty() && end.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            let end = n[dot..].to_string();
            let mut stem = n[..dot].to_string();
            if stem.ends_with(')') {
                if let Some(o) = stem.rfind('(') {
                    let d = &stem[o + 1..stem.len() - 1];
                    if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) {
                        stem.truncate(o);
                        stem.truncate(stem.trim_end().len());
                    }
                }
            }
            for c in [" - copy", " - نسخة"] {
                if let Some(s) = stem.strip_suffix(c) {
                    stem = s.to_string();
                    break;
                }
            }
            n = stem + &end;
        }
    }
    n.trim().to_string()
}

/// The computer that an address really leads to: "https://good.com@bad.com/x" leads to bad.com.
pub fn host(url: &str) -> String {
    let Some(i) = url.find("://") else { return String::new() };
    if !matches!(url[..i].to_ascii_lowercase().as_str(), "http" | "https" | "ftp") {
        return String::new();
    }
    let rest = &url[i + 3..];
    let a = &rest[..rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len())];
    let a = a.rsplit('@').next().unwrap_or("");
    let a = a.split(':').next().unwrap_or("").trim_end_matches('.').to_ascii_lowercase();
    if a.is_empty() || a.len() > 120 || !a.contains('.') || !a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return String::new();
    }
    a
}

const ENDINGS: &[&str] = &[
    "exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "dmg", "pkg", "zip", "7z", "rar", "gz", "tgz", "xz", "txz", "bz2", "tbz", "zst", "tar", "apk", "deb", "rpm", "appimage", "iso", "img", "jar", "cab", "xpi", "vsix", "nupkg",
    "msp", "msu", "bat", "cmd", "ps1", "com", "scr", "run", "sh", "py", "ttf", "otf", "ttc", "mpkg", "xip", "air", "crx", "lzh", "war", "phar",
];

fn looks_like_file(s: &str) -> bool {
    match s.rsplit_once('.') {
        Some((a, e)) => !a.is_empty() && ENDINGS.contains(&e.to_ascii_lowercase().as_str()),
        None => false,
    }
}

pub fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && b.get(i + 1).is_some_and(u8::is_ascii_hexdigit) && b.get(i + 2).is_some_and(u8::is_ascii_hexdigit) {
            o.push(((b[i + 1] as char).to_digit(16).unwrap() * 16 + (b[i + 2] as char).to_digit(16).unwrap()) as u8);
            i += 3;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// The name under which a browser would store the file, as far as the address tells it. Empty if it does not.
pub fn file_name(url: &str) -> String {
    let u = url.split('#').next().unwrap_or("");
    let (path, query) = u.split_once('?').unwrap_or((u, ""));
    let path = path.split_once("://").map_or(path, |x| x.1);
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    let found = segments.iter().rev().take(2).map(|s| percent(s)).find(|s| looks_like_file(s));
    let found = found.or_else(|| query.split('&').filter_map(|p| p.split_once('=')).map(|(_, v)| percent(v)).map(|v| v.rsplit(['/', '\\']).next().unwrap_or("").to_string()).find(|s| looks_like_file(s)));
    let f = found.unwrap_or_default();
    let f = f.rsplit(['/', '\\']).next().unwrap_or("");
    if f.contains("#{") || f.contains("$") {
        return String::new();
    }
    clean(f, 160)
}

pub fn ending(file: &str) -> &str {
    file.rsplit_once('.').map_or("", |x| x.1)
}

/// Days since 1 January 1970 to "2026-12-28" and back.
pub fn day_text(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn day_number(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (s[..4].parse().ok()?, s[5..7].parse().ok()?, s[8..].parse().ok()?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let n = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    (day_text(n) == s).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha::{hex, sha};

    #[test]
    fn names_of_the_samples() {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/names.tsv")).unwrap();
        let mut n = 0;
        for l in t.lines().skip(1) {
            let c: Vec<&str> = l.split('\t').collect();
            let name = crate::json::read(c[0]).unwrap();
            let want = crate::json::read(c[1]).unwrap();
            assert_eq!(tidy(name.text()), want.text());
            assert_eq!(hex(&sha(tidy(name.text()).as_bytes()))[..16], *c[2]);
            n += 1;
        }
        assert!(n >= 38);
    }

    #[test]
    fn addresses() {
        assert_eq!(host("https://Good.com/a@b"), "good.com");
        assert_eq!(host("https://good.com@bad.com/x"), "bad.com");
        assert_eq!(host("https://good.com:pw@bad.com:8080\\x"), "bad.com");
        assert_eq!(host("javascript://good.com/x"), "");
        assert_eq!(host("https://<b>.com/x"), "");
        assert_eq!(host("nothing"), "");
        assert_eq!(file_name("https://x.com/a/7z2606-x64.exe"), "7z2606-x64.exe");
        assert_eq!(file_name("https://x.com/a/Firefox%20Setup%20162.0.exe?x=1"), "Firefox Setup 162.0.exe");
        assert_eq!(file_name("https://sourceforge.net/projects/a/files/KeePass-2.62.exe/download"), "KeePass-2.62.exe");
        assert_eq!(file_name("https://x.com/get?file=a/b.msi&y=2"), "b.msi");
        assert_eq!(file_name("https://x.com/latest"), "");
        assert_eq!(file_name("https://x.exe"), "");
        assert_eq!(file_name("https://x.com/a%2F..%2Fb.exe"), "b.exe");
        assert_eq!(file_name("https://x.com/photo%E2%80%AEgnp.exe"), "photognp.exe");
        assert_eq!(file_name("https://x.com/a%"), "");
        assert_eq!(file_name("https://x.com/%zz.exe"), "%zz.exe");
        assert_eq!(file_name("https://x.com/tool.zip#/dl.7z"), "tool.zip");
    }

    #[test]
    fn cleaning() {
        assert_eq!(clean(" a\tb \n c\u{202e}d\u{200b} ", 50), "a b cd");
        assert_eq!(clean("abcdef", 3), "abc");
        assert_eq!(clean("ab cd", 3), "ab");
        assert_eq!(clean("ملف معروف", 50), "ملف معروف");
    }

    #[test]
    fn days() {
        for n in [-1, 0, 59, 60, 11_016, 20_815, 40_000] {
            assert_eq!(day_number(&day_text(n)), Some(n));
        }
        assert_eq!(day_text(0), "1970-01-01");
        assert_eq!(day_number("2026-12-28"), Some(1_798_416_000 / 86_400));
        assert_eq!(day_number("2026-02-30"), None);
        assert_eq!(day_number("2026-2-3"), None);
    }
}
