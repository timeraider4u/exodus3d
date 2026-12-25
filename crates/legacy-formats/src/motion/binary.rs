//! Motions, string lists, event lists and paths in binary form (spec 5.5,
//! 5.7, 5.9, 5.10), as stored in the "Motions" folder of an actor.

use crate::error::invalid;
use crate::image::decode_windows_1252;
use crate::{ByteReader, ParseResult};

use super::{
    BLOCK_VERSION, Event, KeyList, Motion, Path, RotationInterpolation, TranslationInterpolation,
    hinge,
};

/// The longest string in a string list (spec 5.7).
const MAX_STRING: usize = 254;

/// Reads a motion in binary form (spec 5.5). The motion must fill `data`.
pub fn parse_binary_motion(data: &[u8]) -> ParseResult<Motion> {
    let mut r = ByteReader::new(data);
    signature(&mut r, *b"MTNB")?;
    version(&mut r, BLOCK_VERSION)?;
    let at = r.position();
    let packed = r.u32_le()?;
    let name_length = usize::try_from(packed & 0xFFFF).unwrap_or(usize::MAX);
    let maintain_names = packed & (1 << 16) != 0;
    let node_type = packed >> 24;
    let name = match name_length {
        0 => String::new(),
        n => zero_terminated(&mut r, n, "motion name")?,
    };
    let mut motion = Motion {
        name,
        maintain_names,
        name_checksum: 0,
        bone_names: None,
        events: Vec::new(),
        paths: Vec::new(),
    };
    match node_type {
        // Spec 5.5: an empty motion stores nothing after its name.
        0 => return finished(&r, motion),
        2 => {}
        1 => return Err(invalid(at, "blended motions cannot be stored in a file")),
        other => return Err(invalid(at, format!("motion node type {other}"))),
    }
    let path_count = count(&mut r, 4, "paths")?;
    motion.name_checksum = r.i32_le()?;
    let flags_at = r.position();
    let flags = r.u32_le()?;
    if flags & !3 != 0 {
        return Err(invalid(flags_at, format!("motion flags 0x{flags:X}")));
    }
    if flags & 1 != 0 {
        motion.events = read_events(&mut r)?;
    }
    if flags & 2 != 0 {
        let names = read_string_list(&mut r)?;
        if names.len() != path_count {
            return Err(invalid(
                flags_at,
                format!("{} bone names for {path_count} paths", names.len()),
            ));
        }
        motion.bone_names = Some(names);
    }
    for _ in 0..path_count {
        motion.paths.push(read_path(&mut r)?);
    }
    finished(&r, motion)
}

fn finished(r: &ByteReader<'_>, motion: Motion) -> ParseResult<Motion> {
    if !r.at_end() {
        return Err(invalid(
            r.position(),
            format!("{} bytes after the motion", r.remaining()),
        ));
    }
    Ok(motion)
}

/// Spec 5.7, binary form: "SBKB", count, block size, offsets, strings.
pub(crate) fn read_string_list(r: &mut ByteReader<'_>) -> ParseResult<Vec<String>> {
    signature(r, *b"SBKB")?;
    let at = r.position();
    let k = count(r, 4, "strings")?;
    let size = r.u32_le()?;
    let block = r.take(usize::try_from(size).unwrap_or(usize::MAX))?;
    let mut offsets = ByteReader::new(block);
    let mut strings = Vec::with_capacity(k);
    for i in 0..k {
        let offset = offsets.u32_le()?;
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let text = block
            .get(start..)
            .and_then(|rest| rest.split(|&b| b == 0).next().filter(|_| rest.contains(&0)))
            .ok_or_else(|| invalid(at, format!("string {i} lies outside its block")))?;
        if text.len() > MAX_STRING {
            return Err(invalid(
                at,
                format!("string {i} is longer than {MAX_STRING}"),
            ));
        }
        strings.push(decode_windows_1252(text));
    }
    Ok(strings)
}

/// Spec 5.9, binary form.
fn read_events(r: &mut ByteReader<'_>) -> ParseResult<Vec<Event>> {
    signature(r, *b"TKEB")?;
    version(r, BLOCK_VERSION)?;
    let size = r.u32_le()?;
    let text = r.take(usize::try_from(size).unwrap_or(usize::MAX))?;
    let at = r.position();
    let n = count(r, 8, "events")?;
    let record = r.i32_le()?;
    if record != 8 {
        return Err(invalid(
            at,
            format!("event record size {record}, expected 8"),
        ));
    }
    let mut events = Vec::with_capacity(n);
    for i in 0..n {
        let time = finite(r)?;
        let offset = usize::try_from(r.u32_le()?).unwrap_or(usize::MAX);
        let words = text
            .get(offset..)
            .and_then(|rest| rest.split(|&b| b == 0).next())
            .ok_or_else(|| invalid(at, format!("event {i} text lies outside the text")))?;
        if events.last().is_some_and(|e: &Event| time < e.time) {
            return Err(invalid(at, "event times go backwards"));
        }
        events.push(Event {
            time,
            text: decode_windows_1252(words),
        });
    }
    Ok(events)
}

