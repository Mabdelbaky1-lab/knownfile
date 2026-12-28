//! Windows programs: where the signature lies, whose name it carries, and the fingerprint without it.
//!
//! Nothing here checks a signature. A name that is read here is only what the file says of itself.

use crate::sha::Sha;
use alloc::{string::String, vec::Vec};

fn le(b: &[u8], at: usize, n: usize) -> Option<u64> {
    Some(b.get(at..at.checked_add(n)?)?.iter().rev().fold(0, |v, x| v << 8 | u64::from(*x)))
}

/// Places in the file that depend on the signature: the checksum, the entry in the table, the signature itself.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Places {
    pub checksum: u64,
    pub entry: u64,
    /// Start and length; both 0 if the file is not signed.
    pub signature: (u64, u64),
}

/// Reads the head of the file (4,096 bytes are enough for nearly all).
pub fn places(head: &[u8]) -> Option<Places> {
    if !head.starts_with(b"MZ") {
        return None;
    }
    let pe = le(head, 0x3c, 4)? as usize;
    if head.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let optional = pe.checked_add(24)?;
    let table = optional
        + match le(head, optional, 2)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
    let entry = table + 4 * 8;
    let signature = if le(head, table - 4, 4)? > 4 { (le(head, entry, 4)?, le(head, entry + 4, 4)?) } else { (0, 0) };
    let signature = if signature.0 == 0 || signature.1 == 0 { (0, 0) } else { signature };
    Some(Places { checksum: optional as u64 + 64, entry: entry as u64, signature })
}

/// The parts of a signed program, from and to, that stay when the signature part is taken out: what `Unsigned` counts.
/// `None` if it is not signed, or if the signature does not reach exactly to the end of the file.
pub fn without_signature(head: &[u8], size: u64) -> Option<[(u64, u64); 3]> {
    let p = places(head)?;
    let (from, long) = p.signature;
    (long > 0 && from >= p.entry + 8 && from + long == size).then_some([(0, p.checksum), (p.checksum + 4, p.entry), (p.entry + 8, from)])
}

/// The fingerprint without the parts that a signature changes ("Authenticode"), for a file that comes in pieces.
/// Two files with the same one run the same code, but the signature part may still carry other data, and some programs read it.
pub struct Unsigned {
    sha: Sha,
    head: Vec<u8>,
    places: Option<Places>,
    at: u64,
}

const HEAD: usize = 4096;

impl Default for Unsigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Unsigned {
    pub fn new() -> Self {
        Unsigned { sha: Sha::new(), head: Vec::new(), places: None, at: 0 }
    }
    pub fn add(&mut self, mut data: &[u8]) {
        if self.head.len() < HEAD {
            let take = (HEAD - self.head.len()).min(data.len());
            self.head.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.head.len() < HEAD {
                return;
            }
            self.open();
        }
        self.pass(data);
    }
    fn open(&mut self) {
        self.places = places(&self.head);
        let head = core::mem::take(&mut self.head);
        self.pass(&head);
        self.head = head;
    }
    fn pass(&mut self, data: &[u8]) {
        let Some(p) = self.places else {
            self.at += data.len() as u64;
            return;
        };
        let (start, end) = (self.at, self.at + data.len() as u64);
        let mut from = start;
        for (a, n) in [(p.checksum, 4), (p.entry, 8), p.signature] {
            if n == 0 {
                continue;
            }
            let (a, b) = (a.clamp(from, end), (a + n).clamp(from, end));
            self.sha.add(&data[(from - start) as usize..(a - start) as usize]);
            from = b;
        }
        self.sha.add(&data[(from - start) as usize..]);
        self.at = end;
    }
    /// `None` if it is no Windows program, or if the signature does not reach exactly to the end of the file.
    pub fn end(mut self) -> Option<[u8; 32]> {
        if self.head.len() < HEAD {
            self.open();
        }
        let p = self.places?;
        let (from, size) = p.signature;
        let whole = size == 0 || (from >= p.entry + 8 && from + size == self.at);
        (whole && self.at >= p.entry + 8).then(|| self.sha.end())
    }
}

// ---- the signature itself: PKCS #7 in DER ----

/// One value: kind, content, and what follows.
fn der(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (kind, first) = (*b.first()?, *b.get(1)?);
    let (size, start) = match first {
        0..=0x7f => (usize::from(first), 2),
        0x81..=0x84 => {
            let n = usize::from(first - 0x80);
            (b.get(2..2 + n)?.iter().fold(0usize, |v, x| v << 8 | usize::from(*x)), 2 + n)
        }
        _ => return None,
    };
    let end = start.checked_add(size)?;
    Some((kind, b.get(start..end)?, b.get(end..)?))
}

