//! A project on GitHub: reading the typed address, and looking for the file among the published ones.
//! GitHub works out the fingerprint of each published file itself (`digest`, for files from June 2025 on).

use crate::json::{cat, Fields, J};
use crate::judge::{answer, dressed};
use crate::sha::is_hex;
use crate::{cut, day, name};
use alloc::{borrow::ToOwned, string::String, vec::Vec};

const PER_PAGE: usize = 20;
/// Below one of these a project is "young or little known".
const FEW_STARS: i64 = 20;
const YOUNG_DAYS: i64 = 90;
/// The visitor alone has named the project, and a name with one other letter is quickly made. So blue only from here on.
const WELL_KNOWN_STARS: i64 = 1000;
const WELL_KNOWN_DAYS: i64 = 365;
/// A version of the last days that few people have fetched: nobody may have noticed yet that something is wrong with it.
const NEW_DAYS: i64 = 7;
const FEW_DOWNLOADS: i64 = 100;

/// `owner/project` from what a person typed or pasted: the address of any page of the project, or just the two names.
pub fn repo_of(text: &str) -> Option<String> {
    let t = cut::trim(text, |c| {
        c.is_whitespace() || c.is_control() || matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}' | '<' | '>')
    });
    let without = |s: &'_ str, start: &str| match s.get(..start.len()) {
        Some(p) if p.eq_ignore_ascii_case(start) => Some(start.len()),
        _ => None,
    };
    let mut s = t;
    let mut long = false;
    for (start, there) in [("https://", false), ("http://", false), ("www.", false), ("github.com/", true), ("git@github.com:", true)] {
        if let Some(n) = without(s, start).filter(|_| !long) {
            s = s.get(n..)?;
            long = there;
        }
    }
    if !long && s.len() != t.len() {
        return None; // an address, but of another place
    }
    let mut parts = cut::split(s, |c| matches!(c, b'/' | b'?' | b'#'));
    let (owner, project) = (parts.next()?, parts.next()?);
    if !long && s.len() != owner.len() + 1 + project.len() {
        return None;
    }
    let project = project.strip_suffix(".git").unwrap_or(project);
    let word = |s: &str, more: &[u8]| s.bytes().all(|c| c.is_ascii_alphanumeric() || more.contains(&c));
    let good = (1..=39).contains(&owner.len())
        && word(owner, b"-_")
        && (1..=100).contains(&project.len())
        && word(project, b"-_.")
        && !matches!(project, "." | "..");
    good.then(|| cat(&[owner, "/", project]))
}

pub fn project_address(repo: &str) -> String {
    cat(&["https://api.github.com/repos/", repo])
}

pub fn releases_address(repo: &str, page: usize) -> String {
    cat(&[&project_address(repo), "/releases?per_page=20&page=", &J::Num(page as i64).write()])
}

fn error(code: &str) -> J {
    failed(code, J::Null)
}

fn failed(code: &str, reset: J) -> J {
    Fields::default().texts(&[("error", code)]).put("reset", reset).done()
}

/// One answer of GitHub: `{status, body, remaining, reset}`.
fn open(r: &J, nothing: &str) -> Result<J, J> {
    let status = r.get("status").num().unwrap_or(0);
    let limit = status == 429 || (status == 403 && matches!(cut::trim(r.get("remaining").str(), cut::blank), "" | "0"));
    match status {
        200 => crate::json::read(r.get("body").str()).ok_or_else(|| error("net")),
        404 | 410 | 451 => Err(error(nothing)),
        _ if limit => {
            // Seconds since 1970, as text. JSON's reader does for a number too.
            let reset = crate::json::read(r.get("reset").str()).filter(|n| n.num().is_some_and(|n| n > 0)).unwrap_or(J::Null);
            Err(failed("limit", reset))
        }
        _ => Err(error("net")),
    }
}

/// Fields: repo (as `repo_of` gave it), name, hash, today, project, releases. `None`: the question itself is wrong.
pub fn look(q: &J) -> Option<J> {
    let repo = repo_of(q.get("repo").text()?)?;
    let (file, hash) = (q.get("name").str(), q.get("hash").text()?);
    let today = day::read(q.get("today").text()?)?;
    if !is_hex(hash, 64) || q.get("releases").list().is_empty() {
        return None;
    }
    Some(search(q, &repo, file, hash, today).unwrap_or_else(|e| e))
}

struct Project {
    /// The name that GitHub gives, which may be a newer one than the typed one.
    repo: String,
    created: String,
    age: i64,
    stars: i64,
    parent: String,
}

