//! One question for each line of the input, one answer for each line of the output. For the tests that compare this with the module.
use std::io::{BufRead, Write};

fn main() {
    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line.expect("input");
        let _ = writeln!(out, "{}", knownfile_core::ask(std::str::from_utf8(&line).unwrap_or("")));
    }
}
