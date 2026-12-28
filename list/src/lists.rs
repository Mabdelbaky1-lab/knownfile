//! Reads one file of each public list: winget (YAML), Homebrew casks (Ruby), Scoop (JSON).
//! Nothing of them is run. What cannot be understood is left out and counted.
use crate::json;
use crate::sha::unhex;
use crate::text::{clean, file_name, host, percent};

pub type Print = [u8; 32];

/// One file that a list names.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub print: Print,
    pub version: String,
    pub arch: String,
    /// Language or other mark that keeps two files of the same version apart. Not shown.
    pub part: String,
    pub host: String,
    pub file: String,
}

/// One file of a list, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub items: Vec<Item>,
    /// Entries that should have had a fingerprint but had none that we can read.
    pub bad: usize,
}

fn item(print: Print, version: &str, arch: &str, part: &str, url: &str) -> Item {
    Item { print, version: clean(version, 60), arch: clean(arch, 20), part: clean(part, 30), host: host(url), file: file_name(url) }
}

// ---------------------------------------------------------------- winget

/// "Key: value # remark" without quotes. None if the line is something else.
fn yaml_pair(l: &str) -> Option<(&str, String)> {
    let (k, v) = l.split_once(':')?;
    if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric()) || !(v.is_empty() || v.starts_with([' ', '\t'])) {
        return None;
    }
    let v = v.trim();
    let v = if let Some(r) = v.strip_prefix('\'') {
        let mut o = String::new();
        let mut it = r.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\'' {
                if it.peek() != Some(&'\'') {
                    break;
                }
                it.next();
            }
            o.push(c);
        }
        o
    } else if v.starts_with('"') {
        let mut end = v.len();
        let b = v.as_bytes();
        let mut i = 1;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 1,
                b'"' => {
                    end = i + 1;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        json::read(v.get(..end).unwrap_or("")).map(|j| j.text().to_string()).unwrap_or_else(|| v.trim_matches('"').to_string())
    } else {
        v.split(" #").next().unwrap_or("").trim().to_string()
    };
    Some((k, v))
}

/// The files with fingerprints: X.installer.yaml, or the older kind where everything is in one file.
pub fn winget(s: &str) -> Manifest {
    let mut m = Manifest::default();
    let mut version = String::new();
    let mut root: [String; 4] = Default::default(); // arch, url, print, language
    let mut now: [String; 4] = Default::default();
    let mut raw: Vec<[String; 4]> = vec![];
    let mut list = false; // inside "Installers:"
    let mut column = 0; // where the keys of an entry stand; 0: no entry yet
    let slot = |k: &str| match k {
        "Architecture" | "Arch" => Some(0),
        "InstallerUrl" | "Url" => Some(1),
        "InstallerSha256" | "Sha256" => Some(2),
        "InstallerLocale" | "Language" => Some(3),
        _ => None,
    };
    for l in s.trim_start_matches('\u{feff}').lines() {
        let l = l.trim_end();
        let t = l.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let mut at = l.len() - t.len();
        let mut t = t;
        if let Some(r) = t.strip_prefix("- ") {
            let r2 = r.trim_start();
            let col = at + (t.len() - r2.len());
            if list && (column == 0 || col == column) {
                if column != 0 {
                    raw.push(std::mem::take(&mut now));
                }
                column = col;
                at = col;
                t = r2;
            } else {
                continue;
            }
        } else if at == 0 && !t.starts_with('-') {
            if list && column != 0 {
                raw.push(std::mem::take(&mut now));
            }
            list = false;
            column = 0;
        }
        let Some((k, v)) = yaml_pair(t) else { continue };
        if at == 0 {
            match k {
                "PackageIdentifier" | "Id" => m.id = clean(&v, 128),
                "PackageVersion" | "Version" => version = v,
                "PackageName" | "Name" => m.name = clean(&v, 100),
                "Publisher" => m.maker = clean(&v, 80),
                "Installers" => list = true,
                _ => {
                    if let Some(i) = slot(k) {
                        root[i] = v;
                    }
                }
            }
        } else if list && at == column {
            if let Some(i) = slot(k) {
                now[i] = v;
            }
        }
    }
    if list && column != 0 {
        raw.push(now);
    }
    if raw.is_empty() && !root[2].is_empty() {
        raw.push(Default::default());
    }
    for mut r in raw {
        for i in 0..4 {
            if r[i].is_empty() {
                r[i] = root[i].clone();
            }
        }
        match unhex::<32>(&r[2]) {
            Some(p) => m.items.push(item(p, &version, &r[0].to_ascii_lowercase(), &r[3], &r[1])),
            None => m.bad += 1,
        }
    }
    m
}