fn project(p: &J, today: i64) -> Option<Project> {
    let created = p.get("created_at").text()?;
    Some(Project {
        repo: repo_of(p.get("full_name").text()?)?,
        created: created.to_owned(),
        age: today - day::read(created)?,
        stars: p.get("stargazers_count").num()?,
        parent: p.get("parent").get("full_name").text().and_then(repo_of).unwrap_or_default(),
    })
}

fn search(q: &J, typed: &str, file: &str, hash: &str, today: i64) -> Result<J, J> {
    let about = open(q.get("project"), "none")?;
    let p = project(&about, today).ok_or_else(|| error("net"))?;
    let mut pages = Vec::new();
    for r in q.get("releases").list() {
        match open(r, "norel")? {
            J::Arr(page) => pages.push(page),
            _ => return Err(error("net")),
        }
    }

    let tidied = name::tidy(file);
    let (mut files, mut versions, mut nodigest) = (0, 0, 0);
    let mut hit = None;
    let mut same = String::new();
    let mut source = source_archive(&tidied, &p.repo, about.get("default_branch").str());
    for release in pages.iter().flatten().filter(|r| !r.get("draft").yes()) {
        versions += 1;
        source |= source_archive(&tidied, &p.repo, release.get("tag_name").str());
        for asset in release.get("assets").list() {
            files += 1;
            let digest = name::small(asset.get("digest").str().strip_prefix("sha256:").unwrap_or(""));
            if !is_hex(&digest, 64) {
                nodigest += 1;
            } else if digest == hash {
                hit = hit.or(Some((release, asset)));
            } else if same.is_empty() && !tidied.is_empty() && name::tidy(asset.get("name").str()) == tidied {
                same = digest;
            }
        }
    }
    let more = pages.last().is_some_and(|l| l.len() == PER_PAGE);
    if files == 0 && !more {
        return Err(error("norel"));
    }

    let young = p.stars < FEW_STARS || p.age < YOUNG_DAYS;
    let renamed = !p.repo.eq_ignore_ascii_case(typed);
    let mut g = Fields::default();
    g.texts(&[("repo", &p.repo), ("created", &p.created), ("parent", &p.parent)])
        .nums(&[("stars", p.stars), ("files", files), ("compared", files - nodigest), ("nodigest", nodigest), ("versions", versions)])
        .yes("fork", about.get("fork").yes())
        .yes("young", young)
        .yes("renamed", renamed)
        .texts(&[("typed", typed)]);
    let mut next = J::Null;
    let mut a = if let Some((release, asset)) = hit {
        let published = release.get("published_at").text().unwrap_or(release.get("created_at").str());
        let downloads = asset.get("download_count").num().unwrap_or(0);
        let new = downloads < FEW_DOWNLOADS && day::read(published).is_none_or(|d| today - d < NEW_DAYS);
        g.texts(&[("hash", hash), ("tag", release.get("tag_name").str()), ("published", published), ("file", asset.get("name").str())])
            .nums(&[("downloads", downloads)])
            .yes("new", new);
        // The file is the project's own. Whether it is the right project is another question.
        if young || new {
            dressed("project", ("gold", 4, 4))
        } else if p.stars < WELL_KNOWN_STARS || p.age < WELL_KNOWN_DAYS || renamed {
            dressed("project", ("steel", 8, 4))
        } else {
            answer("project")
        }
    } else {
        if more {
            next = J::Str(releases_address(&p.repo, pages.len() + 1));
        }
        g.yes("source", source && same.is_empty()).texts(&[("same", &same)]);
        answer("noproject")
    };
    Ok(a.put("g", g.done()).put("more", next).done())
}

/// GitHub packs the source of every version by itself, as `project-1.2.zip`. Those archives have no fingerprint there.
fn source_archive(tidied: &str, repo: &str, tag: &str) -> bool {
    let Some(stem) = tidied.strip_suffix(".zip").or_else(|| tidied.strip_suffix(".tar.gz")) else { return false };
    let project = name::small(cut::split(repo, |c| c == b'/').nth(1).unwrap_or(""));
    let Some(version) = stem.strip_prefix(project.as_str()).and_then(|r| r.strip_prefix("-")) else { return false };
    let same = |t: &str| !t.is_empty() && t.bytes().map(|c| if c == b'/' { b'-' } else { c }).eq(version.bytes());
    let tag = name::small(tag);
    same(&tag) || tag.strip_prefix("v").is_some_and(same)
}
