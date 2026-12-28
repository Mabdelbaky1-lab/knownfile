//! Goes through a .tar as a stream. Nothing is unpacked to the disk.
use crate::git::Error;
use std::io::Read;

pub fn each(mut r: impl Read, wanted: impl Fn(&str) -> bool, mut f: impl FnMut(&str, &[u8])) -> Result<usize, Error> {
    let mut head = [0u8; 512];
    let (mut long, mut files) = (None::<String>, 0);
    let mut buf = vec![];
    loop {
        if let Err(e) = r.read_exact(&mut head) {
            return Err(format!("the archive ends too early: {e}").into()); // a whole one ends with an empty block
        }
        if head.iter().all(|&b| b == 0) {
            return Ok(files);
        }
        let sum: u64 = head.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { u64::from(b) }).sum();
        let text = |a: usize, b: usize| String::from_utf8_lossy(&head[a..b]).trim_end_matches('\0').to_string();
        let number = |a: usize, b: usize| u64::from_str_radix(text(a, b).trim_matches([' ', '\0']), 8);
        if number(148, 156)? != sum {
            return Err("the archive is damaged".into());
        }
        let size = number(124, 136)?;
        if size > 50_000_000 {
            return Err("a file in the archive is far too big".into());
        }
        buf.resize(size.div_ceil(512) as usize * 512, 0);
        r.read_exact(&mut buf)?;
        let body = &buf[..size as usize];
        match head[156] {
            b'x' => {
                // records "27 path=some/where\n"
                let mut b = body;
                while let Some(i) = b.iter().position(|&c| c == b' ') {
                    let n: usize = std::str::from_utf8(&b[..i])?.parse()?;
                    if n <= i || n > b.len() {
                        return Err("the archive is damaged".into());
                    }
                    if let Some(p) = b[i + 1..n - 1].strip_prefix(b"path=") {
                        long = Some(String::from_utf8_lossy(p).into_owned());
                    }
                    b = &b[n..];
                }
            }
            b'L' => long = Some(String::from_utf8_lossy(body).trim_end_matches('\0').to_string()),
            b'0' | 0 => {
                let short = if &head[257..262] == b"ustar" && head[345] != 0 { format!("{}/{}", text(345, 500), text(0, 100)) } else { text(0, 100) };
                let name = long.take().unwrap_or(short);
                let name = name.split_once('/').map_or("", |x| x.1); // without the folder that GitHub puts around it
                if wanted(name) {
                    files += 1;
                    f(name, body);
                }
            }
            b'g' => {}
            _ => long = None,
        }
    }
}
