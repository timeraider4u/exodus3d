//! A decoder for `.wav` files: RIFF WAVE with uncompressed samples.
//!
//! WAVE is a public standard format (Microsoft and IBM's RIFF specification),
//! not a Genesis3D format. The file is a `RIFF` header naming the form
//! `WAVE`, then chunks: a four-letter id, a little-endian 32-bit size, the
//! data, and a pad byte when the size is odd. The `fmt ` chunk gives the
//! sample format and the `data` chunk holds the interleaved samples; other
//! chunks are skipped.
//!
//! Every sample file of the old game is PCM, 8- or 16-bit, mono or stereo,
//! at 11 025 or 22 050 Hz (`docs/FORMAT_NOTES.md` FN-008). This decoder also
//! reads 24- and 32-bit PCM and 32-bit floats, and the extensible header that
//! wraps them. Files are untrusted input: every size is checked, and a bad
//! file gives a [`WavError`], never a panic.

use std::fmt;

/// Format code of integer PCM samples.
const FORMAT_PCM: u16 = 1;
/// Format code of IEEE floating-point samples.
const FORMAT_FLOAT: u16 = 3;
/// Format code of the extensible header, whose sub-format names the real one.
const FORMAT_EXTENSIBLE: u16 = 0xFFFE;
/// The highest sample rate accepted, well above any real recording.
const MAX_SAMPLE_RATE: u32 = 768_000;

/// Decoded samples: one `[left, right]` pair per frame, in −1 … +1.
/// A mono file gives the same value on both sides.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Decoded {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) frames: Vec<[f32; 2]>,
}

/// Why a `.wav` file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavError {
    /// The file does not start with a RIFF WAVE header.
    NotWav,
    /// A chunk header or the format chunk is cut short.
    Truncated,
    /// There is no `fmt ` chunk before the `data` chunk.
    MissingFormat,
    /// There is no `data` chunk.
    MissingData,
    /// The format chunk holds values that do not fit together.
    BadFormat(&'static str),
    /// A valid file in a sample format this decoder does not read.
    Unsupported {
        /// The format code (1 = PCM, 3 = float, others are compressed).
        format: u16,
        /// Bits per sample.
        bits: u16,
        /// Number of channels.
        channels: u16,
    },
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWav => f.write_str("not a RIFF WAVE file"),
            Self::Truncated => f.write_str("the file is cut short"),
            Self::MissingFormat => f.write_str("no format chunk before the sample data"),
            Self::MissingData => f.write_str("no sample data chunk"),
            Self::BadFormat(why) => write!(f, "bad format chunk: {why}"),
            Self::Unsupported {
                format,
                bits,
                channels,
            } => write!(
                f,
                "unsupported sample format {format} with {bits} bits and {channels} channels \
                 (only uncompressed mono or stereo is read)"
            ),
        }
    }
}

impl std::error::Error for WavError {}

/// The parts of a `fmt ` chunk the decoder uses.
#[derive(Debug, Clone, Copy)]
struct Format {
    code: u16,
    channels: u16,
    sample_rate: u32,
    block_align: u16,
    bits: u16,
}

/// Decodes a whole `.wav` file.
pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, WavError> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(WavError::NotWav);
    }
    // The RIFF size is often wrong in files written by old tools, so the
    // chunks are walked to the end of the bytes actually present.
    let mut rest = bytes.get(12..).unwrap_or_default();
    let mut format = None;
    while !rest.is_empty() {
        let (id, size) = match (rest.get(0..4), rest.get(4..8)) {
            (Some(id), Some(size)) => (id, u32_at(size)),
            _ => return Err(WavError::Truncated),
        };
        let body = rest.get(8..).unwrap_or_default();
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        if id == b"data" {
            let format = format.ok_or(WavError::MissingFormat)?;
            // A data chunk that claims more than the file holds keeps the
            // whole frames that are there.
            let data = body.get(..size).unwrap_or(body);
            return Ok(samples(format, data));
        }
        let chunk = body.get(..size).ok_or(WavError::Truncated)?;
        if id == b"fmt " {
            format = Some(parse_format(chunk)?);
        }
        let padded = size.saturating_add(size & 1);
        rest = body.get(padded..).unwrap_or_default();
    }
    Err(WavError::MissingData)
}

