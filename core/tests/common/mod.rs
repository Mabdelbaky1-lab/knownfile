#![allow(dead_code)]
use knownfile_core::json::{self, texts, Fields, J};
use knownfile_core::sha::{hex, Sha};
use std::path::PathBuf;

pub fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../samples")
}

pub fn ask(q: J) -> J {
    json::read(&knownfile_core::ask(&q.write())).expect("the answer is JSON")
}

pub struct File {
    pub name: String,
    pub hash: String,
    pub head: Vec<u8>,
    pub content: Vec<u8>,
}

pub fn file(name: &str, content: &[u8]) -> File {
    File { name: name.to_owned(), hash: hex(&Sha::of(content)), head: content[..content.len().min(4096)].to_vec(), content: content.to_vec() }
}

/// Goes the way of page and command. `load`: the text of a file of the list, or nothing. Gives the answer and what was asked for.
pub fn decide(f: &File, today: &str, load: &dyn Fn(&str) -> Option<String>) -> (J, Vec<String>) {
    let mut got = Fields::default();
    let mut asked = Vec::new();
    let mut last = false;
    let mut part: Option<String> = None;
    for _ in 0..9 {
        let mut q = Fields::default();
        q.texts(&[("do", "decide"), ("name", &f.name), ("hash", &f.hash), ("head", &hex(&f.head)), ("today", today)]);
        let now = got.done();
        q.put("got", now.clone()).yes("last", last).nums(&[("size", f.content.len() as i64)]);
        if let Some(p) = &part {
            q.texts(&[("part", p)]);
        }
        let a = ask(q.done());
        let again = a.has("again");
        if !again && !a.has("want") && !a.has("count") {
            return (a, asked);
        }
        last |= again;
        if let J::Obj(all) = now {
            for (k, v) in all {
                got.put(&k, v);
            }
        }
        if a.has("count") {
            let mut sha = Sha::new();
            for p in a.get("count").list() {
                let (from, to) = (p.list()[0].num().unwrap(), p.list()[1].num().unwrap());
                sha.add(&f.content[from as usize..to as usize]);
            }
            part = Some(hex(&sha.end()));
            continue;
        }
        for p in a.get(if again { "again" } else { "want" }).list() {
            asked.push(p.str().to_owned());
            got.put(p.str(), load(p.str()).map_or(J::Null, J::Str));
        }
    }
    panic!("no end: {asked:?}");
}

pub fn from_samples(path: &str) -> Option<String> {
    std::fs::read_to_string(samples().join("list/v1").join(path)).ok()
}

pub fn one(all: &[(&str, &str)]) -> J {
    ask(texts(all))
}

/// Numbers that look random and are the same in every run.
pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}
