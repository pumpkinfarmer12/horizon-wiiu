//! AES-128/CFB8 with lookup tables, for the Wii U: its PowerPC has no AES instructions, and the
//! `aes` crate's constant-time software AES (made for 64-bit and vector units, and paid in whole
//! blocks for every single byte of CFB8) is too slow for the world's chunks.
//!
//! The tables' timing can leak the key to other programs on the same processor; a console runs one.

const SBOX: [u8; 256] = {
    let mut sbox = [0u8; 256];
    let (mut p, mut q) = (1u8, 1u8);
    loop {
        // p *= 3, q /= 3 in GF(2^8).
        p = p ^ (p << 1) ^ if p & 0x80 != 0 { 0x1B } else { 0 };
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let x = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        sbox[p as usize] = x ^ 0x63;
        if p == 1 {
            break;
        }
    }
    sbox[0] = 0x63;
    sbox
};

/// SubBytes and MixColumns of one byte, as the big-endian column it adds to, for each row.
static T: [[u32; 256]; 4] = {
    let mut t = [[0u32; 256]; 4];
    let mut i = 0;
    while i < 256 {
        let s = SBOX[i] as u32;
        let s2 = (s << 1 ^ if s & 0x80 != 0 { 0x11B } else { 0 }) & 0xFF;
        let column = s2 << 24 | s << 16 | s << 8 | (s2 ^ s);
        let mut row = 0;
        while row < 4 {
            t[row][i] = column.rotate_right(8 * row as u32);
            row += 1;
        }
        i += 1;
    }
    t
};

#[derive(Clone)]
pub struct Key([[u32; 4]; 11]);

impl Key {
    pub fn new(key: &[u8; 16]) -> Self {
        let mut w = [[0u32; 4]; 11];
        for (w, k) in w[0].iter_mut().zip(key.chunks_exact(4)) {
            *w = u32::from_be_bytes([k[0], k[1], k[2], k[3]]);
        }
        let mut rcon = 1u8;
        for i in 1..11 {
            let t = w[i - 1][3].rotate_left(8).to_be_bytes().map(|b| SBOX[b as usize]);
            let mut t = u32::from_be_bytes(t) ^ u32::from(rcon) << 24;
            rcon = (rcon << 1) ^ if rcon & 0x80 != 0 { 0x1B } else { 0 };
            for j in 0..4 {
                t ^= w[i - 1][j];
                w[i][j] = t;
            }
        }
        Self(w)
    }

    /// The first byte of the encrypted block, which is all CFB8 takes of it.
    #[inline(always)]
    fn first(&self, r: [u32; 4]) -> u8 {
        let k = &self.0;
        let column = |s: &[u32; 4], i: usize| {
            T[0][(s[i] >> 24) as usize]
                ^ T[1][(s[(i + 1) % 4] >> 16 & 0xFF) as usize]
                ^ T[2][(s[(i + 2) % 4] >> 8 & 0xFF) as usize]
                ^ T[3][(s[(i + 3) % 4] & 0xFF) as usize]
        };
        let mut s = [r[0] ^ k[0][0], r[1] ^ k[0][1], r[2] ^ k[0][2], r[3] ^ k[0][3]];
        for k in &k[1..9] {
            s = [column(&s, 0) ^ k[0], column(&s, 1) ^ k[1], column(&s, 2) ^ k[2], column(&s, 3) ^ k[3]];
        }
        // The last round moves no byte of the first row: only the first column matters before it.
        let last = column(&s, 0) ^ k[9][0];
        SBOX[(last >> 24) as usize] ^ (k[10][0] >> 24) as u8
    }

    fn cfb8(&self, register: &mut [u8; 16], data: &mut [u8], decrypt: bool) {
        let mut r: [u32; 4] = std::array::from_fn(|i| u32::from_be_bytes(register[i * 4..i * 4 + 4].try_into().unwrap()));
        for b in data {
            let out = *b ^ self.first(r);
            let cipher = if decrypt { *b } else { out };
            *b = out;
            r = [r[0] << 8 | r[1] >> 24, r[1] << 8 | r[2] >> 24, r[2] << 8 | r[3] >> 24, r[3] << 8 | u32::from(cipher)];
        }
        for (b, r) in register.chunks_exact_mut(4).zip(r) {
            b.copy_from_slice(&r.to_be_bytes());
        }
    }

    pub fn cfb8_encrypt(&self, register: &mut [u8; 16], data: &mut [u8]) {
        self.cfb8(register, data, false);
    }

    pub fn cfb8_decrypt(&self, register: &mut [u8; 16], data: &mut [u8]) {
        self.cfb8(register, data, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::{BlockEncrypt, KeyInit};

    #[test]
    fn as_the_aes_crate_does_it() {
        for seed in 0..20u8 {
            let key: [u8; 16] = std::array::from_fn(|i| (i as u8).wrapping_mul(31) ^ seed.wrapping_mul(97));
            let (ours, theirs) = (Key::new(&key), aes::Aes128::new(&key.into()));
            let plain: Vec<u8> = (0..500u32).map(|i| (i * i + u32::from(seed)) as u8).collect();
            let (mut a, mut b) = (plain.clone(), plain.clone());
            let (mut ra, mut rb) = (key, key);
            ours.cfb8_encrypt(&mut ra, &mut a);
            for b in &mut b {
                let mut block = aes::Block::from(rb);
                theirs.encrypt_block(&mut block);
                *b ^= block[0];
                rb.copy_within(1.., 0);
                rb[15] = *b;
            }
            assert_eq!((&a, ra), (&b, rb));
            let mut r = key;
            let (front, back) = a.split_at_mut(123);
            ours.cfb8_decrypt(&mut r, front);
            ours.cfb8_decrypt(&mut r, back);
            assert_eq!(a, plain);
        }
    }
}
