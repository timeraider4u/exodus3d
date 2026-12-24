//! Motions in text form (spec 5.6, 5.7, 5.9, 5.10), as stored in compiled
//! levels (spec 4.19) and in `.mot` files.

use crate::image::decode_windows_1252;
use crate::{ParseError, ParseResult};

/// One motion: a set of paths, each animating one bone or model.
#[derive(Debug, Clone, PartialEq)]
pub struct Motion {
    /// The name the game asks for; may be empty.
    pub name: String,
    /// Whether the motion keeps its bone names (spec 5.5, bit 16).
    pub maintain_names: bool,
    /// The name checksum of the bone-name list (spec 5.7).
    pub name_checksum: i32,
    /// The bone each path animates, in path order, if the motion names them.
    pub bone_names: Option<Vec<String>>,
    /// Text attached to points in time (spec 5.9).
    pub events: Vec<Event>,
    /// The paths, one per bone.
    pub paths: Vec<Path>,
}

/// A text string attached to a point in time (spec 5.9).
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Time in seconds.
    pub time: f32,
    /// The event's text.
    pub text: String,
}

/// The channels that animate one bone (spec 5.10).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path {
    /// Rotation keys, quaternions stored as W, X, Y, Z (spec 5.8).
    pub rotation: Option<KeyList<[f32; 4], RotationInterpolation>>,
    /// Translation keys, X, Y, Z.
    pub translation: Option<KeyList<[f32; 3], TranslationInterpolation>>,
}

/// The keys of one channel (spec 5.10).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyList<T, I> {
    /// How values between keys are found.
    pub interpolation: I,
    /// Whether the channel repeats.
    pub looped: bool,
    /// Key times in seconds, one per value.
    pub times: Vec<f32>,
    /// Key values, one per time.
    pub values: Vec<T>,
}

/// Interpolation of a translation channel (spec 5.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationInterpolation {
    /// Code 0.
    Linear,
    /// Code 1: cubic Hermite with tangents from neighbouring keys.
    Hermite,
    /// Code 2: cubic Hermite with all tangents zero.
    HermiteZeroTangents,
}

/// Interpolation of a rotation channel (spec 5.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationInterpolation {
    /// Code 0: linear on the components, then normalised.
    Linear,
    /// Code 1: spherical linear.
    Slerp,
    /// Code 2: spherical quadrangle.
    Squad,
}

/// The motions of a compiled level's moving models (spec 4.19).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMotion {
    /// The model the motion moves (spec 4.15).
    pub model: u32,
    /// The motion.
    pub motion: Motion,
}

/// Reads the model motions chunk of a compiled level (spec 4.19).
///
/// Errors name the byte offset in `text`, the chunk's content.
pub fn parse_model_motions(text: &[u8]) -> ParseResult<Vec<ModelMotion>> {
    let mut lines = Lines::new(text);
    let (at, first) = lines.next_line("the motion file header")?;
    if first.split_whitespace().next() != Some("Genesis_Motion_File") {
        return Err(invalid(
            at,
            "the motions do not start with Genesis_Motion_File",
        ));
    }
    let count = lines.keyword_count("NumMotions")?;
    let mut motions = Vec::new();
    for _ in 0..count {
        let (at, model) = lines.keyword_value("ModelNum")?;
        let model = parse_number::<u32>(at, &model, "ModelNum")?;
        let motion = read_motion(&mut lines)?;
        motions.push(ModelMotion { model, motion });
    }
    Ok(motions)
}

/// Reads one motion in text form (spec 5.6), as in a `.mot` file.
pub fn parse_motion(text: &[u8]) -> ParseResult<Motion> {
    read_motion(&mut Lines::new(text))
}

