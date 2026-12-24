//! Events, string lists and paths with their key lists (spec 5.7–5.10),
//! text form.

use crate::ParseResult;
use crate::error::invalid;

use super::text::{Lines, expect_signature, first_float, floats, parse_flag, parse_number};
use super::{Event, KeyList, Path, RotationInterpolation, TranslationInterpolation};

/// Spec 5.9, text form.
pub(super) fn read_events(lines: &mut Lines<'_>) -> ParseResult<Vec<Event>> {
    expect_signature(lines, "TKEV", 0xF0)?;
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
    expect_signature(lines, "SBLK", 0xF0)?;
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
    let version = expect_signature(lines, "PATH", 0xF1)?;
    // Version 0.F1 has no code after the present flag (spec 5.10).
    let has_code = version >= 0xF2;
    let mut path = Path::default();

    let (at, rest) = lines.keyword_value("Rotation")?;
    if channel_present(at, &rest, has_code)? {
        let (list, code) = read_keys(lines, 4)?;
        let interpolation = match code {
            0 => RotationInterpolation::Linear,
            1 => RotationInterpolation::Slerp,
            2 => RotationInterpolation::Squad,
            other => return Err(invalid(at, format!("rotation interpolation {other}"))),
        };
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
        let interpolation = match code {
            0 => TranslationInterpolation::Linear,
            1 => TranslationInterpolation::Hermite,
            2 => TranslationInterpolation::HermiteZeroTangents,
            other => return Err(invalid(at, format!("translation interpolation {other}"))),
        };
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
    let hinge = width == 4 && storage & 1 != 0;

    let mut times = Vec::with_capacity(count);
    if even_times {
        let (at, line) = lines.next_line("the first key time and step")?;
        let &[first, step] = floats(at, &line, 2, "key times")?.as_slice() else {
            return Err(invalid(at, "key times need a first time and a step"));
        };
        let mut index = 0f32;
        for _ in 0..count {
            times.push(first + index * step);
            index += 1.0;
        }
    }
    let axis = if hinge {
        let (at, line) = lines.next_line("the hinge axis")?;
        let &[x, y, z] = floats(at, &line, 3, "hinge axis")?.as_slice() else {
            return Err(invalid(at, "the hinge axis needs three numbers"));
        };
        Some([x, y, z])
    } else {
        None
    };
    let per_key = if hinge { 1 } else { width };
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
            // Spec 5.8: rotation by angle θ about a unit axis a is
            // (cos θ/2, a·sin θ/2), stored W, X, Y, Z.
            let angle = value.first().copied().unwrap_or_default();
            let (sin, cos) = (angle / 2.0).sin_cos();
            let [x, y, z] = axis;
            key = [cos, x * sin, y * sin, z * sin];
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
