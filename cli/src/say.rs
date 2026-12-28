//! Which sentences belong to which answer. The page does the same in its own script; tests/same_words.mjs compares the two for every sample file.

use crate::words::{Value, Words};

/// How a sentence is finished: fields filled in, `**strong**` turned into something or taken out.
pub type Finish<'a> = &'a dyn Fn(&str, &[(&str, String)]) -> String;

#[derive(Debug, Default)]
pub struct Said {
    pub label: String,
    pub headline: String,
    pub text: Vec<String>,
    pub steps: Vec<String>,
    pub note: Option<String>,
    pub limit: Option<String>,
    /// Numbers about a GitHub project: what it is, and the value.
    pub facts: Vec<(String, String)>,
    /// Address of a report, and what to call it.
    pub report: Option<String>,
    pub report_label: String,
}

/// Signs that move the cursor, colour the terminal or turn the reading direction are shown as a mark, not obeyed.
/// Every text that comes from a list, from GitHub or from a file name goes through here.
pub fn seen(s: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    s.chars().map(|c| if odd(c) { '\u{fffd}' } else { c }).collect()
}

/// Fills `{fields}` and hands the pieces to `part(text, strong, is a field)`.
pub fn fill(template: &str, fields: &[(&str, String)], mut part: impl FnMut(&str, bool, bool)) {
    let mut strong = false;
    for (i, piece) in template.split("**").enumerate() {
        if i > 0 {
            strong = !strong;
        }
        let mut rest = piece;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((name, after)) = after.split_once('}') else { break };
            part(before, strong, false);
            let value = fields.iter().find(|(k, _)| *k == name).map(|(_, v)| seen(v));
            debug_assert!(value.is_some(), "nothing for {{{name}}} in: {template}");
            part(&value.unwrap_or_default(), strong, true);
            rest = after;
        }
        part(rest, strong, false);
    }
}

/// Without any colours or marks: for --json, and what "Copy this answer" on the page gives.
pub fn plain(template: &str, fields: &[(&str, String)]) -> String {
    let mut out = String::new();
    fill(template, fields, |s, _, _| out.push_str(s));
    out
}

/// "7-Zip 26.06"
fn program(e: &Value) -> String {
    let (name, version) = (e.text("name").unwrap_or(""), e.text("ver").unwrap_or(""));
    if name.ends_with(version) {
        return name.trim().to_string();
    }
    // "Python 3.14" and "3.14.11"
    let short =
        name.rsplit_once(' ').filter(|(_, last)| last.bytes().all(|c| c.is_ascii_digit() || c == b'.') && version.strip_prefix(last).is_some_and(|rest| rest.starts_with('.')));
    format!("{} {version}", short.map_or(name, |s| s.0)).trim().to_string()
}

