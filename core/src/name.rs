//! File names: how two names are compared, and what a name says about its file.

use crate::cut::{self, blank};
use crate::json::cat;
use crate::sha::{hex, Sha};
use alloc::{borrow::ToOwned, string::String, vec::Vec};

/// Signs that cannot be seen: control signs and those that turn the reading direction. In a tidied name each becomes a mark.
fn hidden(c: char) -> bool {
    matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{200e}' | '\u{200f}') || turning(c)
}

fn turning(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Signs without a width or without ink. They can push an ending out of sight.
fn filler(c: char) -> bool {
    c.is_whitespace()
        || matches!(c, '.' | '_' | '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2060}'..='\u{2064}' | '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fffd}')
}

/// More signs that a person cannot see.
fn unseen(c: char) -> bool {
    hidden(c)
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{2028}' | '\u{2029}' | '\u{2060}'..='\u{2064}')
        || matches!(c, '\u{2800}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}')
}

/// A name as it may be shown: every hidden sign becomes a visible mark.
pub fn seen(name: &str) -> String {
    mark(name, unseen)
}

fn mark(name: &str, bad: fn(char) -> bool) -> String {
    name.chars().map(|c| if bad(c) { '\u{fffd}' } else { c }).collect()
}

/// Small letters, sign by sign.
pub fn small(s: &str) -> String {
    let mut low = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            low.push(c.to_ascii_lowercase());
        } else {
            low.extend(c.to_lowercase());
        }
    }
    low
}

fn to(s: &str, end: usize) -> &str {
    s.get(..end).unwrap_or("")
}

/// The ending without its dot, or an empty text. `name` in small letters.
fn ending(name: &str) -> &str {
    match cut::last(name, b'.') {
        Some((_, e)) if !e.is_empty() && e.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) => e,
        _ => "",
    }
}

/// The name in the form in which names are compared: small letters, without " (1)" and " - Copy", which browsers and Windows add.
pub fn tidy(name: &str) -> String {
    let low = small(&mark(name, hidden));
    let low = cut::trim(&low, blank);
    let e = ending(low);
    if e.is_empty() {
        return low.to_owned();
    }
    let mut at = low.len() - e.len() - 1;
    if matches!(e, "gz" | "xz" | "bz2" | "zst" | "lz" | "lzma") && to(low, at).ends_with(".tar") {
        at -= 4;
    }
    let mut stem = to(low, at);
    while let Some(shorter) = without_number(stem).or_else(|| without_copy(stem)) {
        stem = shorter;
    }
    cut::trim(&cat(&[stem, low.get(at..).unwrap_or("")]), blank).to_owned()
}

fn without_number(stem: &str) -> Option<&str> {
    let (rest, number) = cut::last(stem.strip_suffix(")")?, b'(')?;
    let digit = |c| matches!(c, '0'..='9' | '\u{660}'..='\u{669}' | '\u{6f0}'..='\u{6f9}');
    (!number.is_empty() && number.chars().all(digit)).then(|| cut::trim_end(rest, blank))
}

fn without_copy(stem: &str) -> Option<&str> {
    stem.strip_suffix(" - copy").or_else(|| stem.strip_suffix(" - نسخة"))
}

/// The first 16 signs of the SHA-256 of the tidied name: under this key the name stands in the list.
pub fn key(name: &str) -> String {
    let mut key = hex(&Sha::of(tidy(name).as_bytes()));
    key.truncate(16);
    key
}