/// Name and maker from a file X.locale.Y.yaml. None if it is not the main language.
pub fn winget_words(s: &str, any: bool) -> Option<(String, String)> {
    let (mut name, mut maker, mut main) = (String::new(), String::new(), any);
    for l in s.trim_start_matches('\u{feff}').lines() {
        if l.starts_with([' ', '-', '#', '\t']) {
            continue;
        }
        if let Some((k, v)) = yaml_pair(l.trim_end()) {
            match k {
                "PackageName" => name = clean(&v, 100),
                "Publisher" => maker = clean(&v, 80),
                "ManifestType" if v == "defaultLocale" => main = true,
                _ => {}
            }
        }
    }
    (main && !name.is_empty()).then_some((name, maker))
}

// ---------------------------------------------------------------- Homebrew casks

/// The texts in quotes of one line, with the word before each ("arm:" gives "arm").
fn quoted(l: &str) -> Vec<(String, String)> {
    let b: Vec<char> = l.chars().collect();
    let (mut o, mut i, mut before) = (vec![], 0, String::new());
    while i < b.len() {
        match b[i] {
            '#' => break,
            q @ ('"' | '\'') => {
                let mut v = String::new();
                let mut deep = 0;
                i += 1;
                while i < b.len() && (b[i] != q || deep > 0) {
                    if b[i] == '\\' && i + 1 < b.len() {
                        i += 1;
                    } else if b[i] == '{' && i > 0 && b[i - 1] == '#' {
                        deep += 1;
                    } else if b[i] == '}' && deep > 0 {
                        deep -= 1;
                    }
                    v.push(b[i]);
                    i += 1;
                }
                o.push((std::mem::take(&mut before), v));
                i += 1;
            }
            ':' if i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_') => {
                let e = i;
                let mut s = i;
                while s > 0 && (b[s - 1].is_alphanumeric() || b[s - 1] == '_') {
                    s -= 1;
                }
                before = b[s..e].iter().collect();
                i += 1;
            }
            _ => i += 1,
        }
    }
    o
}

