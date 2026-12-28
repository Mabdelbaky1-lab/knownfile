//! knownfile: tells which program file this is. The file stays on this computer.
//! The decisions are made in ../core, the texts stand in ../words.js. Here: arguments, reading files, fetching pieces of the list, showing the answer.

mod fetch;
#[cfg(windows)]
mod menu;
mod say;
mod show;
mod words;

use fetch::Trouble;
use knownfile_core::{
    ask,
    sha::{Sha, hex},
};
use std::collections::HashMap;
use std::fs::File;
use std::io::{IsTerminal, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use words::{Value, Words, json, quote};

const LIST: &str = "https://mabdelbaky1-lab.github.io/knownfile/list/v1/";
const PIECE: usize = 3_000_000;
const GITHUB: usize = 12_000_000;
/// So many bytes of the start of a file go to the core. That is where a Windows program says how it is built.
const HEAD: usize = 4096;

/// The commands of the help, in the order of `cmd.use` in words.js.
const USE: [&str; 11] = [
    "knownfile FILE...",
    "knownfile FOLDER",
    "  --project OWNER/PROJECT",
    "  --older",
    "  --compare",
    "  --fingerprint SIGNS",
    "  --lang ar | en",
    "  --json",
    "  --offline FOLDER",
    "knownfile menu add | remove",
    "knownfile --version",
];

#[derive(Default)]
struct Wish {
    arabic: Option<bool>,
    json: bool,
    window: bool,
    older: bool,
    compare: bool,
    project: Option<String>,
    fingerprint: Option<String>,
    offline: Option<PathBuf>,
    paths: Vec<PathBuf>,
    menu: Option<bool>,
    help: bool,
    version: bool,
}

/// What went wrong with the arguments: key of the text, and the word it is about.
type Mistake = (&'static str, String);

fn arguments(mut args: impl Iterator<Item = std::ffi::OsString>) -> (Wish, Option<Mistake>) {
    let mut w = Wish::default();
    let mut only_paths = false;
    let mut mistake = None;
    let mut wrong = |key, arg: &str| mistake = mistake.take().or(Some((key, arg.to_string())));
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        if only_paths || !text.starts_with('-') || text == "-" {
            w.paths.push(arg.into());
            continue;
        }
        let mut next = || args.next().filter(|v| !v.is_empty());
        match text.as_str() {
            "--" => only_paths = true,
            "--json" => w.json = true,
            "--window" => w.window = true,
            "--older" => w.older = true,
            "--compare" => w.compare = true,
            "--help" | "-h" => w.help = true,
            "--version" | "-V" => w.version = true,
            "--lang" => match next().as_deref().and_then(|v| v.to_str()) {
                Some("ar") => w.arabic = Some(true),
                Some("en") => w.arabic = Some(false),
                Some(other) => wrong("cmd.bad", other),
                None => wrong("cmd.needs", &text),
            },
            "--project" | "--fingerprint" | "--offline" => match next() {
                Some(v) if text == "--project" => w.project = Some(v.to_string_lossy().into_owned()),
                Some(v) if text == "--fingerprint" => w.fingerprint = Some(v.to_string_lossy().into_owned()),
                Some(v) => w.offline = Some(v.into()),
                None => wrong("cmd.needs", &text),
            },
            _ => wrong("cmd.bad", &text),
        }
    }
    if !only_paths && w.paths.first().is_some_and(|p| p == Path::new("menu")) {
        match w.paths.get(1).and_then(|p| p.to_str()) {
            Some("add") if w.paths.len() == 2 => w.menu = Some(true),
            Some("remove") if w.paths.len() == 2 => w.menu = Some(false),
            Some(other) => wrong("cmd.bad", w.paths.get(2).map_or(other.into(), |p| p.to_string_lossy()).as_ref()),
            None => wrong("cmd.needs", "menu"),
        }
    }
    (w, mistake)
}

/// The language that the person uses on this computer.
fn arabic_here() -> bool {
    #[cfg(windows)]
    return menu::windows_is_arabic();
    #[cfg(not(windows))]
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).is_some_and(|v| v.starts_with("ar"))
}

