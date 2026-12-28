//! Shows an answer: in the terminal, as JSON, or in a window of Windows. The colours are those of the page, always together with words:
//! blue known, steel older, gold look closer, red do not open, grey no answer from the list.

use crate::say::{self, Said, seen};
use crate::words::{Value, Words, name, quote};
use crate::{One, core};
use std::io::{IsTerminal, Write};

pub struct Show {
    pub words: Words,
    window: bool,
    colour: bool,
}

/// Background and letters of the label, then the two colours of the pattern (numbers of the 256 colours that terminals know).
fn colours(tone: &str) -> [u8; 4] {
    match tone {
        "blue" => [25, 231, 25, 74],
        "steel" => [60, 231, 60, 110],
        "gold" => [178, 16, 136, 179],
        "red" => [160, 231, 160, 210],
        _ => [250, 16, 242, 248],
    }
}

fn out(s: &str) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(s.as_bytes()).and_then(|()| o.flush()); // a closed pipe is no reason to break off
}

impl Show {
    pub fn new(words: Words, window: bool) -> Show {
        let quiet = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) || std::env::var_os("TERM").is_some_and(|t| t == "dumb");
        #[cfg(windows)]
        let can = crate::menu::colours();
        #[cfg(not(windows))]
        let can = true;
        Show { words, window, colour: !window && !quiet && can && std::io::stdout().is_terminal() }
    }

    fn finish(&self, template: &str, fields: &[(&str, String)]) -> String {
        let mut s = String::new();
        say::fill(template, fields, |part, strong, field| {
            let bold = strong && self.colour && !part.is_empty();
            // names and numbers inside an Arabic sentence keep their own direction
            let apart = field && self.words.arabic;
            s.push_str(if bold { "\x1b[1m" } else { "" });
            s.push_str(if apart { "\u{2068}" } else { "" });
            s.push_str(part);
            s.push_str(if apart { "\u{2069}" } else { "" });
            s.push_str(if bold { "\x1b[22m" } else { "" });
        });
        s
    }
    fn paint(&self, code: &str, s: &str) -> String {
        if self.colour { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }
    fn chip(&self, tone: &str, label: &str) -> String {
        let [back, ink, ..] = colours(tone);
        if self.colour { self.paint(&format!("1;48;5;{back};38;5;{ink}"), &format!(" {label} ")) } else { format!("[{label}]") }
    }

    /// The pattern of the page: two motifs, 16 x 16 cells each. One letter of the terminal holds two cells, one above the other.
    fn band(&self, hash: &str, tone: &str) -> String {
        if !self.colour || hash.is_empty() {
            return String::new();
        }
        let cells = core(&format!(r#"{{"do":"cells","hash":{}}}"#, quote(hash)));
        let row = |m: usize, y: usize| cells.text(&format!("motifs.{m}.{y}")).unwrap_or("").as_bytes().to_vec();
        let [.., outer, inner] = colours(tone);
        let of = |c: u8| match c {
            b'o' => Some(outer),
            b'i' => Some(inner),
            _ => None,
        };
        let mut s = String::new();
        for y in (0..16).step_by(2) {
            s.push_str("  ");
            for m in 0..2 {
                for (up, down) in row(m, y).into_iter().zip(row(m, y + 1)) {
                    match (of(up), of(down)) {
                        (None, None) => s.push(' '),
                        (Some(a), None) => s.push_str(&format!("\x1b[38;5;{a}m▀\x1b[0m")),
                        (None, Some(b)) => s.push_str(&format!("\x1b[38;5;{b}m▄\x1b[0m")),
                        (Some(a), Some(b)) => s.push_str(&format!("\x1b[38;5;{a};48;5;{b}m▀\x1b[0m")),
                    }
                }
            }
            s.push('\n');
        }
        s + "\n"
    }

    /// Finished text: into the terminal, or into a window. `sign`: 0 none, 1 look closer, 2 do not open.
    pub fn text(&self, text: &str, sign: u8) {
        #[cfg(windows)]
        if self.window {
            return crate::menu::window(name(), text.trim_end(), self.words.arabic, sign);
        }
        let _ = (self.window, sign);
        out(&format!("{}\n", text.trim_end()));
    }
    pub fn mistake(&self, text: &str) {
        if self.window {
            return self.text(text, 0);
        }
        let _ = writeln!(std::io::stderr(), "{}", text.trim_end());
    }
    pub fn hint(&self, text: &str) {
        self.mistake(text);
    }

    pub fn help(&self, commands: &[&str]) -> String {
        let w = self.words;
        let mut s = format!("{}\n{}\n\n{}\n", self.paint("1", name()), w.get("cmd.about"), w.get("cmd.usage"));
        for (c, what) in commands.iter().zip(w.list("cmd.use")) {
            s.push_str(&format!("  {c:<30}{what}\n"));
        }
        s + &format!("\n{}\n{}\n{}\nhttps://mabdelbaky1-lab.github.io/knownfile/\n", w.get("cmd.exit"), w.get("cmd.online"), w.get("cmd.gn"))
    }

    fn steps(&self, s: &mut String, steps: &[String], indent: &str) {
        for (i, step) in steps.iter().enumerate() {
            s.push_str(&format!("{indent}{}. {step}\n", i + 1));
        }
    }

    pub fn answer(&self, one: &One, about: Option<&(String, u64)>, picture: bool) {
        let w = self.words;
        let finish = |t: &str, f: &[(&str, String)]| self.finish(t, f);
        let (key, tone) = (one.key(), one.answer.text("tone").unwrap_or("grey"));
        let said = say::say(&w, &one.answer, &one.name, &finish);
        let mut s = String::from("\n");
        if one.answer.get("stale") == Some(&Value::Bool(true)) {
            s.push_str(&format!("{}\n\n", self.finish(w.get("listold"), &[("day", w.day(one.answer.text("listday").unwrap_or("")))])));
        }
        if picture {
            s.push_str(&self.band(&one.hash, tone));
        }
        self.body(&mut s, &said, tone, &one.name);
        if key == "unknown" {
            self.where_from(&mut s, one);
        }
        if one.answer.get("sign") == Some(&Value::Bool(true)) {
            s.push_str(&format!("\n{}\n{}\n", self.paint("1", w.get("sig.h")), w.get("sig.p")));
            self.steps(&mut s, &w.list("sig.s").iter().map(|t| self.finish(t, &[])).collect::<Vec<_>>(), "  ");
        }
        if let Some((error, until)) = &one.github {
            s.push_str(&format!("\nGitHub: {}\n", self.finish(w.get(error), &[("time", until.clone())])));
        }
        if let Some(limit) = &said.limit {
            s.push_str(&format!("\n{}\n{limit}\n", self.paint("1", w.get("limitH"))));
        }
        s.push_str(&format!("\n{}", self.paint("2", &self.details(one, about))));
        s.push('\n');
        self.text(
            if self.window { s.trim_start() } else { &s },
            match tone {
                "red" => 2,
                "gold" => 1,
                _ => 0,
            },
        );
    }

    fn body(&self, s: &mut String, said: &Said, tone: &str, file: &str) {
        let w = self.words;
        s.push_str(&format!("{}  {}\n\n{}\n", self.chip(tone, &said.label), self.finish("{f}", &[("f", file.into())]), self.paint("1", &said.headline)));
        for t in &said.text {
            s.push_str(&format!("{t}\n"));
        }
        for (k, v) in &said.facts {
            s.push_str(&format!("  {k}: {v}\n"));
        }
        if let Some(report) = &said.report {
            s.push_str(&format!("{}: {report}\n", said.report_label));
        }
        if !said.steps.is_empty() {
            s.push_str(&format!("\n{}\n", self.paint("1", w.get("next"))));
            self.steps(s, &said.steps, "  ");
        }
        if let Some(n) = &said.note {
            s.push_str(&format!("\n{n}\n"));
        }
    }

    /// The question that leads on after a miss.
    fn where_from(&self, s: &mut String, one: &One) {
        let w = self.words;
        let list = |k: &str| w.list(k).iter().map(|t| self.finish(t, &[])).collect::<Vec<_>>();
        let path = one.path.to_string_lossy();
        let typed = path.is_empty();
        // The command is there to be copied. A file name must not be able to smuggle another command into it.
        let plain = path.chars().all(|c| c.is_alphanumeric() || " ._-+()/\\:~,@=".contains(c)) && !path.ends_with('\\') && !path.starts_with('-');
        let path = if plain { format!("\"{path}\"") } else { "FILE".into() };
        s.push_str(&format!("\n{}\n", self.paint("1", w.get("ask.h"))));
        if !typed {
            s.push_str(&format!("\n{}\n  {} knownfile --project OWNER/PROJECT {path}\n  {}\n", self.paint("1", w.get("ask.g")), w.get("cmd.try"), w.get("cmd.gn")));
        }
        s.push_str(&format!("\n{}\n", self.paint("1", w.get("ask.w"))));
        self.steps(s, &list("ask.ws"), "  ");
        if !typed {
            s.push_str(&format!("  {} knownfile --compare {path} FILE\n", w.get("cmd.try")));
        }
        s.push_str(&format!("\n{}\n", self.paint("1", w.get("ask.o"))));
        self.steps(s, &list("ask.os"), "  ");
    }

    fn details(&self, one: &One, about: Option<&(String, u64)>) -> String {
        let w = self.words;
        let mut s = String::new();
        if let Some(n) = one.size {
            let exact = if n < 1000 { String::new() } else { format!(" ({})", w.number(n)) };
            s.push_str(&format!("{}: {}{exact}\n", w.get("det.size"), w.size(n)));
        }
        if !one.hash.is_empty() {
            s.push_str(&format!("{}: {}\n", w.get("det.fp"), one.hash));
            if let Some(e) = one.answer.get("entry").filter(|e| one.key() != "unknown" && e.text("id").is_some_and(|i| !i.is_empty())) {
                let get = |k| seen(e.text(k).unwrap_or(""));
                s.push_str(&format!("{}: {}: {} {}\n", w.get("det.entry"), get("src"), get("id"), get("ver")));
                if !get("url").is_empty() {
                    s.push_str(&format!("{}\n", get("url")));
                }
            }
        }
        if let (Some((day, n)), Some(_)) = (about, one.answer.get("listday")) {
            s.push_str(&format!("{}\n", self.finish(w.get("listday"), &[("day", w.day(day)), ("n", w.number(*n))])));
        }
        s.trim_end().to_string()
    }

    /// The two downloads, one pattern above the other.
    pub fn compared(&self, a: &One, b: &One) {
        let tone = b.answer.text("tone").unwrap_or("grey");
        let said = say::say(&self.words, &b.answer, &b.name, &|t, f| self.finish(t, f));
        let mut s = String::from("\n");
        for (one, k) in [(a, "first"), (b, "second")] {
            s.push_str(&format!("{}: {}\n{}\n{}", self.words.get(k), seen(&one.path.to_string_lossy()), one.hash, self.band(&one.hash, tone)));
        }
        s.push('\n');
        self.body(&mut s, &said, tone, "");
        if let Some(limit) = &said.limit {
            s.push_str(&format!("\n{}\n{limit}\n", self.paint("1", self.words.get("limitH"))));
        }
        self.text(&s, 0);
    }

    /// One line for each file, the most urgent ones first.
    pub fn table(&self, all: &[One], about: Option<&(String, u64)>, left: usize) {
        let w = self.words;
        let mut s = String::from("\n");
        if all.is_empty() {
            s.push_str(&format!("{}\n", w.get("fold.none")));
        } else {
            s.push_str(&format!("{}\n\n", self.paint("1", &self.finish(w.get("fold.h"), &[("n", w.number(all.len() as u64))]))));
        }
        let mut sign = 0;
        for one in all {
            let tone = one.answer.text("tone").unwrap_or("grey");
            sign = sign.max(match tone {
                "red" => 2,
                "gold" => 1,
                _ => 0,
            });
            let said = say::say(&w, &one.answer, &one.name, &|t, f| self.finish(t, f));
            let path = self.finish("{p}", &[("p", one.path.to_string_lossy().into_owned())]);
            s.push_str(&format!("{}  {path}\n    {}\n", self.chip(tone, &said.label), said.headline));
            if let Some(r) = &said.report {
                s.push_str(&format!("    {}: {r}\n", said.report_label));
            }
            if let Some((error, until)) = &one.github {
                s.push_str(&format!("    GitHub: {}\n", self.finish(w.get(error), &[("time", until.clone())])));
            }
        }
        if all.iter().any(|o| matches!(o.key(), "known" | "fresh" | "part")) {
            s.push_str(&format!("\n{}\n", w.get("limit")));
        }
        if left > 0 {
            s.push_str(&format!("\n{}", self.finish(w.get("fold.left"), &[("k", w.number(left as u64))])));
        }
        if let Some((day, n)) = about {
            s.push_str(&format!("\n{}\n", self.finish(w.get("listday"), &[("day", w.day(day)), ("n", w.number(*n))])));
        }
        self.text(if self.window { s.trim_start() } else { &s }, sign);
    }

    pub fn json(&self, all: &[&One], about: Option<&(String, u64)>, left: usize) {
        let texts = |l: &[String]| format!("[{}]", l.iter().map(|s| quote(s)).collect::<Vec<_>>().join(","));
        let maybe = |s: &Option<String>| s.as_deref().map_or("null".to_string(), quote);
        let list = about.map_or("null".into(), |(day, n)| format!(r#"{{"day":{},"files":{n}}}"#, quote(day)));
        let mut s = format!("{{\"knownfile\":{},\"list\":{list},\"left_out\":{left},\"files\":[", quote(env!("CARGO_PKG_VERSION")));
        for (i, one) in all.iter().enumerate() {
            let said = say::say(&self.words, &one.answer, &one.name, &say::plain);
            let part = |k: &str| one.answer.get(k).map_or("null".into(), write);
            s.push_str(&format!(
                "{}\n{{\"file\":{},\"path\":{},\"size\":{},\"sha256\":{},\"answer\":{},\"exit\":{},\"label\":{},\"headline\":{},\"text\":{},\"steps\":{},\"note\":{},\"limit\":{},\"report\":{},\"entry\":{},\"also\":{},\"doubts\":{},\"project\":{},\"stale\":{},\"github_error\":{}}}",
                if i > 0 { "," } else { "" },
                quote(&one.name),
                quote(&one.path.to_string_lossy()),
                one.size.map_or("null".into(), |n| n.to_string()),
                if one.hash.is_empty() { "null".into() } else { quote(&one.hash) },
                quote(one.key()),
                one.exit(),
                quote(&said.label),
                quote(&said.headline),
                texts(&said.text),
                texts(&said.steps),
                maybe(&said.note),
                maybe(&said.limit),
                maybe(&said.report),
                part("entry"),
                part("also"),
                part("doubts"),
                part("g"),
                part("stale"),
                one.github.as_ref().map_or("null".into(), |(k, t)| quote(&say::plain(self.words.get(k), &[("time", t.clone())]))),
            ));
        }
        out(&(s + "\n]}\n"));
    }
}

fn write(v: &Value) -> String {
    match v {
        Value::Text(s) => quote(s),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        Value::List(l) => format!("[{}]", l.iter().map(write).collect::<Vec<_>>().join(",")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}:{}", quote(k), write(v))).collect::<Vec<_>>().join(",")),
    }
}
