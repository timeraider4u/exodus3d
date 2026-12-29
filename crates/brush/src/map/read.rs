//! Reading `.map` text in the Valve 220 form. Files come from users and
//! other editors, so every token is checked and errors name the line.

use std::fmt;
use std::iter::Peekable;
use std::str::CharIndices;

use super::{MapBrush, MapEntity, MapFace, MapFile};
use crate::geometry::V3;

/// The largest `.map` text read, in bytes: well above the converted sample
/// levels (about 1.1 MB each).
pub const MAX_MAP_BYTES: usize = 64 << 20;

/// The comment `write` puts before the first entity, without its `//`.
const FIRST_ENTITY_COMMENT: &str = "entity 0";

/// Why a `.map` could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapError {
    /// The line the problem is on, counted from 1.
    pub line: usize,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for MapError {}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Open,
    Close,
    OpenParen,
    CloseParen,
    OpenBracket,
    CloseBracket,
    Quoted(String),
    Word(String),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str("`{`"),
            Self::Close => f.write_str("`}`"),
            Self::OpenParen => f.write_str("`(`"),
            Self::CloseParen => f.write_str("`)`"),
            Self::OpenBracket => f.write_str("`[`"),
            Self::CloseBracket => f.write_str("`]`"),
            Self::Quoted(s) => write!(f, "\"{s}\""),
            Self::Word(s) => write!(f, "`{s}`"),
        }
    }
}

struct Lexer<'a> {
    text: &'a str,
    chars: Peekable<CharIndices<'a>>,
    line: usize,
    /// Comment lines seen before the first token.
    header: Vec<String>,
    seen_token: bool,
    peeked: Option<(Token, usize)>,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            chars: text.char_indices().peekable(),
            line: 1,
            header: Vec::new(),
            seen_token: false,
            peeked: None,
        }
    }

    fn error(&self, line: usize, message: impl Into<String>) -> MapError {
        MapError {
            line,
            message: message.into(),
        }
    }

    /// Skips white space and comments; returns the start of the next token.
    fn skip(&mut self) -> Option<(usize, char)> {
        while let Some(&(i, c)) = self.chars.peek() {
            if c == '\n' {
                self.line = self.line.saturating_add(1);
                self.chars.next();
            } else if c.is_whitespace() {
                self.chars.next();
            } else if self
                .text
                .get(i..)
                .is_some_and(|rest| rest.starts_with("//"))
            {
                let end = self
                    .text
                    .get(i..)
                    .and_then(|r| r.find('\n'))
                    .map_or(self.text.len(), |n| i + n);
                if !self.seen_token {
                    let comment = self.text.get(i + 2..end).unwrap_or_default();
                    self.header.push(comment.trim_end_matches('\r').to_owned());
                }
                while self.chars.peek().is_some_and(|&(j, _)| j < end) {
                    self.chars.next();
                }
            } else {
                return Some((i, c));
            }
        }
        None
    }

    fn quoted(&mut self, start_line: usize) -> Result<String, MapError> {
        let mut out = String::new();
        loop {
            match self.chars.next() {
                None => return Err(self.error(start_line, "a quoted text has no closing quote")),
                Some((_, '"')) => return Ok(out),
                Some((_, '\\')) if self.chars.peek().is_some_and(|&(_, c)| c == '"') => {
                    self.chars.next();
                    out.push('"');
                }
                Some((_, '\n')) => {
                    return Err(
                        self.error(start_line, "a quoted text runs past the end of its line")
                    );
                }
                Some((_, c)) => out.push(c),
            }
        }
    }

    fn next(&mut self) -> Result<Option<(Token, usize)>, MapError> {
        if let Some(t) = self.peeked.take() {
            return Ok(Some(t));
        }
        let Some((_, c)) = self.skip() else {
            return Ok(None);
        };
        self.seen_token = true;
        let line = self.line;
        self.chars.next();
        let token = match c {
            '{' => Token::Open,
            '}' => Token::Close,
            '(' => Token::OpenParen,
            ')' => Token::CloseParen,
            '[' => Token::OpenBracket,
            ']' => Token::CloseBracket,
            '"' => Token::Quoted(self.quoted(line)?),
            _ => {
                let mut word = String::from(c);
                while let Some(&(_, d)) = self.chars.peek() {
                    if d.is_whitespace() || "{}()[]\"".contains(d) {
                        break;
                    }
                    word.push(d);
                    self.chars.next();
                }
                Token::Word(word)
            }
        };
        Ok(Some((token, line)))
    }

    fn peek(&mut self) -> Result<Option<&Token>, MapError> {
        if self.peeked.is_none() {
            self.peeked = self.next()?;
        }
        Ok(self.peeked.as_ref().map(|(t, _)| t))
    }

    /// The next token, which must exist.
    fn take(&mut self, wanted: &str) -> Result<(Token, usize), MapError> {
        match self.next()? {
            Some(t) => Ok(t),
            None => Err(self.error(
                self.line,
                format!("the file ends where {wanted} should follow"),
            )),
        }
    }

    fn expect(&mut self, token: &Token) -> Result<(), MapError> {
        let (got, line) = self.take(&token.to_string())?;
        if &got == token {
            Ok(())
        } else {
            Err(self.error(line, format!("expected {token}, found {got}")))
        }
    }

    fn number(&mut self) -> Result<f64, MapError> {
        match self.take("a number")? {
            (Token::Word(w), line) => match w.parse::<f64>() {
                Ok(v) if v.is_finite() => Ok(v),
                _ => Err(self.error(line, format!("expected a number, found `{w}`"))),
            },
            (other, line) => Err(self.error(line, format!("expected a number, found {other}"))),
        }
    }

    fn numbers<const N: usize>(&mut self) -> Result<[f64; N], MapError> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.number()?;
        }
        Ok(out)
    }
}

