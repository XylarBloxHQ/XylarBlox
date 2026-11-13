//! Streaming DEFLATE (RFC 1951) decoder and CRC-32 for Roblox package archives.
//! Output is bounded by the caller's limit and written through a 32 KiB window.
use crate::Result;
use std::io::{Read, Write};

const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const WINDOW: usize = 32 * 1024;

pub fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *slot = c;
        }
        t
    });
    crc = !crc;
    for b in bytes {
        crc = table[((crc ^ u32::from(*b)) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

struct Bits<R> {
    input: R,
    chunk: Vec<u8>,
    pos: usize,
    end: usize,
    buf: u64,
    count: u32,
}
impl<R: Read> Bits<R> {
    fn byte(&mut self) -> Result<u8> {
        if self.pos == self.end {
            self.end = self
                .input
                .read(&mut self.chunk)
                .map_err(|e| format!("Archive read failed: {e}"))?;
            self.pos = 0;
            if self.end == 0 {
                return Err("Compressed data ended unexpectedly".into());
            }
        }
        self.pos += 1;
        Ok(self.chunk[self.pos - 1])
    }
    fn bits(&mut self, n: u32) -> Result<u32> {
        while self.count < n {
            self.buf |= u64::from(self.byte()?) << self.count;
            self.count += 8;
        }
        let v = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.count -= n;
        Ok(v)
    }
    fn align(&mut self) {
        let drop = self.count % 8;
        self.buf >>= drop;
        self.count -= drop;
    }
}

struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}
impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self> {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[usize::from(l)] += 1;
        }
        let mut left = 1i32;
        for c in &count[1..] {
            left = (left << 1) - i32::from(*c);
            if left < 0 {
                return Err("Invalid Huffman table in compressed data".into());
            }
        }
        let mut offs = [0u16; 16];
        for len in 1..15 {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[usize::from(offs[usize::from(l)])] = s as u16;
                offs[usize::from(l)] += 1;
            }
        }
        count[0] = 0;
        Ok(Self { count, symbol })
    }
    fn decode<R: Read>(&self, bits: &mut Bits<R>) -> Result<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.bits(1)? as i32;
            let count = i32::from(self.count[len]);
            if code - count < first {
                return Ok(self.symbol[(index + code - first) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("Invalid Huffman code in compressed data".into())
    }
}

struct Output<'a, W: Write> {
    buf: Vec<u8>,
    sink: &'a mut W,
    total: u64,
    limit: u64,
    crc: u32,
}
impl<W: Write> Output<'_, W> {
    fn grow(&mut self, n: usize) -> Result<()> {
        self.total += n as u64;
        if self.total > self.limit {
            return Err("Archive entry expands beyond its declared size".into());
        }
        if self.buf.len() > 8 * WINDOW {
            let keep = self.buf.len() - WINDOW;
            self.flush_to(keep)?;
        }
        Ok(())
    }
    fn flush_to(&mut self, n: usize) -> Result<()> {
        self.crc = crc32_update(self.crc, &self.buf[..n]);
        self.sink
            .write_all(&self.buf[..n])
            .map_err(|e| format!("Could not write extracted file: {e}"))?;
        self.buf.drain(..n);
        Ok(())
    }
    fn push(&mut self, b: u8) -> Result<()> {
        self.grow(1)?;
        self.buf.push(b);
        Ok(())
    }
    fn copy(&mut self, dist: usize, len: usize) -> Result<()> {
        if dist == 0 || dist > self.buf.len() {
            return Err("Compressed data refers before the start of output".into());
        }
        self.grow(len)?;
        for _ in 0..len {
            let b = self.buf[self.buf.len() - dist];
            self.buf.push(b);
        }
        Ok(())
    }
}