fn read_motion(lines: &mut Lines<'_>) -> ParseResult<Motion> {
    expect_signature(lines, "MOTN", 0xF0)?;
    let mut name = None;
    let mut maintain = None;
    let mut path_count = None;
    let mut checksum = None;
    let mut events = None;
    let mut bone_names = None;
    let mut paths = None;
    // "NameID" is optional; the motion ends once the other six are read.
    while maintain.is_none()
        || path_count.is_none()
        || checksum.is_none()
        || events.is_none()
        || bone_names.is_none()
        || paths.is_none()
    {
        let (at, line) = lines.next_line("the rest of the motion")?;
        let (keyword, rest) = split_keyword(&line);
        let rest = rest.to_owned();
        let rest = rest.as_str();
        match keyword.to_ascii_lowercase().as_str() {
            "nameid" => name = Some(rest.trim().to_owned()),
            "maintainnames" => maintain = Some(parse_flag(at, rest, "MaintainNames")?),
            "pathcount" => path_count = Some(parse_number::<usize>(at, rest, "PathCount")?),
            "namechecksum" => checksum = Some(parse_number::<i32>(at, rest, "NameChecksum")?),
            "events" => {
                events = Some(if parse_flag(at, rest, "Events")? {
                    read_events(lines)?
                } else {
                    Vec::new()
                });
            }
            "namearray" => {
                bone_names = Some(if parse_flag(at, rest, "NameArray")? {
                    Some(read_strings(lines)?)
                } else {
                    None
                });
            }
            "patharray" => {
                let count = parse_number::<usize>(at, rest, "PathArray")?;
                lines.check_count(at, count, "paths")?;
                let mut list = Vec::new();
                for _ in 0..count {
                    list.push(read_path(lines)?);
                }
                paths = Some((at, list));
            }
            _ => return Err(invalid(at, format!("unknown motion keyword {keyword:?}"))),
        }
    }
    let (Some(maintain), Some(path_count), Some(checksum), Some(events), Some(bone_names)) =
        (maintain, path_count, checksum, events, bone_names)
    else {
        return Err(invalid(lines.offset(), "the motion is incomplete"));
    };
    let Some((paths_at, paths)) = paths else {
        return Err(invalid(lines.offset(), "the motion has no paths"));
    };
    if paths.len() != path_count {
        return Err(invalid(
            paths_at,
            format!(
                "PathCount says {path_count} paths, PathArray holds {}",
                paths.len()
            ),
        ));
    }
    if let Some(names) = &bone_names
        && names.len() != paths.len()
    {
        return Err(invalid(
            paths_at,
            format!("{} bone names for {} paths", names.len(), paths.len()),
        ));
    }
    Ok(Motion {
        name: name.unwrap_or_default(),
        maintain_names: maintain,
        name_checksum: checksum,
        bone_names,
        events,
        paths,
    })
}