fn point(lexer: &mut Lexer<'_>) -> Result<V3, MapError> {
    lexer.expect(&Token::OpenParen)?;
    let p = lexer.numbers::<3>()?;
    lexer.expect(&Token::CloseParen)?;
    Ok(p)
}

/// A texture axis: `[ x y z offset ]`.
fn axis(lexer: &mut Lexer<'_>) -> Result<(V3, f64), MapError> {
    match lexer.take("`[`")? {
        (Token::OpenBracket, _) => {}
        (_, line) => {
            return Err(lexer.error(
                line,
                "the face has no texture axes: only the Valve 220 form of `.map` is read",
            ));
        }
    }
    let [x, y, z, offset] = lexer.numbers::<4>()?;
    lexer.expect(&Token::CloseBracket)?;
    Ok(([x, y, z], offset))
}

fn face(lexer: &mut Lexer<'_>) -> Result<MapFace, MapError> {
    let points = [point(lexer)?, point(lexer)?, point(lexer)?];
    let texture = match lexer.take("a texture name")? {
        (Token::Word(w) | Token::Quoted(w), _) => w,
        (other, line) => {
            return Err(lexer.error(line, format!("expected a texture name, found {other}")));
        }
    };
    let (u, shift_u) = axis(lexer)?;
    let (v, shift_v) = axis(lexer)?;
    let [rotate, scale_u, scale_v] = lexer.numbers::<3>()?;
    Ok(MapFace {
        points,
        texture,
        u,
        v,
        shift: [shift_u, shift_v],
        rotate,
        scale: [scale_u, scale_v],
    })
}

fn brush(lexer: &mut Lexer<'_>) -> Result<MapBrush, MapError> {
    let mut faces = Vec::new();
    loop {
        match lexer.peek()? {
            Some(Token::Close) => {
                lexer.next()?;
                return Ok(MapBrush { faces });
            }
            Some(Token::OpenParen) => faces.push(face(lexer)?),
            Some(Token::Word(w)) => {
                let what = w.clone();
                return Err(lexer.error(
                    lexer.line,
                    format!("`{what}` blocks are not read: only Valve 220 brushes are"),
                ));
            }
            _ => {
                let (got, line) = lexer.take("a face")?;
                return Err(lexer.error(line, format!("expected a face or `}}`, found {got}")));
            }
        }
    }
}

fn entity(lexer: &mut Lexer<'_>) -> Result<MapEntity, MapError> {
    let mut entity = MapEntity::default();
    loop {
        match lexer.take("`}`")? {
            (Token::Close, _) => return Ok(entity),
            (Token::Open, _) => entity.brushes.push(brush(lexer)?),
            (Token::Quoted(key), _) => match lexer.take("a value")? {
                (Token::Quoted(value), _) => entity.pairs.push((key, value)),
                (other, line) => {
                    return Err(lexer.error(
                        line,
                        format!("key \"{key}\" has no quoted value, found {other}"),
                    ));
                }
            },
            (other, line) => {
                return Err(lexer.error(
                    line,
                    format!("expected a key, a brush or `}}`, found {other}"),
                ));
            }
        }
    }
}

impl MapFile {
    /// Reads a `.map` file in the Valve 220 form.
    pub fn read(text: &str) -> Result<Self, MapError> {
        if text.len() > MAX_MAP_BYTES {
            return Err(MapError {
                line: 1,
                message: format!("the file is larger than {MAX_MAP_BYTES} bytes"),
            });
        }
        let mut lexer = Lexer::new(text);
        let mut entities = Vec::new();
        while let Some((token, line)) = lexer.next()? {
            if token != Token::Open {
                return Err(lexer.error(
                    line,
                    format!("expected `{{` to start an entity, found {token}"),
                ));
            }
            entities.push(entity(&mut lexer)?);
        }
        let mut header = lexer.header;
        // The numbered comment of the first entity is written again by
        // `write`; it is not part of the header.
        if header
            .last()
            .is_some_and(|l| l.trim() == FIRST_ENTITY_COMMENT)
        {
            header.pop();
        }
        Ok(Self { header, entities })
    }
}
