//! Gets small texts: pieces of the list and GitHub's answers. curl does the talking; Windows, Mac and most Linux systems bring it along.
//! curl gets no settings from the user's own curl file, follows no redirect, and stops after 3 MB for a piece and 12 MB for GitHub.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// There is no curl on this computer.
    NoCurl,
    /// No connection, too slow, too large, not a clean answer.
    Net,
    /// The host answered with another status than 200. The number, and for GitHub the second (since 1970) from which on it answers again.
    Status(u16, Option<u64>),
}

/// The curl of the system. On Windows never one that lies in the folder in which the command was started.
fn curl() -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        return PathBuf::from(root).join("System32").join("curl.exe");
    }
    let usual = PathBuf::from("/usr/bin/curl");
    if usual.exists() { usual } else { "curl".into() }
}

pub fn get(address: &str, most: usize) -> Result<String, Trouble> {
    // http only for tests on the own computer
    let own = address.starts_with("http://127.0.0.1:");
    if !own && !address.starts_with("https://") {
        return Err(Trouble::Net);
    }
    let out = Command::new(curl())
        .arg("-q") // has to be the first: no .curlrc
        .args(["--silent", "--include", "--suppress-connect-headers", "--globoff", "--connect-timeout", "10", "--max-time", "60"])
        .args(["--proto", if own { "=http" } else { "=https" }])
        .args(["--max-filesize", &most.to_string()])
        .args(["--user-agent", concat!("knownfile/", env!("CARGO_PKG_VERSION"))])
        .args(["--url", address])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| if e.kind() == ErrorKind::NotFound { Trouble::NoCurl } else { Trouble::Net })?;
    if !out.status.success() || out.stdout.len() > most + 65_536 {
        return Err(Trouble::Net);
    }
    read(out.stdout)
}

/// Splits headers and body. `HTTP/1.1 100` and the like stand before the real answer.
fn read(bytes: Vec<u8>) -> Result<String, Trouble> {
    let mut rest = String::from_utf8(bytes).map_err(|_| Trouble::Net)?;
    loop {
        let (head, body) = rest.split_once("\r\n\r\n").ok_or(Trouble::Net)?;
        let status: u16 = head.strip_prefix("HTTP/").and_then(|h| h.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).ok_or(Trouble::Net)?;
        if (100..200).contains(&status) {
            rest = body.to_string();
            continue;
        }
        if status != 200 {
            let again = head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("x-ratelimit-reset"));
            return Err(Trouble::Status(status, again.and_then(|(_, v)| v.trim().parse().ok())));
        }
        return Ok(body.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let r = |s: &str| read(s.as_bytes().to_vec());
        assert_eq!(r("HTTP/2 200 \r\ncontent-type: text/plain\r\n\r\n#knownfile 1\nx\r\n\r\ny"), Ok("#knownfile 1\nx\r\n\r\ny".into()));
        assert_eq!(r("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\na: b\r\n\r\nbody"), Ok("body".into()));
        assert_eq!(r("HTTP/2 404 \r\na: b\r\n\r\nnot there"), Err(Trouble::Status(404, None)));
        assert_eq!(r("HTTP/2 403 \r\nX-RateLimit-Reset: 1798000000\r\n\r\n{}"), Err(Trouble::Status(403, Some(1798000000))));
        for bad in ["", "hello", "HTTP/2 200", "HTTP/2 two\r\n\r\nx"] {
            assert_eq!(r(bad), Err(Trouble::Net));
        }
        assert_eq!(read(vec![b'H', 0xff, 0xfe]), Err(Trouble::Net));
    }

    #[test]
    fn only_https() {
        for a in ["http://example.com/", "file:///etc/hosts", "ftp://example.com/", "-o/tmp/x", "http://127.0.0.1.example.com/"] {
            assert_eq!(get(a, 100), Err(Trouble::Net), "{a}");
        }
    }
}
