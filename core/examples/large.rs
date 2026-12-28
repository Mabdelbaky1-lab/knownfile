//! cargo run --release --example large [gigabytes]: a made-up file above 4 GB, which 32 bits cannot count. The rule for the filling is that of tests/large.js.
use knownfile_core::sha::{hex, Sha};
fn main() {
    let gb: u64 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5);
    let chunk: Vec<u8> = (0..1usize << 20).map(|i| (i * 31 + (i >> 8)) as u8).collect();
    let (mut s, t) = (Sha::new(), std::time::Instant::now());
    for _ in 0..gb * 1024 {
        s.add(&chunk);
    }
    s.add(b"end");
    println!("{} {:.2} s", hex(&s.end()), t.elapsed().as_secs_f64());
}