/// The name under which a browser would store what lies at this address. Empty if the address does not say.
pub fn from_address(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or("");
    let path = path.split_once("://").map_or(path, |(_, p)| p);
    let mut parts: Vec<&str> = path.split('/').skip(1).filter(|p| !p.is_empty()).collect();
    if parts.len() > 1 && parts.last() == Some(&"download") && parts[parts.len() - 2].contains('.') {
        parts.pop(); // SourceForge: .../KeePass-2.62-Setup.exe/download
    }
    let raw = parts.last().unwrap_or(&"").as_bytes();
    let mut bytes = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let two = raw.get(i + 1..i + 3).and_then(|p| core::str::from_utf8(p).ok()).and_then(crate::sha::unhex);
        match (raw[i], two) {
            (b'%', Some(b)) => {
                bytes.push(b[0]);
                i += 3;
            }
            (c, _) => {
                bytes.push(c);
                i += 1;
            }
        }
    }
    let name = String::from_utf8_lossy(&bytes);
    let name: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    name.trim().to_owned()
}

/// A download that is still running or broke off.
pub fn unfinished(name: &str) -> bool {
    matches!(ending(cut::trim(&small(name), blank)), "crdownload" | "part" | "partial" | "download" | "opdownload")
}

/// Is this word in the list? The words have one gap between them.
fn one_of(word: &str, words: &str) -> bool {
    !word.is_empty() && cut::split(words, |c| c == b' ').any(|w| w == word)
}

fn program(e: &str) -> bool {
    one_of(
        e,
        "exe msi msix msixbundle appx appxbundle msu msp cab com scr pif cpl dmg pkg mpkg xip ipa apk xapk apkm apks aab deb \
         rpm appimage flatpak snap run zip 7z rar gz tgz xz txz bz2 tbz tbz2 zst tar lzma iso img vhd vhdx jar xpi crx vsix \
         nupkg air war xll",
    )
}

fn script(e: &str) -> bool {
    one_of(e, "bat cmd ps1 psm1 vbs vbe js jse wsf wsh hta sh bash zsh command reg lnk py pyw scpt applescript")
}

/// No program itself, but opening it starts one, changes settings or leads somewhere.
fn starter(e: &str) -> bool {
    one_of(
        e,
        "msc chm application appref-ms settingcontent-ms library-ms search-ms jnlp url website scf wsc sct ps1xml inf diagcab gadget \
         workflow scptd tool terminal webloc inetloc fileloc mobileconfig desktop",
    )
}

/// Papers of Office that can hold a program.
fn macros(e: &str) -> bool {
    one_of(e, "docm dotm xlsm xltm xlam xlsb pptm potm ppsm ppam")
}

/// Files for phones. No list of ours holds any.
pub fn for_phones(name: &str) -> bool {
    one_of(ending(&tidy(name)), "apk xapk apkm apks aab ipa")
}

/// Papers, pictures, sound and films.
fn paper(e: &str) -> bool {
    one_of(
        e,
        "pdf doc docx xls xlsx ppt pptx odt ods odp rtf txt csv epub jpg jpeg png gif webp heic bmp tif tiff svg mp3 m4a wav \
         mp4 mov avi mkv webm",
    )
}

/// What stands behind the ending of a paper in a name with two endings. None of 28,119 file names of the list is caught by this
/// (tried on 28 December 2026). Links (.url, .webloc) are left out: browsers name them after the paper that they lead to.
fn second_face(e: &str) -> bool {
    one_of(
        e,
        "exe scr com pif msi bat cmd ps1 vbs vbe js jse wsf wsh lnk hta cpl py command reg \
         apk xapk apkm apks aab jar iso img vhd vhdx dmg pkg msix msixbundle appx appxbundle \
         msc chm application appref-ms settingcontent-ms library-ms search-ms jnlp scf wsc sct",
    )
}

/// The first ending in such a name. Pages and archives count too, but not before .js and .py: people who write programs have such files.
fn first_face(e: &str, second: &str) -> bool {
    paper(e) || macros(e) || (one_of(e, "htm html zip") && !matches!(second, "js" | "py"))
}