/// Decompresses one raw DEFLATE stream into `sink`. Returns (bytes, CRC-32).
pub fn inflate(input: impl Read, sink: &mut impl Write, limit: u64) -> Result<(u64, u32)> {
    let mut bits = Bits {
        input,
        chunk: vec![0; 64 * 1024],
        pos: 0,
        end: 0,
        buf: 0,
        count: 0,
    };
    let mut out = Output {
        buf: Vec::with_capacity(9 * WINDOW),
        sink,
        total: 0,
        limit,
        crc: 0,
    };
    let mut fixed: Option<(Huffman, Huffman)> = None;
    loop {
        let last = bits.bits(1)? == 1;
        match bits.bits(2)? {
            0 => {
                bits.align();
                let len = bits.bits(16)?;
                if bits.bits(16)? != !len & 0xffff {
                    return Err("Corrupt stored block in compressed data".into());
                }
                for _ in 0..len {
                    let b = bits.bits(8)? as u8;
                    out.push(b)?;
                }
            }
            1 => {
                if fixed.is_none() {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    fixed = Some((Huffman::new(&l)?, Huffman::new(&[5u8; 30])?));
                }
                let (lit, dist) = fixed.as_ref().ok_or("Missing fixed tables")?;
                codes(&mut bits, &mut out, lit, dist)?;
            }
            2 => {
                let (lit, dist) = dynamic(&mut bits)?;
                codes(&mut bits, &mut out, &lit, &dist)?;
            }
            _ => return Err("Invalid block type in compressed data".into()),
        }
        if last {
            break;
        }
    }
    let n = out.buf.len();
    out.flush_to(n)?;
    Ok((out.total, out.crc))
}
fn dynamic<R: Read>(bits: &mut Bits<R>) -> Result<(Huffman, Huffman)> {
    let nlen = bits.bits(5)? as usize + 257;
    let ndist = bits.bits(5)? as usize + 1;
    let ncode = bits.bits(4)? as usize + 4;
    if nlen > 286 || ndist > 30 {
        return Err("Invalid dynamic block header".into());
    }
    let mut lengths = [0u8; 320];
    for &i in &ORDER[..ncode] {
        lengths[i] = bits.bits(3)? as u8;
    }
    let lencode = Huffman::new(&lengths[..19])?;
    lengths = [0u8; 320];
    let mut i = 0;
    while i < nlen + ndist {
        let sym = lencode.decode(bits)?;
        if sym < 16 {
            lengths[i] = sym as u8;
            i += 1;
            continue;
        }
        let (value, repeat) = match sym {
            16 => {
                if i == 0 {
                    return Err("Repeat with no previous length".into());
                }
                (lengths[i - 1], 3 + bits.bits(2)? as usize)
            }
            17 => (0, 3 + bits.bits(3)? as usize),
            _ => (0, 11 + bits.bits(7)? as usize),
        };
        if i + repeat > nlen + ndist {
            return Err("Too many code lengths in dynamic block".into());
        }
        lengths[i..i + repeat].fill(value);
        i += repeat;
    }
    if lengths[256] == 0 {
        return Err("Dynamic block has no end-of-block code".into());
    }
    Ok((
        Huffman::new(&lengths[..nlen])?,
        Huffman::new(&lengths[nlen..nlen + ndist])?,
    ))
}
fn codes<R: Read, W: Write>(
    bits: &mut Bits<R>,
    out: &mut Output<'_, W>,
    lit: &Huffman,
    dist: &Huffman,
) -> Result<()> {
    loop {
        let sym = usize::from(lit.decode(bits)?);
        if sym < 256 {
            out.push(sym as u8)?;
        } else if sym == 256 {
            return Ok(());
        } else {
            let s = sym - 257;
            if s >= 29 {
                return Err("Invalid length symbol in compressed data".into());
            }
            let len = usize::from(LBASE[s]) + bits.bits(u32::from(LEXT[s]))? as usize;
            let d = usize::from(dist.decode(bits)?);
            if d >= 30 {
                return Err("Invalid distance symbol in compressed data".into());
            }
            let distance = usize::from(DBASE[d]) + bits.bits(u32::from(DEXT[d]))? as usize;
            out.copy(distance, len)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(data: &[u8]) -> Result<Vec<u8>> {
        let mut out = vec![];
        inflate(data, &mut out, 1 << 20)?;
        Ok(out)
    }
    #[test]
    fn crc_matches_reference_vector() {
        assert_eq!(crc32_update(0, b"123456789"), 0xCBF4_3926);
    }
    #[test]
    fn decodes_stored_fixed_and_rejects_corruption() {
        // Stored block: "abc".
        assert_eq!(
            run(&[1, 3, 0, 0xfc, 0xff, b'a', b'b', b'c']).unwrap(),
            b"abc"
        );
        // Fixed-Huffman "aaaaaaaaaa" with a back-reference (zlib level 9 output).
        assert_eq!(run(&[0x4b, 0x4c, 0x84, 0x01, 0x00]).unwrap(), b"aaaaaaaaaa");
        assert!(run(&[1, 3, 0, 0, 0, b'a']).is_err());
        assert!(run(&[0x07]).is_err());
        assert!(run(&[0x4b, 0x4c]).is_err());
        let mut out = vec![];
        assert!(inflate([0x4b, 0x4c, 0x84, 0x01, 0x00].as_slice(), &mut out, 4).is_err());
    }
}
