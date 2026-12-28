//! One door for page and command: a question as JSON, the answer as JSON. The questions stand in README.md.

use crate::json::{self, texts, Fields, J};
use crate::sha::{is_hex, unhex};
use crate::{cloth, cut, github, judge, name};
use alloc::{borrow::ToOwned, string::String, vec::Vec};

pub fn ask(question: &str) -> String {
    let answer = json::read(question).and_then(|q| reply(&q));
    answer.unwrap_or_else(|| texts(&[("error", "ask")])).write()
}

fn reply(q: &J) -> Option<J> {
    let text = |k| q.get(k).text();
    let mut one = Fields::default();
    match text("do")? {
        "decide" => return judge::decide(q),
        "github" => return github::look(q),
        "before" => match judge::before(text("name")?, q.get("size").num()?, q.get("folder").yes()) {
            Some(key) => one = judge::answer(key),
            None => _ = one.put("key", J::Null),
        },
        "worth" => _ = one.yes("worth", name::kind(text("name")?, &unhex(q.get("head").str())?) != name::Kind::Other),
        "fingerprint" => match typed(text("text")?) {
            Ok(hash) => _ = one.put("hash", J::Str(hash)),
            Err(n) => _ = one.put("hash", J::Null).put("n", J::Num(n)),
        },
        "compare" => {
            let (a, b) = (text("a")?, text("b")?);
            if !is_hex(a, 64) || !is_hex(b, 64) {
                return None;
            }
            one = judge::answer(if a == b { "same" } else { "diff" });
        }
        "cells" => {
            let mut both = Vec::new();
            for motif in cloth::motifs(text("hash")?)? {
                let mut rows = Vec::new();
                for row in motif {
                    rows.push(J::Str(row));
                }
                both.push(J::Arr(rows));
            }
            one.put("motifs", J::Arr(both));
        }
        "tidy" => {
            let n = text("name")?;
            one.texts(&[("tidy", &name::tidy(n)), ("seen", &name::seen(n)), ("key", &name::key(n))]);
        }
        "repo" => match github::repo_of(text("text")?) {
            Some(r) => {
                one.texts(&[("repo", &r), ("project", &github::project_address(&r)), ("releases", &github::releases_address(&r, 1))]);
            }
            None => _ = one.texts(&[("error", "notgh")]),
        },
        // The page may not show a name that was only read from the file, so its module cannot read one.
        #[cfg(not(target_arch = "wasm32"))]
        "signature" => match crate::pe::places(&unhex(text("head")?)?).map(|p| p.signature) {
            Some((from, size)) if size > 0 => _ = one.nums(&[("from", from as i64), ("size", size as i64)]),
            _ => _ = one.put("from", J::Null),
        },
        #[cfg(not(target_arch = "wasm32"))]
        "signer" => _ = one.put("says", crate::pe::says(&unhex(text("bytes")?)?).map_or(J::Null, J::Str)),
        _ => return None,
    }
    Some(one.done())
}

/// A typed or pasted fingerprint: 64 signs, also with gaps, with `sha256:` before it, or as a line of a checksum file.
/// If it is none, the number of signs that were typed.
fn typed(text: &str) -> Result<String, i64> {
    let low = name::small(text);
    let mut one = "";
    let mut several = false;
    for w in cut::split(&low, |c| !c.is_ascii_alphanumeric()) {
        if is_hex(w, 64) {
            several = !one.is_empty();
            one = w;
        }
    }
    if !one.is_empty() && !several {
        return Ok(one.to_owned());
    }
    let low = cut::trim(&low, cut::blank);
    let mut bare = String::new();
    let mut n = 0;
    for c in low.strip_prefix("sha256:").unwrap_or(low).chars() {
        if !cut::blank(c) && c != '\u{200b}' {
            bare.push(c);
            n += 1;
        }
    }
    if is_hex(&bare, 64) {
        Ok(bare)
    } else {
        Err(n)
    }
}
