//! Streams built by hand, bit by bit, with every field free. It shares no code
//! with the crate, so a mistake in the crate cannot hide here.

/// Bits in the order of the stream.
#[derive(Clone, Debug, Default)]
pub struct Bits(Vec<bool>);

impl Bits {
    /// Adds the lowest `count` bits of a number, also of a negative one.
    pub fn put(mut self, number: i64, count: u32) -> Self {
        self.0
            .extend((0..count).rev().map(|bit| number >> bit.min(63) & 1 == 1));
        self
    }

    /// Adds a number in unary.
    pub fn unary(mut self, number: usize) -> Self {
        self.0.extend(std::iter::repeat_n(false, number));
        self.0.push(true);
        self
    }

    /// Adds other bits.
    pub fn and(mut self, other: &Self) -> Self {
        self.0.extend(&other.0);
        self
    }

    /// The bytes, the last one filled with `filling`.
    pub fn bytes_filled(&self, filling: bool) -> Vec<u8> {
        let byte = |bits: &[bool]| {
            (0..8).fold(0, |byte, bit| {
                byte << 1 | u8::from(bits.get(bit).copied().unwrap_or(filling))
            })
        };
        self.0.chunks(8).map(byte).collect()
    }

    /// The bytes, the last one filled with 0 bits.
    pub fn bytes(&self) -> Vec<u8> {
        self.bytes_filled(false)
    }
}

/// A subframe header with no wasted bits.
pub fn subframe(kind: i64) -> Bits {
    Bits::default().put(kind, 7).put(0, 1)
}

/// A subframe with one value.
pub fn constant(value: i64, depth: u32) -> Bits {
    subframe(0).put(value, depth)
}

/// A subframe with each sample as it is.
pub fn verbatim(samples: &[i64], depth: u32) -> Bits {
    samples
        .iter()
        .fold(subframe(1), |bits, sample| bits.put(*sample, depth))
}

/// A Rice code (RFC 9639, 9.2.7.2).
pub fn rice(residual: i64, parameter: u32) -> Bits {
    let folded = if residual >= 0 { residual * 2 } else { residual * -2 - 1 };
    Bits::default()
        .unary((folded >> parameter) as usize)
        .put(folded, parameter)
}

/// A CRC, one bit at a time.
fn crc(bytes: &[u8], width: u32, polynomial: u32) -> u32 {
    let mut crc = 0;
    for bit in bytes
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1))
    {
        let top = crc >> (width - 1) & 1;
        crc = (crc << 1) & ((1 << width) - 1);
        if top != u32::from(bit) {
            crc ^= polynomial;
        }
    }
    crc
}

/// The CRC-8 of a frame header.
pub fn crc8(bytes: &[u8]) -> u8 {
    crc(bytes, 8, 0x07) as u8
}

/// The CRC-16 of a frame.
pub fn crc16(bytes: &[u8]) -> [u8; 2] {
    (crc(bytes, 16, 0x8005) as u16).to_be_bytes()
}

/// A frame, with each field as it stands in the stream.
#[derive(Clone, Debug)]
pub struct Frame {
    pub sync: i64,
    pub is_variable: bool,
    pub size_code: i64,
    pub rate_code: i64,
    pub channels: i64,
    pub depth_code: i64,
    pub reserved: i64,
    pub number: Vec<u8>,
    /// The uncommon block size and rate.
    pub uncommon: Vec<u8>,
    pub subframes: Vec<Bits>,
    pub filling: bool,
    /// What the checksums are changed by.
    pub wrong_crc8: u8,
    pub wrong_crc16: u8,
}

impl Frame {
    /// A mono frame of 16 bits, with a block size of one byte, and everything
    /// else from streaminfo.
    pub fn mono(size: usize, subframe: Bits) -> Self {
        Self {
            sync: 0x7ffc,
            is_variable: false,
            size_code: 0b0110,
            rate_code: 0,
            channels: 0,
            depth_code: 0b100,
            reserved: 0,
            number: vec![0],
            uncommon: vec![(size - 1) as u8],
            subframes: vec![subframe],
            filling: false,
            wrong_crc8: 0,
            wrong_crc16: 0,
        }
    }

