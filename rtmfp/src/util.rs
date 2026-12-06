//! Byte-level helpers: a bounds-checked reader, the variable length integer
//! of RFC 7016 section 2.1.2, and the Internet checksum.

/// Reads big-endian fields out of a slice, returning `None` past its end.
#[derive(Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub fn remaining(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        if len > self.data.len() {
            return None;
        }
        let (head, tail) = self.data.split_at(len);
        self.data = tail;
        Some(head)
    }

    /// Everything that is left.
    pub fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.data)
    }

    pub fn peek_u8(&self) -> Option<u8> {
        self.data.first().copied()
    }

    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.bytes(2)?.try_into().ok()?))
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.bytes(4)?.try_into().ok()?))
    }

    /// A variable length unsigned integer: seven bits a byte, most
    /// significant first, the high bit set on every byte but the last.
    pub fn vlu(&mut self) -> Option<u64> {
        let mut value: u64 = 0;
        for _ in 0..10 {
            let byte = self.u8()?;
            // More than 64 bits.
            if value > u64::MAX >> 7 {
                return None;
            }
            value = (value << 7) | u64::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    /// A length-prefixed field: a variable length integer, then that many bytes.
    pub fn vlu_bytes(&mut self) -> Option<&'a [u8]> {
        let len = usize::try_from(self.vlu()?).ok()?;
        self.bytes(len)
    }
}

pub fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

pub fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

pub fn put_vlu(out: &mut Vec<u8>, value: u64) {
    let mut groups = [0u8; 10];
    let mut count = 0;
    let mut rest = value;
    loop {
        groups[count] = (rest & 0x7f) as u8;
        count += 1;
        rest >>= 7;
        if rest == 0 {
            break;
        }
    }
    for i in (0..count).rev() {
        out.push(if i == 0 { groups[i] } else { groups[i] | 0x80 });
    }
}

/// How many bytes `put_vlu` writes for a value.
pub fn vlu_len(value: u64) -> usize {
    let mut len = 1;
    let mut rest = value >> 7;
    while rest != 0 {
        len += 1;
        rest >>= 7;
    }
    len
}

pub fn put_vlu_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put_vlu(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

/// Appends a chunk: its type, its length in two bytes, its payload.
pub fn put_chunk(out: &mut Vec<u8>, kind: u8, payload: &[u8]) {
    out.push(kind);
    put_u16(out, payload.len() as u16);
    out.extend_from_slice(payload);
}

/// The 16-bit ones' complement of the ones' complement sum of the data,
/// taken as 16-bit big-endian words (RFC 1071).
pub fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let (words, last) = data.as_chunks::<2>();
    for word in words {
        sum += u32::from(u16::from_be_bytes(*word));
    }
    if let [last] = last {
        sum += u32::from(*last);
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlu_round_trip() {
        for value in [
            0u64,
            1,
            127,
            128,
            130,
            16383,
            16384,
            0xffff_ffff,
            u64::MAX >> 1,
        ] {
            let mut out = vec![];
            put_vlu(&mut out, value);
            assert_eq!(out.len(), vlu_len(value));
            let mut reader = Reader::new(&out);
            assert_eq!(reader.vlu(), Some(value));
            assert!(reader.is_empty());
        }
        let mut out = vec![];
        put_vlu(&mut out, 130);
        assert_eq!(out, [0x81, 0x02]);

        let mut out = vec![];
        put_vlu(&mut out, u64::MAX);
        assert_eq!(Reader::new(&out).vlu(), Some(u64::MAX));
    }

    #[test]
    fn vlus_over_64_bits_or_cut_short_are_refused() {
        // 65 bits.
        let mut too_big = vec![0x83];
        too_big.extend_from_slice(&[0xff; 8]);
        too_big.push(0x7f);
        assert_eq!(Reader::new(&too_big).vlu(), None);
        assert_eq!(Reader::new(&[0xff; 11]).vlu(), None);
        assert_eq!(Reader::new(&[0x80]).vlu(), None);
        assert_eq!(Reader::new(&[]).vlu(), None);
        // A length past the end.
        assert_eq!(Reader::new(&[0x05, 1, 2]).vlu_bytes(), None);
        let mut huge = vec![];
        put_vlu(&mut huge, u64::MAX);
        assert_eq!(Reader::new(&huge).vlu_bytes(), None);
    }

    #[test]
    fn checksum_of_odd_length() {
        // The trailing byte counts as the low half of a word.
        assert_eq!(checksum(&[0x00, 0x01, 0x02]), !0x0003);
        assert_eq!(checksum(&[0xff, 0xff, 0x00, 0x01]), !0x0001);
    }
}
