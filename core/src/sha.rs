//! SHA-256 for a file that comes in pieces.

use alloc::{string::String, vec::Vec};
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Clone)]
pub struct Sha {
    state: [u32; 8],
    rest: [u8; 64],
    filled: usize,
    length: u64,
}

impl Default for Sha {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha {
    pub const fn new() -> Self {
        Sha {
            state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19],
            rest: [0; 64],
            filled: 0,
            length: 0,
        }
    }

    pub fn add(&mut self, mut data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);
        if self.filled > 0 {
            let take = (64 - self.filled).min(data.len());
            self.rest[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            data = &data[take..];
            if self.filled < 64 {
                return;
            }
            let block = self.rest;
            blocks(&mut self.state, &block);
            self.filled = 0;
        }
        let full = data.len() / 64 * 64;
        blocks(&mut self.state, &data[..full]);
        let rest = &data[full..];
        self.rest[..rest.len()].copy_from_slice(rest);
        self.filled = rest.len();
    }

    /// The state after the full blocks so far: only for the picture that grows while a file is read. Not a fingerprint.
    pub fn peek(&self) -> [u8; 32] {
        let mut out = [0; 32];
        for (place, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.state) {
            *place = word.to_be_bytes();
        }
        out
    }

    pub fn end(mut self) -> [u8; 32] {
        let bits = self.length.wrapping_mul(8);
        let zeros = if self.filled < 56 { 56 - self.filled } else { 120 - self.filled };
        let mut tail = [0u8; 72];
        tail[0] = 0x80;
        tail[zeros..zeros + 8].copy_from_slice(&bits.to_be_bytes());
        self.add(&tail[..zeros + 8]);
        self.peek()
    }

    pub fn of(data: &[u8]) -> [u8; 32] {
        let mut s = Sha::new();
        s.add(data);
        s.end()
    }
}

pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        for n in [b >> 4, b & 15] {
            s.push(b"0123456789abcdef"[n as usize] as char);
        }
    }
    s
}

/// The other way round. `None` for an odd length or a sign that is not 0-9, a-f, A-F.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    let t = text.as_bytes();
    if t.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(t.len() / 2);
    for [a, b] in t.as_chunks::<2>().0 {
        bytes.push(digit(*a)? << 4 | digit(*b)?);
    }
    Some(bytes)
}

/// `n` signs, each 0-9 or a-f.
pub fn is_hex(text: &str, n: usize) -> bool {
    text.len() == n && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

macro_rules! round {
    ($a:ident,$b:ident,$c:ident,$d:ident,$e:ident,$f:ident,$g:ident,$h:ident,$kw:expr) => {
        let t = $h
            .wrapping_add($e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25))
            .wrapping_add($g ^ ($e & ($f ^ $g)))
            .wrapping_add($kw);
        $d = $d.wrapping_add(t);
        $h = t.wrapping_add($a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22)).wrapping_add(($a & $b) | ($c & ($a | $b)));
    };
}
macro_rules! rounds8 {
    ($kw:ident,$i:expr,$a:ident,$b:ident,$c:ident,$d:ident,$e:ident,$f:ident,$g:ident,$h:ident) => {
        round!($a, $b, $c, $d, $e, $f, $g, $h, $kw[$i]);
        round!($h, $a, $b, $c, $d, $e, $f, $g, $kw[$i + 1]);
        round!($g, $h, $a, $b, $c, $d, $e, $f, $kw[$i + 2]);
        round!($f, $g, $h, $a, $b, $c, $d, $e, $kw[$i + 3]);
        round!($e, $f, $g, $h, $a, $b, $c, $d, $kw[$i + 4]);
        round!($d, $e, $f, $g, $h, $a, $b, $c, $kw[$i + 5]);
        round!($c, $d, $e, $f, $g, $h, $a, $b, $kw[$i + 6]);
        round!($b, $c, $d, $e, $f, $g, $h, $a, $kw[$i + 7]);
    };
}

/// The 64 rounds. `kw`: the 64 words of the block, each with its constant already added.
#[inline(always)]
fn sixty_four(s: &mut [u32; 8], kw: &[u32; 64]) {
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *s;
    let mut i = 0;
    while i < 64 {
        rounds8!(kw, i, a, b, c, d, e, f, g, h);
        i += 8;
    }
    for (x, y) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *x = x.wrapping_add(y);
    }
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
fn blocks(s: &mut [u32; 8], data: &[u8]) {
    for b in data.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (x, p) in w.iter_mut().zip(b.as_chunks::<4>().0) {
            *x = u32::from_be_bytes(*p);
        }
        for i in 16..64 {
            let (x, y) = (w[i - 15], w[i - 2]);
            w[i] = w[i - 16]
                .wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
                .wrapping_add(w[i - 7])
                .wrapping_add(y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10));
        }
        for (x, k) in w.iter_mut().zip(K) {
            *x = x.wrapping_add(k);
        }
        sixty_four(s, &w);
    }
}

/// The same with four words at a time. Only the schedule gains from it; the rounds depend on each other.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn blocks(s: &mut [u32; 8], data: &[u8]) {
    use core::arch::wasm32::*;
    #[inline(always)]
    fn rr(x: v128, n: u32) -> v128 {
        v128_or(u32x4_shr(x, n), i32x4_shl(x, 32 - n))
    }
    #[inline(always)]
    fn s1(x: v128) -> v128 {
        v128_xor(v128_xor(rr(x, 17), rr(x, 19)), u32x4_shr(x, 10))
    }
    let zero = u32x4_splat(0);
    for b in data.as_chunks::<64>().0 {
        let mut kw = [0u32; 64];
        // SAFETY: `b` has 64 bytes, `kw` and `K` have 64 words; every place below is inside. These loads and stores need no alignment.
        unsafe {
            let k = |i: usize| v128_load(K.as_ptr().add(i) as *const v128);
            let mut m = [zero; 4];
            for i in 0..4 {
                let x = v128_load(b.as_ptr().add(i * 16) as *const v128);
                m[i] = i8x16_shuffle::<3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12>(x, x);
                v128_store(kw.as_mut_ptr().add(i * 4) as *mut v128, i32x4_add(m[i], k(i * 4)));
            }
            let mut i = 16;
            while i < 64 {
                let x = i32x4_shuffle::<1, 2, 3, 4>(m[0], m[1]); // w[i-15..]
                let s0 = v128_xor(v128_xor(rr(x, 7), rr(x, 18)), u32x4_shr(x, 3));
                let w7 = i32x4_shuffle::<1, 2, 3, 4>(m[2], m[3]); // w[i-7..]
                let t = i32x4_add(i32x4_add(m[0], s0), w7);
                let lo = i32x4_add(t, s1(i32x4_shuffle::<2, 3, 4, 4>(m[3], zero))); // the first two need w[i-2], w[i-1]
                let n = i32x4_add(lo, s1(i32x4_shuffle::<4, 4, 0, 1>(lo, zero))); // the other two need the first two
                m = [m[1], m[2], m[3], n];
                v128_store(kw.as_mut_ptr().add(i) as *mut v128, i32x4_add(n, k(i)));
                i += 4;
            }
        }
        sixty_four(s, &kw);
    }
}