/// Spec 5.9, text form.
fn read_events(lines: &mut Lines<'_>) -> ParseResult<Vec<Event>> {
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
fn read_strings(lines: &mut Lines<'_>) -> ParseResult<Vec<String>> {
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
fn read_path(lines: &mut Lines<'_>) -> ParseResult<Path> {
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

fn channel_present(at: usize, rest: &str, has_code: bool) -> ParseResult<bool> {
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
struct RawKeys {
    looped: bool,
    times: Vec<f32>,
    values: Vec<[f32; 4]>,
}

/// Spec 5.10, text key list. Hinge rotations are turned into quaternions
/// (spec 5.8). Returns the keys and the key list's interpolation code.
fn read_keys(lines: &mut Lines<'_>, width: usize) -> ParseResult<(RawKeys, u32)> {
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

/// Reads "<SIG> <major>.<minor>" with hexadecimal numbers and returns
/// major × 256 + minor, which must be at least `minimum` (spec 5.6).
fn expect_signature(lines: &mut Lines<'_>, signature: &str, minimum: u32) -> ParseResult<u32> {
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

fn split_keyword(line: &str) -> (&str, &str) {
    let line = line.trim_start();
    match line.find(char::is_whitespace) {
        Some(end) => line.split_at(end),
        None => (line, ""),
    }
}

fn parse_flag(at: usize, text: &str, what: &str) -> ParseResult<bool> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(invalid(at, format!("{what} must be 0 or 1, not {other:?}"))),
    }
}

fn parse_number<T: std::str::FromStr>(at: usize, text: &str, what: &str) -> ParseResult<T> {
    text.trim().parse().map_err(|_| {
        invalid(
            at,
            format!("{what} {:?} is not a valid number", text.trim()),
        )
    })
}

fn first_float(at: usize, line: &str, what: &str) -> ParseResult<f32> {
    floats(at, line, 1, what).map(|v| v.first().copied().unwrap_or_default())
}

/// The first `count` numbers of a line; extra words are ignored.
fn floats(at: usize, line: &str, count: usize, what: &str) -> ParseResult<Vec<f32>> {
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
struct Lines<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Lines<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn offset(&self) -> usize {
        self.position
    }

    /// The next line that is not empty.
    fn next_line(&mut self, what: &str) -> ParseResult<(usize, String)> {
        loop {
            let rest = self.data.get(self.position..).unwrap_or_default();
            // A zero byte ends the text: the chunk may be zero-terminated.
            let rest = rest.split(|&b| b == 0).next().unwrap_or_default();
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
    fn keyword_value(&mut self, keyword: &str) -> ParseResult<(usize, String)> {
        let (at, line) = self.next_line(keyword)?;
        let (word, rest) = split_keyword(&line);
        if !word.eq_ignore_ascii_case(keyword) {
            return Err(invalid(at, format!("expected {keyword}, found {word:?}")));
        }
        Ok((at, rest.trim().to_owned()))
    }

    fn keyword_count(&mut self, keyword: &str) -> ParseResult<usize> {
        let (at, rest) = self.keyword_value(keyword)?;
        let count = parse_number::<usize>(at, &rest, keyword)?;
        self.check_count(at, count, keyword)?;
        Ok(count)
    }

    /// Each counted item needs at least one byte, so a count larger than
    /// the rest of the text cannot be right and is refused before any
    /// memory is reserved for it.
    fn check_count(&self, at: usize, count: usize, what: &str) -> ParseResult<()> {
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

fn invalid(offset: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Invalid {
        offset,
        reason: reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOTION: &str = "Genesis_Motion_File v1.0\r\nNumMotions 1\r\nModelNum 3\r\n\
MOTN 0.F0\nNameID \nMaintainNames 1\nPathCount 1\nNameChecksum 2679\nEvents 0\n\
NameArray 1\nSBLK 0.F0\nStrings 1\nFixedPath\nPathArray 1\nPATH 0.F2\n\
Rotation 1 4\nKeys 2 1 1 0\n0 1 0\n0 0\n2 3.1415927\n\
Translation 1 1\nKeys 3 1 2 1\n0 0.5\n1 2 3\n4 5 6\n7 8 9\n";

    #[test]
    fn reads_model_motions() {
        let motions = parse_model_motions(MOTION.as_bytes()).unwrap();
        assert_eq!(motions.len(), 1);
        let m = &motions[0];
        assert_eq!(m.model, 3);
        assert_eq!(m.motion.name, "");
        assert_eq!(m.motion.name_checksum, 2679);
        assert_eq!(m.motion.bone_names, Some(vec!["FixedPath".to_owned()]));
        let rotation = m.motion.paths[0].rotation.as_ref().unwrap();
        assert_eq!(rotation.interpolation, RotationInterpolation::Slerp);
        assert_eq!(rotation.times, vec![0.0, 2.0]);
        // A half turn about +Y.
        let [w, x, y, z] = rotation.values[1];
        assert!(w.abs() < 1e-6 && x == 0.0 && (y - 1.0).abs() < 1e-6 && z == 0.0);
        let translation = m.motion.paths[0].translation.as_ref().unwrap();
        assert!(translation.looped);
        assert_eq!(translation.times, vec![0.0, 0.5, 1.0]);
        assert_eq!(translation.values[2], [7.0, 8.0, 9.0]);
    }

    #[test]
    fn damaged_motions_are_errors() {
        for cut in 0..MOTION.len() {
            let _ = parse_model_motions(&MOTION.as_bytes()[..cut]);
        }
        let wrong = MOTION.replace("PathArray 1", "PathArray 2");
        assert!(parse_model_motions(wrong.as_bytes()).is_err());
        let backwards = MOTION.replace("2 3.1415927", "-1 3.1415927");
        assert!(parse_model_motions(backwards.as_bytes()).is_err());
    }
}
