//! SHA-256 comes from core/, so that list, page and command count alike. Here is only what is missing there.
pub use knownfile_core::sha::{hex, Sha};

pub fn sha(d: &[u8]) -> [u8; 32] {
    Sha::of(d)
}

/// Reads exactly 2 * N signs, big or small letters.
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let b = s.as_bytes();
    if b.len() != 2 * N {
        return None;
    }
    let mut o = [0u8; N];
    for (i, x) in o.iter_mut().enumerate() {
        *x = ((b[2 * i] as char).to_digit(16)? * 16 + (b[2 * i + 1] as char).to_digit(16)?) as u8;
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs() {
        assert_eq!(hex(&sha(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(unhex::<2>("aB01"), Some([0xab, 1]));
        assert_eq!(unhex::<2>("aB0g"), None);
        assert_eq!(unhex::<2>("aB0"), None);
    }
}
