//! Lines, keywords and numbers of the text form (spec 5.6).

use crate::ParseResult;
use crate::error::invalid;
use crate::image::decode_windows_1252;

/// Reads "<SIG> <major>.<minor>" with hexadecimal numbers and returns
/// major × 256 + minor, which must be at least `minimum` (spec 5.6).
pub(super) fn expect_signature(
    lines: &mut Lines<'_>,
    signature: &str,
    minimum: u32,
) -> ParseResult<u32> {
    let (at, line) = lines.next_line(signature)?;
    let (word, rest) = split_keyword(&line);
    if word != signature {
        return Err(invalid(at, format!("expected {signature}, found {word:?}")));
    }
    let version = rest
        .trim()
        .split_once('.')
        .and_then(|(major, minor)| {
            let major = u32::from_str_radix(major, 16).ok()?;
            let minor = u32::from_str_radix(minor, 16).ok()?;
            major.checked_mul(256)?.checked_add(minor)
        })
        .ok_or_else(|| {
            invalid(
                at,
                format!("{signature} version {:?} is unreadable", rest.trim()),
            )
        })?;
    if version < minimum {
        return Err(invalid(
            at,
            format!(
                "{signature} version {} is older than supported",
                rest.trim()
            ),
        ));
    }
    Ok(version)
}

pub(super) fn split_keyword(line: &str) -> (&str, &str) {
    let line = line.trim_start();
    match line.find(char::is_whitespace) {
        Some(end) => line.split_at(end),
        None => (line, ""),
    }
}

pub(super) fn parse_flag(at: usize, text: &str, what: &str) -> ParseResult<bool> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(invalid(at, format!("{what} must be 0 or 1, not {other:?}"))),
    }
}

pub(super) fn parse_number<T: std::str::FromStr>(
    at: usize,
    text: &str,
    what: &str,
) -> ParseResult<T> {
    text.trim().parse().map_err(|_| {
        invalid(
            at,
            format!("{what} {:?} is not a valid number", text.trim()),
        )
    })
}

pub(super) fn first_float(at: usize, line: &str, what: &str) -> ParseResult<f32> {
    floats(at, line, 1, what).map(|v| v.first().copied().unwrap_or_default())
}

/// The first `count` numbers of a line; extra words are ignored.
pub(super) fn floats(at: usize, line: &str, count: usize, what: &str) -> ParseResult<Vec<f32>> {
    let values = line
        .split_whitespace()
        .take(count)
        .map(|w| {
            w.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| invalid(at, format!("{what}: {w:?} is not a finite number")))
        })
        .collect::<ParseResult<Vec<f32>>>()?;
    if values.len() < count {
        return Err(invalid(at, format!("{what} needs {count} numbers")));
    }
    Ok(values)
}

/// Lines of text with their byte offsets, ending at LF with an optional CR.
pub(super) struct Lines<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Lines<'a> {
    /// A zero byte ends the text: the chunk may be zero-terminated.
    pub(super) fn new(data: &'a [u8]) -> Self {
        let data = data.split(|&b| b == 0).next().unwrap_or_default();
        Self { data, position: 0 }
    }

    pub(super) fn offset(&self) -> usize {
        self.position
    }

    /// The next line that is not empty.
    pub(super) fn next_line(&mut self, what: &str) -> ParseResult<(usize, String)> {
        loop {
            let rest = self.data.get(self.position..).unwrap_or_default();
            if rest.is_empty() {
                return Err(invalid(
                    self.position,
                    format!("the text ends before {what}"),
                ));
            }
            let length = rest.iter().position(|&b| b == b'\n');
            let line = length.and_then(|n| rest.get(..n)).unwrap_or(rest);
            let start = self.position;
            self.position = start
                .saturating_add(line.len())
                .saturating_add(usize::from(length.is_some()));
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            return Ok((start, decode_windows_1252(line)));
        }
    }

    /// Reads "<keyword> <rest>" and returns the rest.
    pub(super) fn keyword_value(&mut self, keyword: &str) -> ParseResult<(usize, String)> {
        let (at, line) = self.next_line(keyword)?;
        let (word, rest) = split_keyword(&line);
        if !word.eq_ignore_ascii_case(keyword) {
            return Err(invalid(at, format!("expected {keyword}, found {word:?}")));
        }
        Ok((at, rest.trim().to_owned()))
    }

    pub(super) fn keyword_count(&mut self, keyword: &str) -> ParseResult<usize> {
        let (at, rest) = self.keyword_value(keyword)?;
        let count = parse_number::<usize>(at, &rest, keyword)?;
        self.check_count(at, count, keyword)?;
        Ok(count)
    }

    /// Each counted item needs at least one byte, so a count larger than
    /// the rest of the text cannot be right and is refused before any
    /// memory is reserved for it.
    pub(super) fn check_count(&self, at: usize, count: usize, what: &str) -> ParseResult<()> {
        let left = self.data.len().saturating_sub(self.position);
        if count > left {
            return Err(invalid(
                at,
                format!("{count} {what} cannot fit in {left} bytes"),
            ));
        }
        Ok(())
    }
}
