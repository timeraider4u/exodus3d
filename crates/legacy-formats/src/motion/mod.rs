//! Motions (spec 5.5–5.10): the text form, as stored in compiled levels
//! (spec 4.19) and in `.mot` files, and the binary form, as stored in
//! actors.

mod binary;
mod keys;
mod text;

pub use binary::parse_binary_motion;
pub(crate) use binary::read_string_list;

use crate::ParseResult;
use crate::error::invalid;

use keys::{read_events, read_path, read_strings};
/// The version of motions, events and string lists, text and binary
/// (spec 5.5–5.9).
const BLOCK_VERSION: u32 = 0xF0;
/// The oldest version of a text path (spec 5.10).
const PATH_VERSION: u32 = 0xF1;
/// The first version of a text path that stores an interpolation code
/// after each channel's present flag (spec 5.10).
const PATH_VERSION_WITH_CODE: u32 = 0xF2;

use text::{Lines, expect_signature, parse_flag, parse_number, split_keyword};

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

impl TranslationInterpolation {
    /// The key-list code 0–2 of this interpolation (spec 5.10).
    #[must_use]
    pub fn code(self) -> u32 {
        match self {
            Self::Linear => 0,
            Self::Hermite => 1,
            Self::HermiteZeroTangents => 2,
        }
    }

    /// The interpolation of key-list code 0–2 (spec 5.10).
    #[must_use]
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Linear),
            1 => Some(Self::Hermite),
            2 => Some(Self::HermiteZeroTangents),
            _ => None,
        }
    }
}

impl RotationInterpolation {
    /// The key-list code 0–2 of this interpolation (spec 5.10).
    #[must_use]
    pub fn code(self) -> u32 {
        match self {
            Self::Linear => 0,
            Self::Slerp => 1,
            Self::Squad => 2,
        }
    }

    /// The interpolation of key-list code 0–2 (spec 5.10).
    #[must_use]
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Linear),
            1 => Some(Self::Slerp),
            2 => Some(Self::Squad),
            _ => None,
        }
    }
}

/// The rotation by `angle` radians about the unit `axis`, as a quaternion
/// stored W, X, Y, Z: (cos θ/2, a·sin θ/2) (spec 5.8).
pub(crate) fn hinge([x, y, z]: [f32; 3], angle: f32) -> [f32; 4] {
    let (sin, cos) = (angle / 2.0).sin_cos();
    [cos, x * sin, y * sin, z * sin]
}

/// The name checksum of a string list (spec 5.7): for each string, add its
/// characters as signed 8-bit values, then multiply the total by 3, with
/// 32-bit wrapping arithmetic. Characters are taken in Windows-1252, the
/// encoding the strings were read from.
#[must_use]
pub fn name_checksum(names: &[String]) -> i32 {
    let mut total = 0i32;
    for name in names {
        for c in name.chars() {
            let byte = crate::image::encode_windows_1252(c).unwrap_or(b'?');
            total = total.wrapping_add(i32::from(i8::from_ne_bytes([byte])));
        }
        total = total.wrapping_mul(3);
    }
    total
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

/// Reads a text motion at the start of `text` and returns it with the
/// number of bytes it took, for motions embedded in other text, such as a
/// model's motion in an editable level (spec 6.8).
pub fn parse_motion_prefix(text: &[u8]) -> ParseResult<(Motion, usize)> {
    let mut lines = Lines::new(text);
    let motion = read_motion(&mut lines)?;
    Ok((motion, lines.offset()))
}

fn read_motion(lines: &mut Lines<'_>) -> ParseResult<Motion> {
    expect_signature(lines, "MOTN", BLOCK_VERSION)?;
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
                paths = Some((at, read_paths(lines, at, count)?));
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
    check_path_counts(paths_at, path_count, &paths, bone_names.as_deref())?;
    Ok(Motion {
        name: name.unwrap_or_default(),
        maintain_names: maintain,
        name_checksum: checksum,
        bone_names,
        events,
        paths,
    })
}

/// The `count` paths of a "PathArray" at `at`.
fn read_paths(lines: &mut Lines<'_>, at: usize, count: usize) -> ParseResult<Vec<Path>> {
    lines.check_count(at, count, "paths")?;
    let mut list = Vec::new();
    for _ in 0..count {
        list.push(read_path(lines)?);
    }
    Ok(list)
}

/// "PathCount", and the bone names if there are any, must match the paths
/// that "PathArray" at `paths_at` holds.
fn check_path_counts(
    paths_at: usize,
    path_count: usize,
    paths: &[Path],
    bone_names: Option<&[String]>,
) -> ParseResult<()> {
    if paths.len() != path_count {
        return Err(invalid(
            paths_at,
            format!(
                "PathCount says {path_count} paths, PathArray holds {}",
                paths.len()
            ),
        ));
    }
    if let Some(names) = bone_names
        && names.len() != paths.len()
    {
        return Err(invalid(
            paths_at,
            format!("{} bone names for {} paths", names.len(), paths.len()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
