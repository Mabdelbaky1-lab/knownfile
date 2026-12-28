//! Windows programs: made-up files, put together here. No real program is used.
//! `made-up-signature.der` was made with openssl: a certificate for "شركة المثال", signed by "Example Root One".
mod common;
use common::Dice;
use knownfile_core::pe::{places, recorded, says, Unsigned};
use knownfile_core::sha::{hex, Sha};

const SIGNATURE: &[u8] = include_bytes!("made-up-signature.der");

/// The table in which a signature lies in a program.
fn table(der: &[u8]) -> Vec<u8> {
    let mut t = ((der.len() + 8) as u32).to_le_bytes().to_vec();
    t.extend([0, 2, 2, 0]);
    t.extend(der);
    t.resize(t.len().next_multiple_of(8), 0);
    t
}

/// A file that has the form of a program: head, some content, and the signature at the end.
fn program(wide: bool, content: usize, signature: &[u8]) -> Vec<u8> {
    let mut f = vec![0u8; 1024];
    f[..2].copy_from_slice(b"MZ");
    f[0x3c] = 0x80;
    f[0x80..0x84].copy_from_slice(b"PE\0\0");
    let optional = 0x80 + 24;
    f[optional..optional + 2].copy_from_slice(&(if wide { 0x20bu16 } else { 0x10b }).to_le_bytes());
    let t = optional + if wide { 112 } else { 96 };
    f[t - 4] = 16;
    f.extend((0..content).map(|i| (i * 7) as u8));
    if !signature.is_empty() {
        let at = (f.len() as u32).to_le_bytes();
        f[t + 32..t + 36].copy_from_slice(&at);
        f[t + 36..t + 40].copy_from_slice(&(signature.len() as u32).to_le_bytes());
        f[optional + 64..optional + 68].copy_from_slice(b"sum!");
        f.extend(signature);
    }
    f
}

fn without(file: &[u8], step: usize) -> Option<String> {
    let mut u = Unsigned::new();
    file.chunks(step).for_each(|c| u.add(c));
    u.end().map(|h| hex(&h))
}

#[test]
fn the_fingerprint_without_the_signature() {
    for wide in [false, true] {
        for content in [0, 8, 5000, 100_000] {
            let bare = program(wide, content, &[]);
            let one = program(wide, content, &table(SIGNATURE));
            let mut tagged = table(SIGNATURE);
            tagged.extend(b"data for this visitor...");
            tagged[..4].copy_from_slice(&((SIGNATURE.len() + 32) as u32).to_le_bytes());
            let two = program(wide, content, &tagged);
            // by hand: everything but checksum, entry and signature
            let p = places(&one).unwrap();
            let (c, e, s) = (p.checksum as usize, p.entry as usize, p.signature.0 as usize);
            let right = hex(&Sha::of(&[&one[..c], &one[c + 4..e], &one[e + 8..s]].concat()));
            for step in [1, 7, 4096, 4097, 1 << 20] {
                for f in [&bare, &one, &two] {
                    assert_eq!(without(f, step).as_deref(), Some(right.as_str()));
                }
            }
            assert_ne!(Sha::of(&one), Sha::of(&two));
            // one other byte in the program is another fingerprint
            let mut changed = one.clone();
            changed[700] ^= 1;
            assert_ne!(without(&changed, 4096).unwrap(), right);
            // something behind the signature, or a signature that is cut off: no answer
            assert_eq!(without(&[&one[..], b"more"].concat(), 4096), None);
            assert_eq!(without(&one[..one.len() - 1], 4096), None);
        }
    }
    for none in [&b""[..], b"MZ", b"PK\x03\x04", &[0; 5000]] {
        assert_eq!(without(none, 100), None);
    }
}

#[test]
fn the_name_that_the_file_says() {
    let t = table(SIGNATURE);
    assert_eq!(says(&t).as_deref(), Some("شركة المثال"), "the name of the signer, not of the one above");
    let f = program(true, 5000, &t);
    let q = format!(r#"{{"do":"signature","head":"{}"}}"#, hex(&f[..4096]));
    assert_eq!(knownfile_core::ask(&q), format!(r#"{{"from":6024,"size":{}}}"#, t.len()));
    let q = format!(r#"{{"do":"signer","bytes":"{}"}}"#, hex(&f[6024..]));
    assert_eq!(knownfile_core::ask(&q), r#"{"says":"شركة المثال"}"#);
    assert_eq!(knownfile_core::ask(&format!(r#"{{"do":"signature","head":"{}"}}"#, hex(&program(true, 9, &[])))), r#"{"from":null}"#);
    for end in 0..SIGNATURE.len() + 8 {
        assert_eq!(says(&t[..end]), None, "cut at {end}");
    }
}

fn der(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut v = vec![kind, 0x82, (body.len() >> 8) as u8, body.len() as u8];
    v.extend(body);
    v
}

#[test]
fn the_fingerprint_that_the_signature_records() {
    let digest = Sha::of(b"program");
    let sha256 = der(6, &[b"\x60\x86\x48\x01\x65\x03\x04\x02\x01"]);
    let info = der(0x30, &[&der(0x30, &[]), &der(0x30, &[&der(0x30, &[&sha256]), &der(4, &[&digest])])]);
    let content = der(0x30, &[&der(6, &[b"\x2b\x06\x01\x04\x01\x82\x37\x02\x01\x04"]), &der(0xa0, &[&info])]);
    let signed = der(0x30, &[&der(2, &[&[1]]), &der(0x31, &[]), &content, &der(0xa0, &[]), &der(0x31, &[&der(0x30, &[])])]);
    let all = der(0x30, &[&der(6, &[b"\x2a\x86\x48\x86\xf7\x0d\x01\x07\x02"]), &der(0xa0, &[&signed])]);
    assert_eq!(recorded(&table(&all)), Some(digest));
    assert_eq!(recorded(&table(SIGNATURE)), None); // signs a text, no program
}

#[test]
fn damage_never_stops_the_reader() {
    let (mut dice, t) = (Dice(99), table(SIGNATURE));
    let f = program(false, 600, &t);
    for _ in 0..100_000 {
        let mut b = t.clone();
        for _ in 0..1 + dice.below(4) {
            let at = if dice.below(2) == 0 { dice.below(120) } else { dice.below(b.len()) };
            b[at] = [0, 0x30, 0x80, 0x84, 0xff, dice.next() as u8][dice.below(6)];
        }
        if let Some(name) = says(&b) {
            assert!(!name.chars().any(char::is_control) && name.chars().count() <= 200);
        }
        recorded(&b);
        let mut g = f.clone();
        for _ in 0..1 + dice.below(4) {
            let at = dice.below(0x130);
            g[at] = [0, 0xff, 0x7f, dice.next() as u8][dice.below(4)];
        }
        places(&g);
        let mut u = Unsigned::new();
        let cut = dice.below(g.len());
        u.add(&g[..cut]);
        u.add(&g[cut..]);
        u.end();
    }
}