fn inside(b: &[u8], kind: u8) -> Option<(&[u8], &[u8])> {
    der(b).filter(|v| v.0 == kind).map(|v| (v.1, v.2))
}

const SEQ: u8 = 0x30;
const SET: u8 = 0x31;
const OID: u8 = 6;

/// The parts of a signature, from the bytes at the place of the signature (`WIN_CERTIFICATE`).
struct Signed<'a> {
    content: &'a [u8],
    certificates: &'a [u8],
    signer: &'a [u8],
}

fn signed(table: &[u8]) -> Option<Signed<'_>> {
    let size = le(table, 0, 4)? as usize;
    if le(table, 6, 2)? != 2 {
        return None;
    }
    let (all, _) = inside(table.get(8..size)?, SEQ)?;
    let (kind, rest) = inside(all, OID)?;
    if kind != b"\x2a\x86\x48\x86\xf7\x0d\x01\x07\x02" {
        return None;
    }
    let (data, _) = inside(inside(rest, 0xa0)?.0, SEQ)?;
    let (_, rest) = inside(data, 2)?;
    let (_, rest) = inside(rest, SET)?;
    let (content, rest) = inside(rest, SEQ)?;
    let (certificates, mut rest) = inside(rest, 0xa0)?;
    if let Some((_, after)) = inside(rest, 0xa1) {
        rest = after;
    }
    let (signer, _) = inside(inside(rest, SET)?.0, SEQ)?;
    Some(Signed { content, certificates, signer })
}

/// The name in the certificate that the signature points to. Not checked: anybody can write any name there.
pub fn says(table: &[u8]) -> Option<String> {
    let s = signed(table)?;
    let (_, rest) = inside(s.signer, 2)?;
    let (wanted, _) = inside(rest, SEQ)?; // issuer and number of the certificate
    let mut rest = s.certificates;
    while let Some((kind, whole, after)) = der(rest) {
        rest = after;
        if kind != SEQ {
            continue;
        }
        let Some((number, issuer, subject)) = certificate(whole) else { continue };
        if wanted.strip_prefix(issuer).is_some_and(|n| n == number) {
            return part(subject, b"\x55\x04\x03").or_else(|| part(subject, b"\x55\x04\x0a"));
        }
    }
    None
}

/// Number and issuer with their headers, and the content of the subject.
fn certificate(whole: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let (body, _) = inside(whole, SEQ)?;
    let at = inside(body, 0xa0).map_or(body, |v| v.1);
    let upto = |from: &'_ [u8], rest: &[u8]| from.len() - rest.len();
    let (_, rest) = inside(at, 2)?;
    let number = &at[..upto(at, rest)];
    let (_, at) = inside(rest, SEQ)?;
    let (_, rest) = inside(at, SEQ)?;
    let issuer = &at[..upto(at, rest)];
    let (_, rest) = inside(rest, SEQ)?;
    Some((number, issuer, inside(rest, SEQ)?.0))
}

fn part(mut subject: &[u8], wanted: &[u8]) -> Option<String> {
    while let Some((set, rest)) = inside(subject, SET) {
        subject = rest;
        let Some((pair, _)) = inside(set, SEQ) else { continue };
        let Some((oid, value)) = inside(pair, OID) else { continue };
        if oid != wanted {
            continue;
        }
        let (kind, text, _) = der(value)?;
        let text = match kind {
            0x0c | 0x13 | 0x16 => String::from_utf8_lossy(text).into_owned(),
            0x14 => text.iter().map(|b| *b as char).collect(),
            0x1e => char::decode_utf16(text.as_chunks::<2>().0.iter().map(|p| u16::from_be_bytes(*p)))
                .map(|c| c.unwrap_or('\u{fffd}'))
                .collect(),
            _ => return None,
        };
        let text: String = text.trim().chars().take(200).collect();
        return (!text.is_empty()).then(|| crate::name::seen(&text));
    }
    None
}

/// The fingerprint without the signature part, as the signature itself records it (SHA-256 only). Used to test `Unsigned`.
pub fn recorded(table: &[u8]) -> Option<[u8; 32]> {
    let s = signed(table)?;
    let (_, rest) = inside(s.content, OID)?;
    let (data, _) = inside(inside(rest, 0xa0)?.0, SEQ)?;
    let (_, rest) = inside(data, SEQ)?;
    let (digest, _) = inside(rest, SEQ)?;
    let (how, value) = inside(digest, SEQ)?;
    if inside(how, OID)?.0 != b"\x60\x86\x48\x01\x65\x03\x04\x02\x01" {
        return None;
    }
    inside(value, 4)?.0.try_into().ok()
}