/// Spec 5.10, binary path: translation keys first, then rotation keys.
fn read_path(r: &mut ByteReader<'_>) -> ParseResult<Path> {
    let at = r.position();
    let header = r.u32_le()?;
    if header >> 16 != 0x1001 {
        return Err(invalid(at, format!("path header 0x{header:08X}")));
    }
    let mut path = Path::default();
    if header & 2 != 0 {
        let keys = read_key_block(r, 3)?;
        let interpolation = TranslationInterpolation::from_code(keys.code)
            .ok_or_else(|| invalid(at, format!("translation interpolation {}", keys.code)))?;
        path.translation = Some(KeyList {
            interpolation,
            looped: keys.looped,
            times: keys.times,
            values: keys
                .values
                .into_iter()
                .map(|[x, y, z, _]| [x, y, z])
                .collect(),
        });
    }
    if header & 1 != 0 {
        let keys = read_key_block(r, 4)?;
        let interpolation = RotationInterpolation::from_code(keys.code)
            .ok_or_else(|| invalid(at, format!("rotation interpolation {}", keys.code)))?;
        path.rotation = Some(KeyList {
            interpolation,
            looped: keys.looped,
            times: keys.times,
            values: keys.values,
        });
    }
    Ok(path)
}

struct Keys {
    code: u32,
    looped: bool,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

/// Spec 5.10, binary key block, with values of `width` numbers each
/// (3 for translation, 4 for rotation).
fn read_key_block(r: &mut ByteReader<'_>, width: usize) -> ParseResult<Keys> {
    let at = r.position();
    let size = r.i32_le()?;
    let size = usize::try_from(size).map_err(|_| invalid(at, format!("key block size {size}")))?;
    let mut b = ByteReader::new(r.take(size)?);
    let packed = b.u32_le()?;
    let code = (packed >> 16) & 0xFF;
    let storage = (packed >> 8) & 0xFF;
    let looped = packed & 1 != 0;
    let k = count(&mut b, 4, "keys")?;
    let even_times = storage & 2 != 0;
    let hinge_axis = width == 4 && storage & 1 != 0;

    let mut times = Vec::with_capacity(k);
    if even_times {
        let (first, step) = (finite(&mut b)?, finite(&mut b)?);
        let mut index = 0f32;
        for _ in 0..k {
            times.push(first + index * step);
            index += 1.0;
        }
    } else {
        for _ in 0..k {
            times.push(finite(&mut b)?);
        }
    }
    let mut values = Vec::with_capacity(k);
    if hinge_axis {
        let axis = [finite(&mut b)?, finite(&mut b)?, finite(&mut b)?];
        for _ in 0..k {
            values.push(hinge(axis, finite(&mut b)?));
        }
    } else {
        for _ in 0..k {
            let mut key = [0f32; 4];
            for slot in key.iter_mut().take(width) {
                *slot = finite(&mut b)?;
            }
            values.push(key);
        }
    }
    if !b.at_end() {
        return Err(invalid(
            at,
            format!(
                "key block size {size}, but the keys end {} bytes earlier",
                b.remaining()
            ),
        ));
    }
    if times.windows(2).any(|w| matches!(w, [a, t] if t < a)) {
        return Err(invalid(at, "key times go backwards"));
    }
    Ok(Keys {
        code,
        looped,
        times,
        values,
    })
}

/// A count of items of at least `item` bytes each, checked against the
/// bytes left so that no huge list is reserved.
fn count(r: &mut ByteReader<'_>, item: usize, what: &str) -> ParseResult<usize> {
    let at = r.position();
    let value = r.i32_le()?;
    let n = usize::try_from(value).map_err(|_| invalid(at, format!("{what}: count {value}")))?;
    if n > r.remaining().checked_div(item).unwrap_or(0) {
        return Err(invalid(
            at,
            format!("{n} {what} cannot fit in {} bytes", r.remaining()),
        ));
    }
    Ok(n)
}

fn signature(r: &mut ByteReader<'_>, expected: [u8; 4]) -> ParseResult<()> {
    let at = r.position();
    let found = r.array::<4>()?;
    if found != expected {
        return Err(invalid(
            at,
            format!(
                "expected {:?}, found {:?}",
                String::from_utf8_lossy(&expected),
                String::from_utf8_lossy(&found)
            ),
        ));
    }
    Ok(())
}

fn version(r: &mut ByteReader<'_>, expected: u32) -> ParseResult<()> {
    let at = r.position();
    match r.u32_le()? {
        v if v == expected => Ok(()),
        v => Err(invalid(
            at,
            format!("version 0x{v:X}, expected 0x{expected:X}"),
        )),
    }
}

fn zero_terminated(r: &mut ByteReader<'_>, length: usize, what: &str) -> ParseResult<String> {
    let at = r.position();
    let bytes = r.take(length)?;
    match bytes.split_last() {
        Some((0, text)) if !text.contains(&0) => Ok(decode_windows_1252(text)),
        _ => Err(invalid(at, format!("{what} is not zero-terminated"))),
    }
}

fn finite(r: &mut ByteReader<'_>) -> ParseResult<f32> {
    let at = r.position();
    let v = r.f32_le()?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(invalid(at, "not a finite number"))
    }
}