/// Today in UTC, 2026-12-28. KNOWNFILE_TODAY is for the tests.
fn today() -> String {
    if let Ok(day) = std::env::var("KNOWNFILE_TODAY") {
        return day;
    }
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1 January 1970 as year, month, day.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (year + era * 400 + i64::from(month <= 2), month, of_year - (153 * m + 2) / 5 + 1)
}

/// Where the pieces of the list come from. Each piece is fetched once.
struct Source {
    folder: Option<PathBuf>,
    address: String,
    have: Mutex<HashMap<String, Option<String>>>,
    no_curl: AtomicBool,
}

impl Source {
    fn new(folder: Option<PathBuf>) -> Source {
        // KNOWNFILE_LIST is for the tests and for people who run a list of their own.
        let address = std::env::var("KNOWNFILE_LIST").unwrap_or_else(|_| LIST.into());
        Source { folder, address, have: Mutex::default(), no_curl: AtomicBool::new(false) }
    }
    fn piece(&self, name: &str, again: bool) -> Option<String> {
        // The names come from our own core and look like p/9b6.txt. Anything else is not fetched.
        if name.contains("..") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.')) || name.starts_with('/') {
            return None;
        }
        if !again && let Some(kept) = self.have.lock().unwrap().get(name) {
            return kept.clone();
        }
        let text = match &self.folder {
            Some(f) => std::fs::read_to_string(f.join(name)).ok(),
            None => match fetch::get(&format!("{}{name}", self.address), PIECE) {
                Ok(t) => Some(t),
                Err(e) => {
                    if e == Trouble::NoCurl {
                        self.no_curl.store(true, Ordering::Relaxed);
                    }
                    None
                }
            },
        };
        self.have.lock().unwrap().insert(name.to_string(), text.clone());
        text
    }
    /// How many files the list has, and its day.
    fn about(&self) -> Option<(String, u64)> {
        let have = self.have.lock().unwrap();
        let now = json(have.get("now.json")?.as_deref()?)?;
        Some((now.text("day")?.to_string(), now.number("fingerprints")? as u64))
    }
}

