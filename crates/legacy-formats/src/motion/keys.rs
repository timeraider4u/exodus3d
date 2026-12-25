//! Events, string lists and paths with their key lists (spec 5.7–5.10),
//! text form.

use crate::ParseResult;
use crate::error::invalid;

use super::text::{Lines, expect_signature, first_float, floats, parse_flag, parse_number};
use super::{
    BLOCK_VERSION, Event, KeyList, PATH_VERSION, PATH_VERSION_WITH_CODE, Path,
    RotationInterpolation, TranslationInterpolation, hinge,
};

/// Spec 5.9, text form.
pub(super) fn read_events(lines: &mut Lines<'_>) -> ParseResult<Vec<Event>> {
    expect_signature(lines, "TKEV", BLOCK_VERSION)?;
    let _data_size = lines.keyword_count("DataSize")?;
    let count = lines.keyword_count("TimeKeys")?;
    let mut events = Vec::new();
    for _ in 0..count {
        let (at, line) = lines.next_line("an event time")?;
        let time = first_float(at, &line, "event time")?;
        let (_, text) = lines.next_line("an event text")?;
        events.push(Event { time, text });
    }
    Ok(events)
}

/// Spec 5.7, text form.
pub(super) fn read_strings(lines: &mut Lines<'_>) -> ParseResult<Vec<String>> {
    expect_signature(lines, "SBLK", BLOCK_VERSION)?;
    let count = lines.keyword_count("Strings")?;
    let mut strings = Vec::new();
    for _ in 0..count {
        let (_, line) = lines.next_line("a string")?;
        strings.push(line);
    }
    Ok(strings)
}

/// Spec 5.10, text path.
pub(super) fn read_path(lines: &mut Lines<'_>) -> ParseResult<Path> {
    let version = expect_signature(lines, "PATH", PATH_VERSION)?;
    // Version 0.F1 has no code after the present flag (spec 5.10).
    let has_code = version >= PATH_VERSION_WITH_CODE;
    let mut path = Path::default();

    let (at, rest) = lines.keyword_value("Rotation")?;
    if channel_present(at, &rest, has_code)? {
        let (list, code) = read_keys(lines, 4)?;
        let interpolation = RotationInterpolation::from_code(code)
            .ok_or_else(|| invalid(at, format!("rotation interpolation {code}")))?;
        let values = list.values;
        path.rotation = Some(KeyList {
            interpolation,
            looped: list.looped,
            times: list.times,
            values,
        });
    }
    let (at, rest) = lines.keyword_value("Translation")?;
    if channel_present(at, &rest, has_code)? {
        let (list, code) = read_keys(lines, 3)?;
        let interpolation = TranslationInterpolation::from_code(code)
            .ok_or_else(|| invalid(at, format!("translation interpolation {code}")))?;
        let values = list
            .values
            .into_iter()
            .map(|[x, y, z, _]| [x, y, z])
            .collect();
        path.translation = Some(KeyList {
            interpolation,
            looped: list.looped,
            times: list.times,
            values,
        });
    }
    Ok(path)
}

pub(super) fn channel_present(at: usize, rest: &str, has_code: bool) -> ParseResult<bool> {
    let mut words = rest.split_whitespace();
    let present = words
        .next()
        .ok_or_else(|| invalid(at, "channel line without a flag"))?;
    if has_code && words.next().is_none() {
        return Err(invalid(at, "channel line without an interpolation code"));
    }
    parse_flag(at, present, "channel flag")
}

/// Keys read from text, with values of `width` numbers each.
pub(super) struct RawKeys {
    looped: bool,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

/// Spec 5.10: `count` key times from a first time and a step.
fn evenly_spaced_times(lines: &mut Lines<'_>, count: usize) -> ParseResult<Vec<f32>> {
    let (at, line) = lines.next_line("the first key time and step")?;
    let &[first, step] = floats(at, &line, 2, "key times")?.as_slice() else {
        return Err(invalid(at, "key times need a first time and a step"));
    };
    let mut times = Vec::with_capacity(count);
    let mut index = 0f32;
    for _ in 0..count {
        times.push(first + index * step);
        index += 1.0;
    }
    Ok(times)
}

/// Spec 5.8: the axis line of a hinge rotation.
fn hinge_axis(lines: &mut Lines<'_>) -> ParseResult<[f32; 3]> {
    let (at, line) = lines.next_line("the hinge axis")?;
    let &[x, y, z] = floats(at, &line, 3, "hinge axis")?.as_slice() else {
        return Err(invalid(at, "the hinge axis needs three numbers"));
    };
    Ok([x, y, z])
}

/// Spec 5.10, text key list. Hinge rotations are turned into quaternions
/// (spec 5.8). Returns the keys and the key list's interpolation code.
pub(super) fn read_keys(lines: &mut Lines<'_>, width: usize) -> ParseResult<(RawKeys, u32)> {
    let (at, rest) = lines.keyword_value("Keys")?;
    let numbers = rest
        .split_whitespace()
        .map(|w| parse_number::<u32>(at, w, "Keys"))
        .collect::<ParseResult<Vec<u32>>>()?;
    let &[count, code, storage, looped] = numbers.as_slice() else {
        return Err(invalid(
            at,
            "Keys needs a count, a code, storage options and a loop flag",
        ));
    };
    let count = usize::try_from(count).map_err(|_| invalid(at, "too many keys"))?;
    lines.check_count(at, count, "keys")?;
    let looped = match looped {
        0 => false,
        1 => true,
        other => return Err(invalid(at, format!("loop flag {other}"))),
    };
    let even_times = storage & 2 != 0;
    let is_hinge = width == 4 && storage & 1 != 0;

    let mut times = if even_times {
        evenly_spaced_times(lines, count)?
    } else {
        Vec::with_capacity(count)
    };
    let axis = if is_hinge {
        Some(hinge_axis(lines)?)
    } else {
        None
    };
    let per_key = if is_hinge { 1 } else { width };
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let (at, line) = lines.next_line("a key")?;
        let wanted = if even_times {
            per_key
        } else {
            per_key.saturating_add(1)
        };
        let numbers = floats(at, &line, wanted, "key")?;
        let (time, value) = if even_times {
            (None, numbers.as_slice())
        } else {
            (
                numbers.first().copied(),
                numbers.get(1..).unwrap_or_default(),
            )
        };
        if let Some(time) = time {
            times.push(time);
        }
        let mut key = [0f32; 4];
        if let Some(axis) = axis {
            key = hinge(axis, value.first().copied().unwrap_or_default());
        } else {
            for (slot, v) in key.iter_mut().zip(value) {
                *slot = *v;
            }
        }
        values.push(key);
    }
    if times.windows(2).any(|w| matches!(w, [a, b] if b < a)) {
        return Err(invalid(at, "key times go backwards"));
    }
    Ok((
        RawKeys {
            looped,
            times,
            values,
        },
        code,
    ))
}
