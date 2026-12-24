//! Entity data (spec 4.17).

use crate::error::invalid;
use crate::image::decode_windows_1252;
use crate::{ByteReader, ParseResult};

use super::Entity;

/// Entity data (spec 4.17).
pub(super) fn parse_entities(bytes: &[u8]) -> ParseResult<Vec<Entity>> {
    let mut r = ByteReader::new(bytes);
    let count = bounded_count(&mut r, "entities")?;
    let mut entities = Vec::new();
    for _ in 0..count {
        let pairs = bounded_count(&mut r, "pairs")?;
        let mut entity = Entity::default();
        for _ in 0..pairs {
            let key = string(&mut r)?;
            let value = string(&mut r)?;
            entity.pairs.push((key, value));
        }
        entities.push(entity);
    }
    if !r.at_end() {
        return Err(invalid(
            r.position(),
            format!("{} bytes after the last entity", r.remaining()),
        ));
    }
    Ok(entities)
}

/// A count of items that need at least 4 bytes each, checked against the
/// bytes left so that no huge list is reserved.
fn bounded_count(r: &mut ByteReader<'_>, what: &str) -> ParseResult<usize> {
    let at = r.position();
    let value = r.i32_le()?;
    let n = usize::try_from(value).map_err(|_| invalid(at, format!("{what}: count {value}")))?;
    if n > r.remaining() / 4 {
        return Err(invalid(
            at,
            format!("{what}: {n} cannot fit in {} bytes", r.remaining()),
        ));
    }
    Ok(n)
}

/// A length-prefixed, zero-terminated string (spec 4.17).
fn string(r: &mut ByteReader<'_>) -> ParseResult<String> {
    let at = r.position();
    let length = r.i32_le()?;
    let length = usize::try_from(length)
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| invalid(at, format!("string length {length}")))?;
    let bytes = r.take(length)?;
    let Some((0, text)) = bytes.split_last() else {
        return Err(invalid(at, "string is not zero-terminated"));
    };
    Ok(decode_windows_1252(text))
}