/// The first bytes of a program for Windows, Linux or the Mac.
pub fn program_inside(head: &[u8], name: &str) -> bool {
    match head {
        // A text may begin with the letters MZ too; a program always has a zero byte nearby.
        [b'M', b'Z', ..] => !matches!(ending(&tidy(name)), "txt" | "csv") || head.contains(&0),
        [0x7f, b'E', b'L', b'F', ..] => true,
        [0xfe, 0xed, 0xfa, 0xce | 0xcf, ..] | [0xce | 0xcf, 0xfa, 0xed, 0xfe, ..] => true,
        // For several kinds of Mac at once: a small number follows. Java's classes begin alike, with a number from 45 on.
        [0xca, 0xfe, 0xba, 0xbe | 0xbf, rest @ ..] => match rest {
            [a, b, c, d, ..] => u32::from_be_bytes([*a, *b, *c, *d]) < 40,
            _ => true,
        },
        _ => false,
    }
}

/// zip, 7z, rar, xar (.pkg), compound file (.msi), gzip, xz
fn packed(head: &[u8]) -> bool {
    [&b"PK\x03\x04"[..], b"7z\xbc\xaf\x27\x1c", b"Rar!", b"xar!", b"\xd0\xcf\x11\xe0", b"\x1f\x8b", b"\xfd7zXZ"]
        .iter()
        .any(|m| head.starts_with(m))
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind {
    /// A program that looks like something else, and what gave it away.
    Disguised(&'static str),
    /// `script`, `starter` or `macros`
    Script(&'static str),
    Other,
    Program,
}

/// What name and first bytes say together. Asked only for files that are in no list.
pub fn kind(name: &str, head: &[u8]) -> Kind {
    let n = tidy(name);
    let (e, inside) = (ending(&n), program_inside(head, name));
    // Some endings of Windows have a line in them: .settingcontent-ms
    let whole = cut::last(&n, b'.').map_or("", |x| x.1);
    if name.chars().any(turning) && (inside || program(e) || script(e)) {
        return Kind::Disguised("turned");
    }
    if second_face(whole) {
        let front = cut::trim_end(to(&n, n.len() - whole.len()), filler);
        if first_face(ending(front), whole) {
            return Kind::Disguised("endings");
        }
    }
    if inside && paper(e) {
        return Kind::Disguised("inside");
    }
    if script(e) || (head.starts_with(b"#!") && !program(e)) {
        return Kind::Script("script");
    }
    if inside || program(e) || (e.is_empty() && packed(head)) {
        return Kind::Program;
    }
    if starter(whole) {
        return Kind::Script("starter");
    }
    if macros(e) {
        return Kind::Script("macros");
    }
    Kind::Other
}

/// Does the name carry the number of a version? Then another file with this name is a reason to look closer.
pub fn numbered(name: &str) -> bool {
    // Numbers that name a kind of computer, a system or a product, not a version.
    const NOT: &str = "x86_64 x86-64 x64 x86 win32 win64 win10 win11 amd64 arm64 aarch64 arm32 armv7 armv8 ia32 i386 i486 i586 i686 \
        32-bit 64-bit 32bit 64bit 32_bit 64_bit x264 x265 h264 h265 sha256 365 360 utf-8";
    let n = tidy(name);
    let mut rest = n.as_str();
    let (mut before, mut last) = (b' ', b' ');
    // Goes through the name sign by sign; `before` and `last` are the two signs that were kept last.
    while let Some(c) = rest.bytes().next() {
        let known = cut::split(NOT, |c| c == b' ').find(|w| {
            let number = |t: &str| t.bytes().next().is_some_and(|c| c.is_ascii_digit());
            rest.strip_prefix(w).is_some_and(|after| !number(after)) && !(number(w) && last.is_ascii_digit())
        });
        if let Some(w) = known {
            rest = rest.strip_prefix(w).unwrap_or("");
            (before, last) = (b' ', b' ');
            continue;
        }
        if before.is_ascii_digit() && c.is_ascii_digit() && (last.is_ascii_digit() || matches!(last, b'.' | b'_' | b'-')) {
            return true;
        }
        (before, last) = (last, c);
        rest = rest.get(rest.chars().next().map_or(1, char::len_utf8)..).unwrap_or("");
    }
    false
}