    /// The same frame with two channels.
    pub fn stereo(size: usize, layout: i64, first: Bits, second: Bits) -> Self {
        Self {
            channels: layout,
            subframes: vec![first, second],
            ..Self::mono(size, Bits::default())
        }
    }

    /// The same frame with a depth from streaminfo.
    pub fn any_depth(mut self) -> Self {
        self.depth_code = 0;
        self
    }

    /// The same frame with another number.
    pub fn numbered(mut self, number: u8) -> Self {
        self.number = vec![number];
        self
    }

    /// The bytes of the frame.
    pub fn bytes(&self) -> Vec<u8> {
        let mut header = Bits::default()
            .put(self.sync, 15)
            .put(i64::from(self.is_variable), 1)
            .put(self.size_code, 4)
            .put(self.rate_code, 4)
            .put(self.channels, 4)
            .put(self.depth_code, 3)
            .put(self.reserved, 1)
            .bytes();
        header.extend(&self.number);
        header.extend(&self.uncommon);
        header.push(crc8(&header) ^ self.wrong_crc8);
        let body = self.subframes.iter().fold(Bits::default(), Bits::and);
        header.extend(body.bytes_filled(self.filling));
        let crc = crc16(&header);
        header.extend([crc[0], crc[1] ^ self.wrong_crc16]);
        header
    }
}

/// What a stream says about itself.
#[derive(Clone, Debug)]
pub struct Stream {
    pub smallest: i64,
    pub largest: i64,
    pub rate: i64,
    pub channels: i64,
    pub bits: i64,
    pub count: i64,
    pub md5: [u8; 16],
    /// Metadata blocks after streaminfo.
    pub blocks: Vec<(u8, Vec<u8>)>,
    /// The audio.
    pub frames: Vec<Frame>,
}

impl Stream {
    /// A mono stream of 16 bits that does not state its length or its MD5.
    pub fn mono(frames: Vec<Frame>) -> Self {
        Self {
            smallest: 16,
            largest: 4096,
            rate: 48_000,
            channels: 1,
            bits: 16,
            count: 0,
            md5: [0; 16],
            blocks: Vec::new(),
            frames,
        }
    }

    /// A stream like it with two channels.
    pub fn stereo(frames: Vec<Frame>) -> Self {
        Self {
            channels: 2,
            ..Self::mono(frames)
        }
    }

    /// The streaminfo block.
    pub fn streaminfo(&self) -> Vec<u8> {
        let mut bytes = Bits::default()
            .put(self.smallest, 16)
            .put(self.largest, 16)
            .put(0, 48)
            .put(self.rate, 20)
            .put(self.channels - 1, 3)
            .put(self.bits - 1, 5)
            .put(self.count, 36)
            .bytes();
        bytes.extend(self.md5);
        bytes
    }

    /// The bytes of the stream.
    pub fn bytes(&self) -> Vec<u8> {
        let mut blocks = vec![(0, self.streaminfo())];
        blocks.extend(self.blocks.clone());
        let mut bytes = with_blocks(&blocks);
        for frame in &self.frames {
            bytes.extend(frame.bytes());
        }
        bytes
    }
}

/// The start of a stream with these metadata blocks.
pub fn with_blocks(blocks: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut bytes = b"fLaC".to_vec();
    for (number, (kind, data)) in blocks.iter().enumerate() {
        let last = u8::from(number + 1 == blocks.len()) << 7;
        let [_, size @ ..] = (data.len() as u32).to_be_bytes();
        bytes.push(last | kind);
        bytes.extend(size);
        bytes.extend(data);
    }
    bytes
}

/// A comment block (RFC 9639, 8.6).
pub fn comments(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = 4_u32.to_le_bytes().to_vec();
    bytes.extend(b"test");
    bytes.extend((fields.len() as u32).to_le_bytes());
    for field in fields {
        bytes.extend((field.len() as u32).to_le_bytes());
        bytes.extend(*field);
    }
    bytes
}
