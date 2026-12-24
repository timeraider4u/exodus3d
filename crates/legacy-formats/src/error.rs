use std::fmt;

/// The result of a parsing step.
pub type ParseResult<T> = Result<T, ParseError>;

/// Why an input could not be parsed.
///
/// Offsets are byte positions in the input being read, so that a report can
/// point at the place in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The input ended before a value could be read.
    UnexpectedEnd {
        /// Where the read started.
        offset: usize,
        /// How many bytes the read needed.
        needed: usize,
        /// How many bytes were left.
        available: usize,
    },
    /// An offset or a length from the file points outside the input.
    OutOfRange {
        /// The offset that was asked for.
        offset: u64,
        /// The length that was asked for.
        len: u64,
        /// The length of the input.
        input_len: usize,
    },
    /// A value was read but is not allowed at this place.
    Invalid {
        /// Where the value starts.
        offset: usize,
        /// What is wrong, for the report.
        reason: String,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd {
                offset,
                needed,
                available,
            } => write!(
                f,
                "input ends early at byte {offset}: needed {needed} bytes, {available} left"
            ),
            Self::OutOfRange {
                offset,
                len,
                input_len,
            } => write!(
                f,
                "range of {len} bytes at offset {offset} lies outside the input of {input_len} bytes"
            ),
            Self::Invalid { offset, reason } => {
                write!(f, "invalid data at byte {offset}: {reason}")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// A [`ParseError::Invalid`] at `offset`.
pub(crate) fn invalid(offset: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Invalid {
        offset,
        reason: reason.into(),
    }
}
