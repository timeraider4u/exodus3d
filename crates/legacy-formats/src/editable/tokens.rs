//! Tokens of an editable level (spec 6.1): words and quoted strings
//! separated by spaces, tabs, CR and LF.

use std::str::FromStr;

use crate::ParseResult;
use crate::error::invalid;
use crate::image::decode_windows_1252;

/// One token and where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) at: usize,
    pub(super) text: String,
    pub(super) quoted: bool,
}

/// The tokens of a whole file, read one by one.
pub(super) struct Tokens<'a> {
    data: &'a [u8],
    position: usize,
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

impl<'a> Tokens<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// Where the next byte is read.
    pub(super) fn position(&self) -> usize {
        self.position
    }

    /// The bytes not read yet.
    pub(super) fn rest(&self) -> &'a [u8] {
        self.data.get(self.position..).unwrap_or_default()
    }

    /// Moves on by `count` bytes, which the caller read by other means
    /// (an embedded motion, spec 6.8).
    pub(super) fn advance(&mut self, count: usize) {
        self.position = self.position.saturating_add(count).min(self.data.len());
    }

    fn skip_space(&mut self) {
        while self.data.get(self.position).is_some_and(|&b| is_space(b)) {
            self.position = self.position.saturating_add(1);
        }
    }

    /// Whether only spaces are left.
    pub(super) fn at_end(&mut self) -> bool {
        self.skip_space();
        self.position >= self.data.len()
    }

    /// The next token, or an error naming `what` was expected.
    pub(super) fn next(&mut self, what: &str) -> ParseResult<Token> {
        self.skip_space();
        let at = self.position;
        let Some(&first) = self.data.get(at) else {
            return Err(invalid(at, format!("the file ends before {what}")));
        };
        if first == b'"' {
            // Spec 6.1: a backslash makes the next character literal.
            let mut text = Vec::new();
            let mut i = at.saturating_add(1);
            loop {
                match self.data.get(i) {
                    None => return Err(invalid(at, "a quoted string is not closed")),
                    Some(b'"') => break,
                    Some(b'\\') => {
                        let next = self
                            .data
                            .get(i.saturating_add(1))
                            .ok_or_else(|| invalid(at, "a quoted string is not closed"))?;
                        text.push(*next);
                        i = i.saturating_add(2);
                    }
                    Some(&b) => {
                        text.push(b);
                        i = i.saturating_add(1);
                    }
                }
            }
            self.position = i.saturating_add(1);
            return Ok(Token {
                at,
                text: decode_windows_1252(&text),
                quoted: true,
            });
        }
        let mut end = at;
        while let Some(&b) = self.data.get(end) {
            if is_space(b) {
                break;
            }
            if b < 32 {
                return Err(invalid(
                    end,
                    format!("control character {b} outside a string"),
                ));
            }
            end = end.saturating_add(1);
        }
        self.position = end;
        let bytes = self.data.get(at..end).unwrap_or_default();
        Ok(Token {
            at,
            text: decode_windows_1252(bytes),
            quoted: false,
        })
    }

    /// The next token without reading it.
    pub(super) fn peek(&mut self) -> Option<Token> {
        let saved = self.position;
        let token = self.next("").ok();
        self.position = saved;
        token
    }

    /// Whether the next token is the word `keyword`.
    pub(super) fn peek_is(&mut self, keyword: &str) -> bool {
        self.peek().is_some_and(|t| !t.quoted && t.text == keyword)
    }

    /// The word `keyword`; keywords are case-sensitive (spec 6.1).
    pub(super) fn keyword(&mut self, keyword: &str) -> ParseResult<usize> {
        let t = self.next(keyword)?;
        if t.quoted || t.text != keyword {
            return Err(invalid(
                t.at,
                format!("expected {keyword}, found {:?}", t.text),
            ));
        }
        Ok(t.at)
    }

    /// A number of type `T`.
    pub(super) fn number<T: FromStr>(&mut self, what: &str) -> ParseResult<T> {
        let t = self.next(what)?;
        if t.quoted {
            return Err(invalid(
                t.at,
                format!("{what}: expected a number, found a string"),
            ));
        }
        t.text
            .parse()
            .map_err(|_| invalid(t.at, format!("{what}: {:?} is not a number", t.text)))
    }

    /// A finite decimal number.
    pub(super) fn float(&mut self, what: &str) -> ParseResult<f32> {
        let at = self.position;
        let v: f32 = self.number(what)?;
        if v.is_finite() {
            Ok(v)
        } else {
            Err(invalid(at, format!("{what}: not a finite number")))
        }
    }

    /// Three finite numbers.
    pub(super) fn vec3(&mut self, what: &str) -> ParseResult<[f32; 3]> {
        Ok([self.float(what)?, self.float(what)?, self.float(what)?])
    }

    /// A quoted string.
    pub(super) fn quoted(&mut self, what: &str) -> ParseResult<String> {
        let t = self.next(what)?;
        if !t.quoted {
            return Err(invalid(t.at, format!("{what}: expected a quoted string")));
        }
        Ok(t.text)
    }

    /// `keyword` followed by a number.
    pub(super) fn keyword_number<T: FromStr>(&mut self, keyword: &str) -> ParseResult<T> {
        self.keyword(keyword)?;
        self.number(keyword)
    }

    /// `keyword` followed by a finite decimal number.
    pub(super) fn keyword_float(&mut self, keyword: &str) -> ParseResult<f32> {
        self.keyword(keyword)?;
        self.float(keyword)
    }

    /// `keyword` followed by a quoted string.
    pub(super) fn keyword_quoted(&mut self, keyword: &str) -> ParseResult<String> {
        self.keyword(keyword)?;
        self.quoted(keyword)
    }

    /// `keyword` followed by a count of items of at least `item` bytes each;
    /// a count the rest of the file cannot hold is refused before any
    /// memory is reserved for it.
    pub(super) fn keyword_count(&mut self, keyword: &str, item: usize) -> ParseResult<usize> {
        let at = self.keyword(keyword)?;
        let n: usize = self.number(keyword)?;
        let left = self.data.len().saturating_sub(self.position);
        if n > left.checked_div(item).unwrap_or(0) {
            return Err(invalid(
                at,
                format!("{n} {keyword} cannot fit in {left} bytes"),
            ));
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_strings_and_escapes() {
        let mut t = Tokens::new(b"  Brush \"a\\\"b\\\\c\" -12\r\n\t1.5 \"\"");
        assert!(t.peek_is("Brush"));
        assert_eq!(t.keyword("Brush").unwrap(), 2);
        assert_eq!(t.quoted("name").unwrap(), "a\"b\\c");
        assert_eq!(t.number::<i32>("n").unwrap(), -12);
        assert_eq!(t.float("f").unwrap(), 1.5);
        assert_eq!(t.quoted("empty").unwrap(), "");
        assert!(t.at_end());
        assert!(
            t.next("more")
                .unwrap_err()
                .to_string()
                .contains("ends before more")
        );
    }

    #[test]
    fn bad_tokens_are_errors() {
        let error = |data: &[u8]| Tokens::new(data).next("x").unwrap_err().to_string();
        assert!(error(b"\"open").contains("not closed"));
        assert!(error(b"\"open\\").contains("not closed"));
        assert!(error(b"a\x01b").contains("control character 1"));
        let mut t = Tokens::new(b"Other 1 nan \"s\" w");
        assert!(
            t.keyword("Brush")
                .unwrap_err()
                .to_string()
                .contains("expected Brush")
        );
        assert!(t.float("f").is_ok());
        assert!(
            t.float("f")
                .unwrap_err()
                .to_string()
                .contains("not a finite")
        );
        assert!(
            t.number::<i32>("n")
                .unwrap_err()
                .to_string()
                .contains("found a string")
        );
        assert!(
            t.quoted("q")
                .unwrap_err()
                .to_string()
                .contains("expected a quoted")
        );
        let mut t = Tokens::new(b"Count 99 x");
        assert!(
            t.keyword_count("Count", 1)
                .unwrap_err()
                .to_string()
                .contains("cannot fit")
        );
    }
}