fn u16_at(bytes: &[u8]) -> u16 {
    match bytes {
        [a, b, ..] => u16::from_le_bytes([*a, *b]),
        _ => 0,
    }
}

fn u32_at(bytes: &[u8]) -> u32 {
    match bytes {
        [a, b, c, d, ..] => u32::from_le_bytes([*a, *b, *c, *d]),
        _ => 0,
    }
}

fn field(chunk: &[u8], at: usize, len: usize) -> Result<&[u8], WavError> {
    chunk.get(at..at + len).ok_or(WavError::Truncated)
}

fn parse_format(chunk: &[u8]) -> Result<Format, WavError> {
    let mut code = u16_at(field(chunk, 0, 2)?);
    let channels = u16_at(field(chunk, 2, 2)?);
    let sample_rate = u32_at(field(chunk, 4, 4)?);
    let block_align = u16_at(field(chunk, 12, 2)?);
    let bits = u16_at(field(chunk, 14, 2)?);
    if code == FORMAT_EXTENSIBLE {
        // cbSize, valid bits and channel mask come first; the sub-format
        // GUID starts with the real format code.
        code = u16_at(field(chunk, 24, 2)?);
    }
    let format = Format {
        code,
        channels,
        sample_rate,
        block_align,
        bits,
    };
    let supported = matches!(
        (code, bits),
        (FORMAT_PCM, 8 | 16 | 24 | 32) | (FORMAT_FLOAT, 32)
    ) && matches!(channels, 1 | 2);
    if !supported {
        return Err(WavError::Unsupported {
            format: code,
            bits,
            channels,
        });
    }
    if sample_rate == 0 || sample_rate > MAX_SAMPLE_RATE {
        return Err(WavError::BadFormat("sample rate out of range"));
    }
    if u32::from(block_align) != u32::from(channels) * u32::from(bits / 8) {
        return Err(WavError::BadFormat(
            "block size does not match channels and bits",
        ));
    }
    Ok(format)
}

/// Turns interleaved samples into frames. A trailing partial frame is dropped.
fn samples(format: Format, data: &[u8]) -> Decoded {
    let width = usize::from(format.bits / 8);
    let read = |s: &[u8]| -> f32 {
        match (format.code, s) {
            (FORMAT_FLOAT, [a, b, c, d]) => f32::from_le_bytes([*a, *b, *c, *d]).clamp(-1.0, 1.0),
            // 8-bit PCM is unsigned, centred on 128; wider PCM is signed.
            (_, [a]) => (f32::from(*a) - 128.0) / 128.0,
            (_, [a, b]) => f32::from(i16::from_le_bytes([*a, *b])) / 32_768.0,
            (_, [a, b, c]) => i32::from_le_bytes([0, *a, *b, *c]) as f32 / 2_147_483_648.0,
            (_, [a, b, c, d]) => i32::from_le_bytes([*a, *b, *c, *d]) as f32 / 2_147_483_648.0,
            _ => 0.0,
        }
    };
    let frames = data
        .chunks_exact(usize::from(format.block_align))
        .map(|frame| {
            let left = read(frame.get(..width).unwrap_or_default());
            let right = match frame.get(width..) {
                Some(s) if !s.is_empty() => read(s),
                _ => left,
            };
            [sanitize(left), sanitize(right)]
        })
        .collect();
    Decoded {
        sample_rate: format.sample_rate,
        channels: format.channels,
        frames,
    }
}

/// Float files may hold NaN or infinities; they become silence.
fn sanitize(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
#[path = "wav_tests.rs"]
mod tests;
