//! The MD5 message digest (RFC 1321), which FLAC uses to check its samples. It
//! finds damage and other changes. It is no protection against a person who means harm.

#[cfg(test)]
mod tests;

/// `floor(abs(sin(i + 1)) * 2^32)` for step `i` (RFC 1321, 3.4).
const SINES: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

/// How far each step rotates: four values for each round (RFC 1321, 3.4).
const ROTATIONS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];

/// A digest of the bytes given so far.
#[derive(Clone, Debug)]
pub struct Md5 {
    /// The words A, B, C, and D (RFC 1321, 3.3).
    state: [u32; 4],
    /// Bytes that do not fill a block of 64 yet.
    waiting: Vec<u8>,
    /// How many bytes were given, modulo 2^64.
    length: u64,
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

impl Md5 {
    /// A digest of nothing yet.
    pub fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            waiting: Vec::with_capacity(64),
            length: 0,
        }
    }

    /// Adds `bytes` to what is digested.
    pub fn update(&mut self, mut bytes: &[u8]) {
        let count = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        self.length = self.length.wrapping_add(count);
        if !self.waiting.is_empty() {
            let room = 64_usize.saturating_sub(self.waiting.len());
            let (head, rest) = bytes.split_at_checked(room).unwrap_or((bytes, &[]));
            self.waiting.extend_from_slice(head);
            bytes = rest;
            if self.waiting.len() < 64 {
                return;
            }
            if let Some(block) = self.waiting.first_chunk() {
                self.state = digest_block(self.state, block);
            }
            self.waiting.clear();
        }
        while let Some((block, rest)) = bytes.split_first_chunk() {
            self.state = digest_block(self.state, block);
            bytes = rest;
        }
        self.waiting.extend_from_slice(bytes);
    }

    /// The digest of everything given (RFC 1321, 3.1, 3.2, and 3.5).
    pub fn finish(mut self) -> [u8; 16] {
        let bits = self.length.wrapping_mul(8);
        // A 1 bit, then zeros until 8 bytes are left in the block.
        self.update(&[0x80]);
        while self.waiting.len() != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_le_bytes());
        let mut digest = [0; 16];
        for (bytes, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(self.state) {
            *bytes = word.to_le_bytes();
        }
        digest
    }
}

/// Goes on from `state` with one block (RFC 1321, 3.4).
fn digest_block(state: [u32; 4], block: &[u8; 64]) -> [u32; 4] {
    let mut words = [0_u32; 16];
    for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    let [mut a, mut b, mut c, mut d] = state;
    let steps = ROTATIONS.iter().zip(SINES.as_chunks::<16>().0).enumerate();
    for (round, (rotations, sines)) in steps {
        for (step, (rotation, sine)) in rotations.iter().cycle().zip(sines).enumerate() {
            let (mixed, word) = match round {
                0 => ((b & c) | (!b & d), step),
                1 => ((b & d) | (c & !d), step.wrapping_mul(5).wrapping_add(1)),
                2 => (b ^ c ^ d, step.wrapping_mul(3).wrapping_add(5)),
                _ => (c ^ (b | !d), step.wrapping_mul(7)),
            };
            let word = words.get(word & 15).copied().unwrap_or(0);
            let sum = a.wrapping_add(mixed).wrapping_add(word).wrapping_add(*sine);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(sum.rotate_left(*rotation));
        }
    }
    let [a0, b0, c0, d0] = state;
    [
        a0.wrapping_add(a),
        b0.wrapping_add(b),
        c0.wrapping_add(c),
        d0.wrapping_add(d),
    ]
}
