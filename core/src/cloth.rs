//! The woven picture of a fingerprint.

use alloc::string::String;
/// Two motifs of 16 x 16 cells from the first 32 signs. A cell is `.` empty, `o` outer colour or `i` inner colour.
/// Each motif is 8 x 8 cells = 64 bits, mirrored to the right and downwards. The band repeats them: A B A B.
pub fn motifs(hash: &str) -> Option<[[String; 16]; 2]> {
    let half = |from: usize| u64::from_str_radix(hash.get(from..from + 16)?, 16).ok();
    if !crate::sha::is_hex(hash.get(..32)?, 32) {
        return None;
    }
    let one = |bits: u64| {
        core::array::from_fn(|y: usize| {
            (0..16usize)
                .map(|x| {
                    let (r, c) = (y.min(15 - y), x.min(15 - x));
                    match (bits >> (63 - (r * 8 + c)) & 1, (7 - r) + (7 - c) < 6) {
                        (0, _) => '.',
                        (_, false) => 'o',
                        (_, true) => 'i',
                    }
                })
                .collect()
        })
    };
    Some([one(half(0)?), one(half(16)?)])
}