/// Works out "version.major_minor" and the like. None if we do not know the word.
fn version_word(version: &str, chain: &str) -> Option<String> {
    let mut v = version.to_string();
    let mut list: Option<Vec<String>> = None;
    let numbers = |v: &str| v.split('.').map(str::to_string).collect::<Vec<_>>();
    let mut rest = chain;
    while !rest.is_empty() {
        let r = rest.strip_prefix('.').unwrap_or(rest);
        let end = r.find(['.', '(', '[']).unwrap_or(r.len());
        let (word, mut after) = r.split_at(end);
        let mut args: Vec<String> = vec![];
        if after.starts_with('(') {
            let close = after.find(')')?;
            args = quoted(&after[..close]).into_iter().map(|x| x.1).collect();
            after = &after[close + 1..];
        }
        if word.is_empty() && after.starts_with('[') {
            let close = after.find(']')?;
            let n: usize = after[1..close].parse().ok()?;
            v = list.take()?.get(n)?.clone();
            rest = &after[close + 1..];
            continue;
        }
        if let Some(l) = list.take() {
            let n = match word {
                "first" => 0,
                "second" => 1,
                "third" => 2,
                "fourth" => 3,
                "fifth" => 4,
                "last" => l.len() - 1,
                _ => return None,
            };
            v = l.get(n)?.clone();
            rest = after;
            continue;
        }
        let join = |from: usize, n: usize| -> String { numbers(&v).into_iter().skip(from).take(n).collect::<Vec<_>>().join(".") };
        v = match word {
            "to_s" | "to_str" => v,
            "major" => join(0, 1),
            "minor" => join(1, 1),
            "patch" => join(2, 1),
            "major_minor" => join(0, 2),
            "major_minor_patch" => join(0, 3),
            "minor_patch" => join(1, 2),
            "before_comma" => v.split(',').next()?.to_string(),
            "after_comma" => v.split_once(',')?.1.to_string(),
            "before_colon" => v.split(':').next()?.to_string(),
            "after_colon" => v.split_once(':')?.1.to_string(),
            "no_dots" => v.replace('.', ""),
            "no_hyphens" => v.replace('-', ""),
            "no_underscores" => v.replace('_', ""),
            "no_dividers" => v.replace(['.', '-', '_'], ""),
            "dots_to_hyphens" => v.replace('.', "-"),
            "dots_to_underscores" => v.replace('.', "_"),
            "dots_to_slashes" => v.replace('.', "/"),
            "hyphens_to_dots" => v.replace('-', "."),
            "hyphens_to_underscores" => v.replace('-', "_"),
            "underscores_to_dots" => v.replace('_', "."),
            "underscores_to_hyphens" => v.replace('_', "-"),
            "downcase" => v.to_lowercase(),
            "upcase" => v.to_uppercase(),
            "chomp" | "delete_suffix" if args.len() == 1 => v.strip_suffix(&args[0]).unwrap_or(&v).to_string(),
            "delete_prefix" if args.len() == 1 => v.strip_prefix(&args[0]).unwrap_or(&v).to_string(),
            "delete" if args.len() == 1 && args[0].chars().count() == 1 => v.replace(&args[0], ""),
            "tr" if args.len() == 2 && args[0].chars().count() == 1 && args[1].chars().count() <= 1 => v.replace(&args[0], &args[1]),
            "sub" if args.len() == 2 => v.replacen(&args[0], &args[1], 1),
            "gsub" if args.len() == 2 => v.replace(&args[0], &args[1]),
            "csv" => {
                list = Some(v.split(',').map(str::to_string).collect());
                v
            }
            "split" if args.len() == 1 && !args[0].is_empty() => {
                list = Some(v.split(args[0].as_str()).map(str::to_string).collect());
                v
            }
            _ => return None,
        };
        rest = after;
    }
    list.is_none().then_some(v)
}

/// Fills "#{version}", "#{arch}" and "#{language}" into an address.
fn fill(url: &str, version: &str, arch: &str, language: &str) -> String {
    let mut o = String::new();
    let mut r = url;
    while let Some(i) = r.find("#{") {
        o.push_str(&r[..i]);
        let Some(e) = r[i..].find('}') else { break };
        let w = r[i + 2..i + e].trim();
        let v = if let Some(c) = w.strip_prefix("version") {
            version_word(version, c)
        } else if w == "arch" && !arch.is_empty() {
            Some(arch.to_string())
        } else if w == "language" && !language.is_empty() {
            Some(language.to_string())
        } else {
            None
        };
        match v {
            Some(v) => o.push_str(&v),
            None => o.push_str("#{?}"), // file_name() then says: not known
        }
        r = &r[i + e + 1..];
    }
    o.push_str(r);
    o
}

