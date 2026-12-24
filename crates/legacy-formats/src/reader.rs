use crate::{ParseError, ParseResult};

/// A cursor over untrusted bytes that checks every read.
///
/// Reads never go past the end of the input and never panic. Each multi-byte
/// read names its byte order, so the parser for each format states the order
/// its spec section gives.
#[derive(Debug, Clone)]
pub struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    /// Starts reading at the first byte of `data`.
    #[must_use]
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// The whole input.
    #[must_use]
    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    /// The length of the whole input in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the input is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The current position, counted from the start of the input.
    #[must_use]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// How many bytes are left after the current position.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Whether the current position is at the end of the input.
    #[must_use]
    pub fn at_end(&self) -> bool {
        self.remaining() == 0
    }

    /// Moves to an absolute offset, which may be the end of the input.
    pub fn seek(&mut self, offset: u64) -> ParseResult<()> {
        let pos = self.checked_range(offset, 0)?.start;
        self.pos = pos;
        Ok(())
    }

    /// Moves forward by `count` bytes.
    pub fn skip(&mut self, count: usize) -> ParseResult<()> {
        self.take(count).map(|_| ())
    }

    /// Reads `count` bytes and moves past them.
    pub fn take(&mut self, count: usize) -> ParseResult<&'a [u8]> {
        let start = self.pos;
        let end = start
            .checked_add(count)
            .filter(|&end| end <= self.data.len());
        match end.and_then(|end| self.data.get(start..end).map(|bytes| (end, bytes))) {
            Some((end, bytes)) => {
                self.pos = end;
                Ok(bytes)
            }
            None => Err(ParseError::UnexpectedEnd {
                offset: start,
                needed: count,
                available: self.remaining(),
            }),
        }
    }

    /// Reads a fixed number of bytes as an array.
    pub fn array<const N: usize>(&mut self) -> ParseResult<[u8; N]> {
        let bytes = self.take(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(bytes);
        Ok(out)
    }

    /// Reads one byte.
    pub fn u8(&mut self) -> ParseResult<u8> {
        self.array::<1>().map(|[b]| b)
    }

    /// Reads an unsigned 16-bit integer, least significant byte first.
    pub fn u16_le(&mut self) -> ParseResult<u16> {
        self.array().map(u16::from_le_bytes)
    }

    /// Reads an unsigned 32-bit integer, least significant byte first.
    pub fn u32_le(&mut self) -> ParseResult<u32> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads a signed 16-bit integer, least significant byte first.
    pub fn i16_le(&mut self) -> ParseResult<i16> {
        self.array().map(i16::from_le_bytes)
    }

    /// Reads a signed 32-bit integer, least significant byte first.
    pub fn i32_le(&mut self) -> ParseResult<i32> {
        self.array().map(i32::from_le_bytes)
    }

    /// Reads a 32-bit IEEE 754 float, least significant byte first.
    ///
    /// The value is returned as stored. It may be NaN or infinite, so
    /// parsers check it where the format allows only finite values.
    pub fn f32_le(&mut self) -> ParseResult<f32> {
        self.array().map(f32::from_le_bytes)
    }

    /// A reader over `len` bytes at absolute `offset`, both taken from the
    /// file and therefore checked against the input.
    ///
    /// The new reader starts at its own position 0. Errors from it report
    /// positions inside that range.
    pub fn sub_reader(&self, offset: u64, len: u64) -> ParseResult<ByteReader<'a>> {
        let range = self.checked_range(offset, len)?;
        match self.data.get(range) {
            Some(bytes) => Ok(ByteReader::new(bytes)),
            None => Err(self.out_of_range(offset, len)),
        }
    }

    /// The bytes of `len` at absolute `offset`, checked against the input.
    pub fn slice_at(&self, offset: u64, len: u64) -> ParseResult<&'a [u8]> {
        self.sub_reader(offset, len).map(|r| r.data)
    }

    fn checked_range(&self, offset: u64, len: u64) -> ParseResult<std::ops::Range<usize>> {
        let start = usize::try_from(offset).ok();
        let count = usize::try_from(len).ok();
        let range = start
            .zip(count)
            .and_then(|(start, count)| start.checked_add(count).map(|end| start..end))
            .filter(|range| range.end <= self.data.len());
        range.ok_or_else(|| self.out_of_range(offset, len))
    }

    fn out_of_range(&self, offset: u64, len: u64) -> ParseError {
        ParseError::OutOfRange {
            offset,
            len,
            input_len: self.data.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_in_order() {
        let data = [
            0x01, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12, 0xff, 0xff, 0x00, 0x00, 0x80, 0x3f,
        ];
        let mut r = ByteReader::new(&data);
        assert_eq!(r.u8().unwrap(), 0x01);
        assert_eq!(r.u16_le().unwrap(), 0x1234);
        assert_eq!(r.u32_le().unwrap(), 0x1234_5678);
        assert_eq!(r.i16_le().unwrap(), -1);
        assert!((r.f32_le().unwrap() - 1.0).abs() < f32::EPSILON);
        assert!(r.at_end());
    }

    #[test]
    fn short_read_is_an_error_and_keeps_position() {
        let mut r = ByteReader::new(&[1, 2, 3]);
        r.skip(1).unwrap();
        let err = r.u32_le().unwrap_err();
        assert_eq!(
            err,
            ParseError::UnexpectedEnd {
                offset: 1,
                needed: 4,
                available: 2
            }
        );
        assert_eq!(r.position(), 1);
    }

    #[test]
    fn huge_take_does_not_overflow() {
        let mut r = ByteReader::new(&[0; 8]);
        r.skip(4).unwrap();
        assert!(r.take(usize::MAX).is_err());
        assert_eq!(r.position(), 4);
    }

    #[test]
    fn seek_allows_end_but_not_beyond() {
        let mut r = ByteReader::new(&[0; 4]);
        r.seek(4).unwrap();
        assert!(r.at_end());
        assert!(r.seek(5).is_err());
        assert!(r.seek(u64::MAX).is_err());
    }

    #[test]
    fn sub_reader_checks_offset_and_length() {
        let data = [10, 20, 30, 40, 50];
        let r = ByteReader::new(&data);
        let mut sub = r.sub_reader(1, 3).unwrap();
        assert_eq!(sub.take(3).unwrap(), &[20, 30, 40]);
        assert!(sub.at_end());
        assert_eq!(r.slice_at(5, 0).unwrap(), &[] as &[u8]);
        assert_eq!(
            r.sub_reader(3, 3).unwrap_err(),
            ParseError::OutOfRange {
                offset: 3,
                len: 3,
                input_len: 5
            }
        );
        assert!(r.sub_reader(u64::MAX, 2).is_err());
        assert!(r.sub_reader(1, u64::MAX).is_err());
    }

    #[test]
    fn every_read_on_every_prefix_is_safe() {
        // Each read on every truncated input either succeeds or returns an
        // error; none may panic or move the position past the end.
        let data: Vec<u8> = (0u8..=31).collect();
        for len in 0..=data.len() {
            for start in 0..=len {
                let mut r = ByteReader::new(&data[..len]);
                r.seek(start as u64).unwrap();
                let _ = r.clone().u8();
                let _ = r.clone().u16_le();
                let _ = r.clone().u32_le();
                let _ = r.clone().f32_le();
                let _ = r.clone().take(7);
                let _ = r.sub_reader(start as u64, 3);
                assert!(r.position() <= r.len());
            }
        }
    }

    #[test]
    fn errors_read_well() {
        let err = ParseError::UnexpectedEnd {
            offset: 8,
            needed: 4,
            available: 1,
        };
        assert_eq!(
            err.to_string(),
            "input ends early at byte 8: needed 4 bytes, 1 left"
        );
    }
}