/// `a` is an answer of the core, `file` the name of the file.
pub fn say(w: &Words, a: &Value, file: &str, finish: Finish) -> Said {
    let key = a.text("key").unwrap_or("listfail");
    // A script can also be a file that starts something, or a paper that can hold a program: they have words of their own.
    let words = a.text("why").filter(|w| matches!(*w, "starter" | "macros")).unwrap_or(key);
    let doubts: Vec<&str> = a.list("doubts").iter().filter_map(|d| if let Value::Text(d) = d { Some(d.as_str()) } else { None }).collect();
    let of = |k: &str| format!("{words}.{k}");
    let day = |v: Option<&str>| w.day(v.unwrap_or("").get(..10).unwrap_or(""));
    let mut fields: Vec<(&str, String)> = vec![("file", file.to_string())];
    let entry = a.get("entry").filter(|e| matches!(e, Value::Object(_)));
    if let Some(e) = entry {
        let get = |k| e.text(k).unwrap_or("").to_string();
        let list = get("src");
        let list = if list.starts_with("scoop") { "scoop" } else { &list };
        let host = if get("host").is_empty() { get("id") } else { get("host") };
        fields.extend([
            ("p", program(e)),
            ("name", get("name")),
            ("host", host),
            ("list", if w.has(&format!("list.{list}")) { w.get(&format!("list.{list}")).to_string() } else { list.to_string() }),
            ("day", day(e.text("day"))),
            ("sday", day(e.text("sday"))),
            ("ver", get("ver")),
            ("id", if matches!(list, "own" | "own-part") || get("id").is_empty() { get("name") } else { get("id") }),
        ]);
    }

    let label = if matches!(key, "known" | "old") && !doubts.is_empty() { "doubt" } else { words };
    let mut said = Said { label: w.get(&format!("chip.{label}")).to_string(), ..Said::default() };
    let (mut head, mut text, mut steps) = (of("h"), vec![of("b")], w.list(&of("s")));
    match key {
        "known" | "fresh" => {
            head = "known.h".into();
            let first = match a.text("how") {
                Some("own") => "own.b",
                Some("github") => "github.b",
                _ if key == "fresh" || entry.and_then(|e| e.text("day")).unwrap_or("").is_empty() => "known.b0",
                _ => "known.b",
            };
            text = vec![first.into()];
            steps = w.list(if matches!(a.text("how"), Some("own" | "github")) { "own.s" } else { "known.s" });
            if key == "fresh" {
                text.push("fresh.b2".into());
                steps.push(w.get("fresh.s"));
                fields.push(("later", day(a.text("later"))));
            }
            said.limit = Some(finish(w.get("limit"), &fields));
        }
        "part" => said.limit = Some(finish(w.get("limit"), &fields)),
        "old" => {
            if entry.and_then(|e| e.text("sday")).unwrap_or("").is_empty() {
                text = vec!["old.b0".into()];
            } else if doubts.contains(&"said") {
                text = vec!["old.b1".into()];
            }
        }
        "disguised" => {
            if entry.is_some() {
                text.push("disguised.known".into());
            }
        }
        "visitor" => {
            let get = |k: &str| a.text(&format!("app.{k}")).unwrap_or("").to_string();
            fields.extend([("name", get("name")), ("signer", get("signer")), ("seen", day(a.text("app.day"))), ("host", get("host"))]);
            if get("signer").is_empty() {
                steps = w.list("visitor.mac"); // a file for the Mac
            }
        }
        "unknown" => {
            if entry.is_some() {
                text.push("unknown.same".into());
            }
            if a.get("phone") == Some(&Value::Bool(true)) {
                text.push("unknown.phone".into());
            }
        }
        "project" | "noproject" => {
            let get = |k: &str| a.text(&format!("g.{k}")).unwrap_or("").to_string();
            let count = |k: &str| a.number(&format!("g.{k}")).unwrap_or(0.0) as u64;
            let yes = |k: &str| a.get(&format!("g.{k}")) == Some(&Value::Bool(true));
            fields.extend([("repo", get("repo")), ("typed", get("typed")), ("ver", get("tag")), ("day", day(a.text("g.published")))]);
            fields.extend([("n", w.number(count("compared"))), ("r", w.number(count("versions"))), ("k", w.number(count("nodigest")))]);
            if yes("renamed") {
                text.push("project.renamed".into());
            }
            if key == "project" {
                text.extend([("fork", "project.fork"), ("young", "project.young"), ("new", "project.new")].iter().filter(|(k, _)| yes(k)).map(|(_, t)| t.to_string()));
                said.limit = Some(finish(w.get("project.limit"), &fields));
                said.facts = vec![
                    (w.get("project.since").into(), day(a.text("g.created"))),
                    (w.get("project.stars").into(), w.number(count("stars"))),
                    (w.get("project.down").into(), w.number(count("downloads"))),
                ];
            } else {
                if !get("same").is_empty() {
                    text.push("noproject.same".into());
                }
                if count("nodigest") > 0 {
                    text.push("noproject.nodig".into());
                }
                if yes("source") {
                    text.push("noproject.source".into());
                    steps.clear();
                }
            }
        }
        "readerr" => text = vec![if a.get("missing").is_some() { "cmd.readmissing".into() } else { "cmd.readb".into() }],
        "same" => said.limit = Some(finish(w.get("same.limit"), &fields)),
        _ => {}
    }
    text.extend(doubts.iter().map(|d| format!("doubt.{d}")));
    if key == "withdrawn" || doubts.contains(&"said") {
        said.report = entry.and_then(|e| e.text("link")).filter(|l| l.starts_with("https://")).map(seen);
        said.report_label = w.get(if key == "withdrawn" { "withdrawn.link" } else { "doubt.link" }).into();
    }
    // Two downloads: their names, and that they are the same when something else is said about them.
    fields.extend(["a", "b"].map(|k| (k, a.text(k).unwrap_or("").to_string())));
    said.headline = finish(w.get(&head), &fields);
    said.text = text.iter().map(|t| finish(w.get(t), &fields)).collect();
    if matches!(key, "known" | "fresh") {
        said.text.extend(a.list("also").iter().take(3).map(|e| finish(w.get("also"), &[("p", program(e))])));
    }
    if a.text("twice").is_some() {
        said.text.push(finish(w.get("same.also"), &fields));
    }
    said.steps = steps.iter().map(|t| finish(t, &fields)).collect();
    said.note = w.has(&of("n")).then(|| finish(w.get(&of("n")), &fields));
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::json;

    #[test]
    fn names_of_programs() {
        let p = |n: &str, v: &str| program(&json(&format!(r#"{{"name":"{n}","ver":"{v}"}}"#)).unwrap());
        assert_eq!(p("7-Zip", "26.06"), "7-Zip 26.06");
        assert_eq!(p("Python 3.14", "3.14"), "Python 3.14");
        assert_eq!(p("Python 3.14", "3.14.11"), "Python 3.14.11");
        assert_eq!(p("Python 3.1", "3.14.11"), "Python 3.1 3.14.11");
        assert_eq!(p("Hello", ""), "Hello");
    }

    #[test]
    fn filling() {
        let f = [("a", "**x** {b}".to_string()), ("b", "\u{1b}[31mred\u{202e}".to_string())];
        assert_eq!(plain("**{a}**, {b}.", &f), "**x** {b}, \u{fffd}[31mred\u{fffd}."); // what is filled in is not read again
        let mut parts = Vec::new();
        fill("a **{b}** c", &f, |s, strong, field| parts.push((s.to_string(), strong, field)));
        assert!(parts.contains(&("\u{fffd}[31mred\u{fffd}".into(), true, true)) && parts.contains(&(" c".into(), false, false)));
    }
}