pub fn cask(token: &str, s: &str) -> Manifest {
    #[derive(Clone, Default)]
    struct Block {
        parent: usize,
        arch: String,
        version: Option<String>,
        url: Option<String>,
        language: String,
    }
    let mut m = Manifest { id: clean(token, 128), ..Default::default() };
    let mut blocks = vec![Block::default()];
    let mut stack: Vec<Option<usize>> = vec![]; // None: a block that does not matter
    let mut found: Vec<(Print, String, usize)> = vec![];
    let mut words: Vec<(String, String)> = vec![]; // arch arm: "arm64", intel: "x64"
    let mut open = ""; // a list that goes on in the next line
    for l in s.lines() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let here = stack.iter().rev().find_map(|x| *x).unwrap_or(0);
        let shut = matches!(stack.last(), Some(None)); // inside "livecheck do" and the like, where "version" means something else
        let word = t.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
        let known = matches!(word, "version" | "sha256" | "url" | "name" | "arch") && t[word.len()..].starts_with([' ', '\t', '(']);
        let what = if known { word } else { open };
        let starts = t.ends_with(" do") || t.contains(" do |") || (matches!(word, "if" | "unless" | "case" | "begin" | "def" | "class")) && !t.ends_with(" end");
        if starts {
            open = "";
            if word == "cask" || word == "class" {
                stack.push(Some(0));
                continue;
            }
            let arch = match word {
                "on_arm" => "arm",
                "on_intel" => "intel",
                "if" if t.contains("CPU.intel?") => "intel",
                "if" if t.contains("CPU.arm?") => "arm",
                _ => "",
            };
            if shut {
                stack.push(None);
            } else if word.starts_with("on_") || word == "language" || word == "if" {
                let p = blocks[here].clone();
                blocks.push(Block { parent: here, arch: if arch.is_empty() { p.arch } else { arch.into() }, language: p.language, ..Default::default() });
                stack.push(Some(blocks.len() - 1));
            } else {
                stack.push(None);
            }
            continue;
        }
        if word == "end" {
            stack.pop();
            open = "";
            continue;
        }
        if shut {
            continue;
        }
        if matches!(word, "else" | "elsif") && here != 0 {
            let p = blocks[here].parent;
            let arch = match blocks[here].arch.as_str() {
                "intel" if blocks[p].arch.is_empty() => "arm",
                "arm" if blocks[p].arch.is_empty() => "intel",
                a => a,
            };
            let b = Block { parent: p, arch: arch.into(), language: blocks[p].language.clone(), ..Default::default() };
            blocks.push(b);
            stack.pop();
            stack.push(Some(blocks.len() - 1));
            continue;
        }
        // the last word in quotes of a language block is its value
        if t.starts_with(['"', '\'']) && open.is_empty() && here != 0 {
            if let Some((_, v)) = quoted(t).first() {
                blocks[here].language = v.clone();
            }
            continue;
        }
        let q = quoted(t);
        match what {
            "version" if known => blocks[here].version = Some(q.first().map_or_else(|| "latest".to_string(), |x| x.1.clone())),
            "url" if known => {
                if let Some(x) = q.first() {
                    blocks[here].url.get_or_insert(x.1.clone());
                }
            }
            "name" if known && m.name.is_empty() => m.name = q.first().map_or(String::new(), |x| clean(&x.1, 100)),
            "arch" => words.extend(q.clone()),
            "sha256" => {
                for (k, v) in &q {
                    match unhex::<32>(v) {
                        Some(p) => found.push((p, k.clone(), here)),
                        None => m.bad += 1,
                    }
                }
            }
            _ => {}
        }
        let goes_on = t.ends_with(',') && (known || !open.is_empty());
        open = if goes_on { match what { "sha256" => "sha256", "arch" => "arch", "url" => "url", _ => "" } } else { "" };
    }
    let up = |mut b: usize, f: &dyn Fn(&Block) -> Option<String>| loop {
        if let Some(x) = f(&blocks[b]) {
            return x;
        }
        if b == 0 {
            // Some casks give version and address only inside the blocks for each system
            return blocks.iter().find_map(f).unwrap_or_default();
        }
        b = blocks[b].parent;
    };
    for (p, k, b) in found {
        let version = up(b, &|x| x.version.clone());
        let url = up(b, &|x| x.url.clone());
        let kind = if k.is_empty() { blocks[b].arch.clone() } else { k };
        let arch = words.iter().find(|w| w.0 == kind).map_or("", |w| w.1.as_str());
        let url = fill(&url, &version, arch, &blocks[b].language);
        let shown = version.split([',', ':']).next().unwrap_or("").to_string();
        let mut i = item(p, &shown, &kind, "", &url);
        i.part = clean(&format!("{} {}", blocks[b].language, version), 60);
        m.items.push(i);
    }
    if m.name.is_empty() {
        m.name = m.id.clone();
    }
    m
}

// ---------------------------------------------------------------- Scoop