/// One file and what became of it.
pub struct One {
    path: PathBuf,
    name: String,
    size: Option<u64>,
    hash: String,
    head: String,
    answer: Value,
    /// GitHub was asked and could not answer: key of the text, and until when.
    github: Option<(&'static str, String)>,
}

impl One {
    fn new(path: &Path) -> One {
        let name = path.file_name().or_else(|| path.components().next_back().map(|c| c.as_os_str())).unwrap_or(path.as_os_str());
        One { path: path.into(), name: name.to_string_lossy().into_owned(), size: None, hash: String::new(), head: String::new(), answer: Value::Null, github: None }
    }
    fn key(&self) -> &str {
        self.answer.text("key").unwrap_or("listfail")
    }
    fn exit(&self) -> u8 {
        if self.github.is_some() {
            return 2;
        }
        self.answer.number("exit").map_or(2, |n| n as u8)
    }
}

/// A question to the core.
fn core(question: &str) -> Value {
    json(&ask(question)).unwrap_or(Value::Null)
}

fn unread(missing: bool) -> Value {
    json(&format!(r#"{{"key":"readerr","tone":"grey","rank":7,"exit":2{}}}"#, if missing { r#","missing":true"# } else { "" })).unwrap()
}

/// Works out the fingerprint. Before that the core says whether there is anything to read at all.
fn read(one: &mut One, progress: &mut dyn FnMut(f64)) {
    let meta = match std::fs::metadata(&one.path) {
        Ok(m) => m,
        Err(e) => return one.answer = unread(e.kind() == std::io::ErrorKind::NotFound),
    };
    let size = if meta.is_dir() { 0 } else { meta.len() };
    let before = core(&format!(r#"{{"do":"before","name":{},"size":{size},"folder":{}}}"#, quote(&one.name), meta.is_dir()));
    if !meta.is_dir() {
        one.size = Some(size);
    }
    if before.text("key").is_some() {
        return one.answer = before;
    }
    if !meta.is_file() {
        return one.answer = unread(false); // a pipe or a device never ends
    }
    let mut work = || -> std::io::Result<bool> {
        let (mut file, mut sha, mut done) = (File::open(&one.path)?, Sha::new(), 0);
        let mut buffer = vec![0; 1 << 20];
        loop {
            let n = match file.read(&mut buffer) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            if n == 0 {
                break;
            }
            if done < HEAD as u64 {
                let missing = HEAD - done as usize;
                one.head.extend(buffer[..n.min(missing)].iter().map(|b| format!("{b:02x}")));
            }
            sha.add(&buffer[..n]);
            done += n as u64;
            progress(done as f64 / size as f64);
        }
        one.hash = hex(&sha.end());
        Ok(done == size)
    };
    if !work().unwrap_or(false) {
        one.hash.clear();
        one.answer = unread(false);
    }
}

/// The fingerprint of some parts of the file, one after the other. The core names them when it needs the program without its signature part.
fn count(path: &Path, parts: &[Value]) -> std::io::Result<String> {
    let (mut file, mut sha) = (File::open(path)?, Sha::new());
    for p in parts {
        let (from, to) = (p.number("0").unwrap_or(0.0) as u64, p.number("1").unwrap_or(0.0) as u64);
        file.seek(SeekFrom::Start(from))?;
        let mut left = to.saturating_sub(from);
        let mut buffer = vec![0; 1 << 20];
        while left > 0 {
            let most = left.min(buffer.len() as u64) as usize;
            file.read_exact(&mut buffer[..most])?;
            sha.add(&buffer[..most]);
            left -= most as u64;
        }
    }
    Ok(hex(&sha.end()))
}

/// Asks the core, and fetches the pieces that it wants, until it has an answer.
fn decide(one: &mut One, list: &Source, today: &str, typed: bool) {
    let mut got: Vec<(String, Option<String>)> = Vec::new();
    let (mut last, mut part) = (false, String::new());
    for _ in 0..9 {
        let pieces: Vec<String> = got.iter().map(|(k, v)| format!("{}:{}", quote(k), v.as_deref().map_or("null".into(), quote))).collect();
        let answer = core(&format!(
            r#"{{"do":"decide","name":{},"size":{},"hash":{},"head":{},"today":{},"typed":{typed},"last":{last}{part},"got":{{{}}}}}"#,
            quote(&one.name),
            one.size.unwrap_or(0),
            quote(&one.hash),
            quote(&one.head),
            quote(today),
            pieces.join(",")
        ));
        let parts = answer.list("count");
        if !parts.is_empty() {
            part = format!(r#","part":{}"#, count(&one.path, parts).map_or("null".into(), |h| quote(&h)));
            continue;
        }
        let again = !answer.list("again").is_empty();
        let wants = if again { answer.list("again") } else { answer.list("want") };
        if wants.is_empty() {
            return one.answer = answer;
        }
        last |= again;
        for name in wants {
            let Value::Text(name) = name else { continue };
            got.retain(|(k, _)| k != name);
            got.push((name.clone(), list.piece(name, again)));
        }
    }
    one.answer = json(r#"{"key":"listfail","tone":"grey","rank":7,"exit":2}"#).unwrap();
}

/// Only when the person names a project, and only when the list has no answer.
fn ask_github(one: &mut One, typed: &str, older: bool, today: &str) {
    let repo = core(&format!(r#"{{"do":"repo","text":{}}}"#, quote(typed)));
    let (Some(name), Some(project), Some(releases)) = (repo.text("repo"), repo.text("project"), repo.text("releases")) else {
        return one.github = Some(("gerr.notgh", String::new()));
    };
    // KNOWNFILE_GITHUB is for the tests. The core only ever names addresses below api.github.com.
    let own = std::env::var("KNOWNFILE_GITHUB").ok();
    let get = |address: &str| {
        let Some(rest) = address.strip_prefix("https://api.github.com/") else { return r#"{"status":0}"#.to_string() };
        match fetch::get(&own.as_ref().map_or(address.to_string(), |o| format!("{o}{rest}")), GITHUB) {
            Ok(body) => format!(r#"{{"status":200,"body":{}}}"#, quote(&body)),
            Err(Trouble::Status(n, Some(reset))) => format!(r#"{{"status":{n},"body":"","remaining":"0","reset":"{reset}"}}"#),
            Err(Trouble::Status(n, None)) => format!(r#"{{"status":{n},"body":""}}"#),
            Err(_) => r#"{"status":0}"#.to_string(),
        }
    };
    let project = get(project);
    let mut pages = vec![get(releases)];
    loop {
        let answer = core(&format!(
            r#"{{"do":"github","repo":{},"name":{},"hash":{},"today":{},"project":{project},"releases":[{}]}}"#,
            quote(name),
            quote(&one.name),
            quote(&one.hash),
            quote(today),
            pages.join(",")
        ));
        if let Some(error) = answer.text("error") {
            let key = ["gerr.none", "gerr.norel", "gerr.limit"].into_iter().find(|k| k[5..] == *error).unwrap_or("gerr.net");
            let reset = answer.number("reset").unwrap_or(0.0) as u64;
            return one.github = Some((key, format!("{:02}:{:02} UTC", reset / 3600 % 24, reset / 60 % 60)));
        }
        match answer.text("more") {
            Some(more) if older && answer.text("key") == Some("noproject") && pages.len() < 10 => pages.push(get(more)),
            _ => return one.answer = answer,
        }
    }
}

/// The programs in a folder, and how many other files were left out. Goes 12 folders deep and follows no links, so it always ends.
fn walk(folder: &Path) -> (Vec<One>, usize) {
    const MOST: usize = 5000;
    let (mut found, mut left) = (Vec::new(), 0);
    let mut open = vec![(folder.to_path_buf(), 0)];
    while let Some((folder, depth)) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let Ok(kind) = e.file_type() else { continue };
            let one = One::new(&e.path());
            if kind.is_dir() && depth < 12 && !one.name.to_lowercase().ends_with(".app") {
                open.push((e.path(), depth + 1));
            } else if kind.is_file() {
                if found.len() < MOST && !one.name.starts_with('.') && worth(&one) { found.push(one) } else { left += 1 }
            }
        }
    }
    (found, left)
}

fn worth(one: &One) -> bool {
    let mut head = Vec::new();
    if let Ok(f) = File::open(&one.path) {
        let _ = f.take(64).read_to_end(&mut head);
    }
    let head: String = head.iter().map(|b| format!("{b:02x}")).collect();
    core(&format!(r#"{{"do":"worth","name":{},"head":"{head}"}}"#, quote(&one.name))).get("worth") == Some(&Value::Bool(true))
}

/// Decides about all files. The first one alone, because it fetches what all need; the others eight at a time.
fn decide_all(all: &mut [One], list: &Source, today: &str) {
    let mut open: Vec<&mut One> = all.iter_mut().filter(|o| o.answer == Value::Null).collect();
    let Some((first, rest)) = open.split_first_mut() else { return };
    decide(first, list, today, false);
    let line: Vec<Mutex<&mut One>> = rest.iter_mut().map(|o| Mutex::new(&mut **o)).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..line.len().min(8) {
            s.spawn(|| {
                while let Some(one) = line.get(next.fetch_add(1, Ordering::Relaxed)) {
                    decide(&mut one.lock().unwrap(), list, today, false);
                }
            });
        }
    });
}

/// For several files the most urgent one counts: do not open, something failed, look closer, not on our lists, known.
fn worst(codes: impl Iterator<Item = u8>) -> u8 {
    codes.min_by_key(|c| [5, 2, 4, 3, 0].iter().position(|k| k == c).unwrap_or(1)).unwrap_or(0)
}

fn main() -> ExitCode {
    let (wish, mistake) = arguments(std::env::args_os().skip(1));
    let words = Words::new(wish.arabic.unwrap_or_else(arabic_here));
    // After a right click, a double click or a file dropped on knownfile.exe, Windows opens a black window only for us. Then the answer comes in a window of its own.
    #[cfg(windows)]
    let window = !wish.json && (wish.window || (menu::own_console() && std::io::stdout().is_terminal()));
    #[cfg(not(windows))]
    let window = false;
    let shown = show::Show::new(words, window);

    if let Some((key, arg)) = mistake {
        shown.mistake(&say::plain(words.get(key), &[("arg", arg)]));
        return ExitCode::from(2);
    }
    if wish.version {
        println!("knownfile {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if let Some(add) = wish.menu {
        return menu_entry(add, &shown);
    }
    if wish.help || (wish.paths.is_empty() && wish.fingerprint.is_none()) {
        shown.text(&shown.help(&USE), 0);
        return ExitCode::from(if wish.help { 0 } else { 2 });
    }

    let today = today();
    let list = Source::new(wish.offline.clone());
    let loud = std::io::stderr().is_terminal() && !wish.json;
    let look = |one: &mut One, i: usize, n: usize| {
        let (start, name) = (Instant::now(), say::seen(&one.name));
        let mut last = None;
        read(one, &mut |at| {
            let step = (at * 100.0) as u32;
            if loud && start.elapsed().as_millis() > 300 && last != Some(step) {
                last = Some(step);
                let count = if n > 1 { format!("{i}/{n} ") } else { String::new() };
                eprint!("\r\x1b[2K{count}{} {step}%", say::plain(words.get("busy"), &[("file", name.clone())]));
            }
        });
        if last.is_some() {
            eprint!("\r\x1b[2K");
        }
    };

    if wish.compare {
        let [a, b] = &wish.paths[..] else {
            shown.mistake(words.get("cmd.two"));
            return ExitCode::from(2);
        };
        let (mut a, mut b) = (One::new(a), One::new(b));
        look(&mut a, 1, 2);
        look(&mut b, 2, 2);
        for one in [&a, &b] {
            if one.hash.is_empty() {
                shown.answer(one, None, false);
                shown.mistake(words.get("cmd.nocompare"));
                return ExitCode::from(2);
            }
        }
        // Two copies of a bad file are the same too, so what the list says about the file comes first. Without the list the comparing still works.
        let same = a.hash == b.hash;
        let names = [("a", a.name.clone()), ("b", b.name.clone())];
        for one in [&mut a, &mut b] {
            decide(one, &list, &today, false);
            let more = matches!(one.key(), "withdrawn" | "disguised" | "replaced" | "nameclue" | "known" | "fresh" | "old" | "part");
            if one.answer.text("tone") == Some("red") || (same && more) {
                if same && let Value::Object(o) = &mut one.answer {
                    o.push(("twice".into(), Value::Text(String::new())));
                    o.extend(names.map(|(k, n)| (k.into(), Value::Text(n))));
                }
                if wish.json {
                    shown.json(&[&*one], list.about().as_ref(), 0)
                } else {
                    shown.answer(one, list.about().as_ref(), true)
                }
                return ExitCode::from(one.exit());
            }
        }
        b.answer = core(&format!(r#"{{"do":"compare","a":"{}","b":"{}"}}"#, a.hash, b.hash));
        if let Value::Object(o) = &mut b.answer {
            o.extend(names.map(|(k, n)| (k.into(), Value::Text(n))));
        }
        if wish.json {
            shown.json(&[&b], None, 0)
        } else {
            shown.compared(&a, &b)
        }
        return ExitCode::from(b.exit());
    }

    let (mut all, mut left) = (Vec::new(), 0);
    let mut folder = false;
    if let Some(typed) = &wish.fingerprint {
        let asked = core(&format!(r#"{{"do":"fingerprint","text":{}}}"#, quote(typed)));
        let Some(hash) = asked.text("hash") else {
            shown.mistake(&say::plain(words.get("fpBad"), &[("n", words.number(asked.number("n").unwrap_or(0.0) as u64))]));
            return ExitCode::from(2);
        };
        let mut one = One::new(Path::new(""));
        one.hash = hash.to_string();
        decide(&mut one, &list, &today, true);
        one.name = words.get("fpFile").into();
        all.push(one);
    }
    for path in &wish.paths {
        if path.is_dir() && !path.to_string_lossy().trim_end_matches(['/', '\\']).to_lowercase().ends_with(".app") {
            folder = true;
            let (more, others) = walk(path);
            all.extend(more);
            left += others;
        } else {
            all.push(One::new(path));
        }
    }
    let n = all.len();
    for (i, one) in all.iter_mut().enumerate().filter(|(_, o)| o.answer == Value::Null) {
        look(one, i + 1, n);
    }
    decide_all(&mut all, &list, &today);

    let mut not_needed = false;
    if let Some(project) = &wish.project {
        for one in &mut all {
            // An answer of the list stays. GitHub must never turn "taken off the list" into something friendlier.
            if matches!(one.key(), "unknown" | "nameclue" | "replaced" | "script" | "noprogram") && one.github.is_none() {
                ask_github(one, project, wish.older, &today);
            } else {
                not_needed = true;
            }
        }
    }

    all.sort_by_key(|o| if folder { o.answer.number("rank").unwrap_or(99.0) as u32 } else { 0 });
    let about = list.about();
    if wish.json {
        shown.json(&all.iter().collect::<Vec<_>>(), about.as_ref(), left);
    } else if folder || (window && all.len() > 1) {
        shown.table(&all, about.as_ref(), left);
    } else {
        for one in &all {
            shown.answer(one, about.as_ref(), all.len() == 1);
        }
    }
    if not_needed && !wish.json {
        shown.hint(words.get("cmd.known"));
    }
    if list.no_curl.load(Ordering::Relaxed) {
        shown.mistake(words.get("cmd.nocurl"));
    }
    let _ = std::io::stdout().flush();
    ExitCode::from(worst(all.iter().map(One::exit)))
}

fn menu_entry(add: bool, shown: &show::Show) -> ExitCode {
    let w = shown.words;
    #[cfg(windows)]
    {
        let entry = [("entry", w.get("cmd.title").to_string())];
        let done = if add {
            match std::env::current_exe() {
                Ok(exe) => menu::add(w.get("cmd.title"), &exe, w.arabic).map(|()| format!("{}\n{}", say::plain(w.get("cmd.menuAdded"), &entry), w.get("cmd.moved"))),
                Err(e) => Err(e.raw_os_error().unwrap_or(0) as u32),
            }
        } else {
            menu::remove().map(|there| if there { say::plain(w.get("cmd.menuGone"), &entry) } else { w.get("cmd.menuNone").into() })
        };
        match done {
            Ok(text) => shown.text(&text, 0),
            Err(n) => {
                shown.mistake(&say::plain(w.get("cmd.menuFail"), &[("n", n.to_string())]));
                return ExitCode::from(2);
            }
        }
        ExitCode::SUCCESS
    }
    #[cfg(not(windows))]
    {
        let _ = add;
        shown.mistake(w.get("cmd.menuOnly"));
        ExitCode::from(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &[&str]) -> (Wish, Option<Mistake>) {
        arguments(a.iter().map(|s| s.into()))
    }

    #[test]
    fn args() {
        let (w, m) = parse(&["--lang", "ar", "--project", "a/b", "x.exe", "--json", "--", "--older", "menu"]);
        assert!(m.is_none() && w.json && !w.older && w.arabic == Some(true) && w.project.as_deref() == Some("a/b") && w.menu.is_none());
        assert_eq!(w.paths, [Path::new("x.exe"), Path::new("--older"), Path::new("menu")]);
        assert_eq!(parse(&["menu", "add"]).0.menu, Some(true));
        assert_eq!(parse(&["menu", "remove", "--lang", "en"]).0.menu, Some(false));
        assert_eq!(parse(&["./menu"]).0.menu, None);
        for (a, key) in [
            (&["--jsn"][..], "cmd.bad"),
            (&["--lang", "de"], "cmd.bad"),
            (&["--lang"], "cmd.needs"),
            (&["--project", ""], "cmd.needs"),
            (&["menu"], "cmd.needs"),
            (&["menu", "ad"], "cmd.bad"),
            (&["menu", "add", "x"], "cmd.bad"),
        ] {
            assert_eq!(parse(a).1.expect("a mistake").0, key, "{a:?}");
        }
    }

    #[test]
    fn days() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_815), (2026, 12, 28));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_818), (2026, 12, 31));
        assert_eq!(civil(20_819), (2027, 1, 1));
    }

    #[test]
    fn the_worst_one_counts() {
        assert_eq!(worst([0, 3, 4].into_iter()), 4);
        assert_eq!(worst([0, 2, 5].into_iter()), 5);
        assert_eq!(worst([4, 2, 0].into_iter()), 2);
        assert_eq!(worst([0, 0].into_iter()), 0);
    }

    #[test]
    fn help_has_a_text_for_each_command() {
        for arabic in [false, true] {
            assert_eq!(Words::new(arabic).list("cmd.use").len(), USE.len());
        }
    }

    #[test]
    fn only_pieces_of_the_list() {
        let list = Source::new(Some(std::env::temp_dir()));
        for name in ["../x", "/etc/hosts", "p/..", "p\\9b6.txt", "https://example.com/", "p/9b6.txt?x"] {
            assert_eq!(list.piece(name, false), None, "{name}");
        }
    }
}