pub fn scoop(token: &str, s: &str) -> Manifest {
    let mut m = Manifest { id: clean(token, 128), name: clean(token, 100), ..Default::default() };
    let Some(d) = json::read(s) else {
        m.bad = 1;
        return m;
    };
    let version = d.get("version").text().to_string();
    let mut one = |arch: &str, b: &json::Json| {
        let hashes = b.get("hash").texts();
        let mut urls = b.get("url").texts();
        if urls.is_empty() {
            urls = d.get("url").texts();
        }
        for (i, h) in hashes.iter().enumerate() {
            let h = h.trim();
            let h = match h.split_once(':') {
                Some(("sha256", x)) => x,
                Some(_) => continue, // md5, sha1, sha512: not our kind
                None => h,
            };
            match unhex::<32>(h) {
                Some(p) => {
                    let mut x = item(p, &version, arch, "", urls.get(i).unwrap_or(&""));
                    x.part = i.to_string();
                    m.items.push(x);
                }
                None => m.bad += 1,
            }
        }
    };
    one("", &d);
    if let json::Json::Obj(a) = d.get("architecture") {
        for (k, b) in a {
            one(k, b);
        }
    }
    m
}

/// "manifests/7/7zip/7zip/26.06" gives nothing better than the path: only for names that nobody wrote down.
pub fn last_word(id: &str) -> String {
    clean(&percent(id.rsplit('.').next().unwrap_or(id)), 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha::hex;
    const A: &str = "9b697f65ecc2d9b0152f5ee96d72dde522a7827690349d9307935dacf40f42ec";
    const B: &str = "53366338d258b8538ec1e7c673655de7ef11e73de5053d1173e217a00351ff27";

    #[test]
    fn winget_new_form() {
        let s = format!("\u{feff}# Created with a tool\r\nPackageIdentifier: 7zip.7zip\r\nPackageVersion: \"26.06\"\r\nInstallerLocale: en-US\r\nInstallerType: exe\r\nInstallers:\r\n- Architecture: x64 # remark\r\n  InstallerUrl: https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe\r\n  InstallerSha256: {}\r\n  AppsAndFeaturesEntries:\r\n  - DisplayName: x\r\n    Architecture: nonsense\r\n  InstallerSuccessCodes:\r\n  - 1\r\n- Architecture: arm64\r\n  InstallerUrl: 'https://x.com/it''s.exe'\r\n  InstallerSha256: '{B}'\r\n- Architecture: x86\r\n  InstallerSha256: 123\r\nManifestType: installer\r\nManifestVersion: 1.10.0\r\n", A.to_uppercase());
        let m = winget(&s);
        assert_eq!((m.id.as_str(), m.items.len(), m.bad), ("7zip.7zip", 2, 1));
        let i = &m.items[0];
        assert_eq!((hex(&i.print).as_str(), i.version.as_str(), i.arch.as_str(), i.host.as_str(), i.file.as_str(), i.part.as_str()), (A, "26.06", "x64", "github.com", "7z2606-x64.exe", "en-US"));
        assert_eq!((m.items[1].arch.as_str(), m.items[1].file.as_str()), ("arm64", "it's.exe"));
    }

    #[test]
    fn winget_other_forms() {
        // entries set in, wide gaps, keys of the first form of 2020, everything in one file
        let s = format!("Id: A.B\nVersion: 1.0\nName: \"A \\\"B\\\"\"\nPublisher: A\nInstallers:\n    -   Arch: x86\n        Url: http://a.com/b.msi\n        Sha256: {A}\n");
        let m = winget(&s);
        assert_eq!((m.name.as_str(), m.maker.as_str(), m.items.len()), ("A \"B\"", "A", 1));
        assert_eq!((m.items[0].arch.as_str(), m.items[0].file.as_str()), ("x86", "b.msi"));
        let m = winget(&format!("PackageIdentifier: A.B\nPackageVersion: 1\nInstallerUrl: https://a.com/b.msi\nInstallerSha256: {A}\nInstallers:\n- Architecture: x64\n- Architecture: x86\n"));
        assert_eq!(m.items.len(), 2);
        assert_eq!(winget("PackageIdentifier: A.B\nPackageVersion: 1\nDefaultLocale: en-US\nManifestType: version\n").items.len(), 0);
        assert_eq!(winget("").items.len(), 0);
        assert_eq!(winget_words("PackageName: X\nPublisher: Y\nManifestType: defaultLocale\n", false), Some(("X".into(), "Y".into())));
        assert_eq!(winget_words("PackageName: X\nPublisher: Y\nManifestType: locale\n", false), None);
    }

    #[test]
    fn casks() {
        let s = format!("cask \"blender\" do\n  arch arm: \"arm64\", intel: \"x64\"\n\n  version \"5.3.1\"\n  sha256 arm:   \"{A}\",\n         intel: \"{B}\"\n\n  url \"https://download.blender.org/release/Blender#{{version.major_minor}}/blender-#{{version}}-macos-#{{arch}}.dmg\",\n      verified: \"blender.org/\"\n  name \"Blender\"\n  desc \"3D\"\n\n  livecheck do\n    url \"https://no.example/x\"\n    regex(/x/i)\n  end\n\n  app \"Blender.app\"\nend\n");
        let m = cask("blender", &s);
        assert_eq!((m.name.as_str(), m.items.len()), ("Blender", 2));
        assert_eq!((m.items[0].file.as_str(), m.items[0].arch.as_str(), m.items[0].host.as_str(), m.items[0].version.as_str()), ("blender-5.3.1-macos-arm64.dmg", "arm", "download.blender.org", "5.3.1"));
        assert_eq!(m.items[1].file, "blender-5.3.1-macos-x64.dmg");
        let s = format!("cask 'old' do\n  on_arm do\n    version '2.0,77'\n    sha256 '{A}'\n    url \"https://a.com/a-#{{version.csv.first.no_dots}}-#{{version.csv.second}}.zip\"\n  end\n  on_intel do\n    version '1.0'\n    sha256 '{B}'\n    url \"https://a.com/i-#{{version.unknown_word}}.zip\"\n  end\n  name 'Old'\nend\n");
        let m = cask("old", &s);
        assert_eq!((m.items[0].file.as_str(), m.items[0].version.as_str(), m.items[0].arch.as_str()), ("a-20-77.zip", "2.0", "arm"));
        assert_eq!((m.items[1].file.as_str(), m.items[1].host.as_str(), m.items[1].arch.as_str()), ("", "a.com", "intel"));
        let s = format!("cask \"firefox\" do\n  version \"162.0\"\n\n  language \"ar\" do\n    sha256 \"{A}\"\n    \"ar\"\n  end\n  language \"en\", default: true do\n    sha256 \"{B}\"\n    \"en-US\"\n  end\n\n  url \"https://x.com/#{{version}}/#{{language}}/Firefox%20#{{version}}.dmg\"\nend\n");
        let m = cask("firefox", &s);
        assert_eq!(m.items.len(), 2);
        assert_eq!((m.items[1].file.as_str(), m.items[1].part.as_str()), ("Firefox 162.0.dmg", "en-US 162.0"));
        // the form of Firefox Nightly: "version" stands in a block that only looks for news
        let s = format!("cask \"n\" do\n  version \"164.0a1,2026\"\n  sha256 \"{A}\"\n  url \"https://x.com/n-#{{version.csv.first}}.dmg\"\n  livecheck do\n    url \"https://x.com/no\"\n    strategy :json do |json|\n      version = json[\"LATEST\"]\n      if version\n        \"x\"\n      end\n    end\n  end\n  name \"N\"\nend");
        let m = cask("n", &s);
        assert_eq!((m.items[0].version.as_str(), m.items[0].file.as_str(), m.name.as_str()), ("164.0a1", "n-164.0a1.dmg", "N"));
        // the older way to say arm and intel
        let s = format!("cask \"o\" do\n  if Hardware::CPU.intel?\n    version \"1.0\"\n    sha256 \"{A}\"\n    url \"https://x.com/i.dmg\"\n  else\n    version \"2.0\"\n    sha256 \"{B}\"\n    url \"https://x.com/a.dmg\"\n  end\nend");
        let m = cask("o", &s);
        assert_eq!((m.items[0].arch.as_str(), m.items[0].version.as_str(), m.items[1].arch.as_str(), m.items[1].version.as_str(), m.items[1].file.as_str()), ("intel", "1.0", "arm", "2.0", "a.dmg"));
        assert_eq!(cask("c", "cask \"c\" do\n  version :latest\n  sha256 :no_check\n  url \"https://a.com/x.dmg\"\nend").items.len(), 0);
    }

    #[test]
    fn version_words() {
        for (v, w, want) in [("1.2.3", "", Some("1.2.3")), ("1.2.3", ".major", Some("1")), ("1.2.3,45", ".after_comma", Some("45")), ("1.2,3", ".csv.first.dots_to_hyphens", Some("1-2")), ("1.2", ".csv.second", None), ("1.2,x", ".csv[1]", Some("x")), ("1-2", ".tr(\"-\", \"_\")", Some("1_2")), ("1.2", ".csv", None), ("1.2", ".gsub(/x/, \"\")", None)] {
            assert_eq!(version_word(v, w).as_deref(), want, "{v}{w}");
        }
    }

    #[test]
    fn scoops() {
        let m = scoop("x", &format!("{{\"version\":\"1.0\",\"architecture\":{{\"64bit\":{{\"url\":[\"https://a.com/a.zip#/dl.7z\",\"https://a.com/b.zip\"],\"hash\":[\"sha256:{A}\",\"md5:00\"]}},\"32bit\":{{\"url\":\"https://a.com/c.zip\",\"hash\":\"{B}\"}}}}}}"));
        assert_eq!((m.items.len(), m.bad), (2, 0));
        assert_eq!((m.items[0].file.as_str(), m.items[1].arch.as_str()), ("a.zip", "32bit"));
        assert_eq!(scoop("x", "{").bad, 1);
    }

    /// Damaged and hostile files must never stop the builder. The same dice every time.
    #[test]
    fn damaged_files_do_no_harm() {
        let seeds = [
            format!("PackageIdentifier: A.B\nPackageVersion: \"1.0\"\nInstallers:\n- Architecture: x64\n  InstallerUrl: 'https://a.com/ä%20b.exe?x=%zz#'\n  InstallerSha256: {A}\nPublisher: é # x\n"),
            format!("cask \"b\" do\n  arch arm: \"a\", intel: \"x\"\n  on_arm do\n    version \"1.2,3:é\"\n    sha256 arm: \"{A}\",\n      intel: \"{B}\"\n  end\n  language \"en\" do\n    \"en\"\n  end\n  url \"https://a.com/#{{version.csv.first.gsub(\"é\",\"\")}}-#{{version.csv[1]}}#{{arch}}.dmg\"\n  name 'B'\nend\n"),
            format!("{{\"version\":\"1\",\"url\":[\"https://a.com/é.zip\"],\"hash\":\"sha256:{A}\",\"architecture\":{{\"64bit\":{{\"hash\":[\"{B}\",\"\\u00e9\"]}}}}}}"),
        ];
        let mut d = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: usize| {
            d ^= d << 13;
            d ^= d >> 7;
            d ^= d << 17;
            (d % n as u64) as usize
        };
        const SIGNS: &[&str] = &["\"", "'", "#{", "}", "(", ")", "[", "]", ":", ",", "\\", "\n", " ", "é", "\u{202e}", "- ", "end", " do", "version", ".", "%", "@", "/"];
        for i in 0..60_000 {
            let mut t: Vec<char> = seeds[i % 3].chars().collect();
            for _ in 0..=dice(6) {
                let at = dice(t.len());
                match dice(3) {
                    0 => drop(t.remove(at)),
                    1 => t.splice(at..at, SIGNS[dice(SIGNS.len())].chars()).for_each(drop),
                    _ => t.truncate(t.len().max(2) - dice(t.len() / 8 + 1).min(t.len() - 1)),
                }
            }
            let t: String = t.into_iter().collect();
            for m in [winget(&t), cask("x", &t), scoop("x", &t)] {
                for i in m.items {
                    assert!(!i.file.contains(['/', '\n', '\t', '\u{202e}']) && !i.host.contains(['@', '/']), "{i:?}");
                }
            }
            let _ = winget_words(&t, true);
        }
    }
}
