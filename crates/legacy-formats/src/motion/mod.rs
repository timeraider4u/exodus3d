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

    /// The motion alone, as in a `.mot` file.
    fn single() -> String {
        MOTION.split_once("ModelNum 3\r\n").unwrap().1.to_owned()
    }

    fn error(text: &str) -> String {
        match parse_motion(text.as_bytes()) {
            Err(crate::ParseError::Invalid { reason, .. }) => reason,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    #[test]
    fn reads_a_motion_file_with_events() {
        let text = single().replace(
            "Events 0\n",
            "Events 1\nTKEV 0.F0\nDataSize 12\nTimeKeys 2\n0.5\nstep\n1.25 extra\nland here\n",
        );
        let motion = parse_motion(format!("NameID walk\n{text}").as_bytes());
        // NameID must come after the signature line.
        assert!(motion.is_err());
        let text = text.replace("NameID \n", "NameID walk\n");
        let motion = parse_motion(text.as_bytes()).unwrap();
        assert_eq!(motion.name, "walk");
        assert!(motion.maintain_names);
        assert_eq!(
            motion.events,
            vec![
                Event {
                    time: 0.5,
                    text: "step".to_owned()
                },
                Event {
                    time: 1.25,
                    text: "land here".to_owned()
                },
            ]
        );
    }

    #[test]
    fn channels_may_be_absent_and_names_left_out() {
        let text = single()
            .replace(
                "NameArray 1\nSBLK 0.F0\nStrings 1\nFixedPath\n",
                "NameArray 0\n",
            )
            .replace(
                "Rotation 1 4\nKeys 2 1 1 0\n0 1 0\n0 0\n2 3.1415927\n",
                "Rotation 0 0\n",
            );
        let motion = parse_motion(text.as_bytes()).unwrap();
        assert_eq!(motion.bone_names, None);
        assert!(motion.paths[0].rotation.is_none());
        assert!(motion.paths[0].translation.is_some());
    }

    #[test]
    fn interpolation_codes_are_read() {
        let rotation = |code: u32| {
            let text = single().replace("Keys 2 1 1 0", &format!("Keys 2 {code} 1 0"));
            parse_motion(text.as_bytes())
                .map(|m| m.paths[0].rotation.clone().unwrap().interpolation)
        };
        assert_eq!(rotation(0).unwrap(), RotationInterpolation::Linear);
        assert_eq!(rotation(2).unwrap(), RotationInterpolation::Squad);
        assert!(rotation(3).is_err());
        let translation = |code: u32| {
            let text = single().replace("Keys 3 1 2 1", &format!("Keys 3 {code} 2 1"));
            parse_motion(text.as_bytes())
                .map(|m| m.paths[0].translation.clone().unwrap().interpolation)
        };
        assert_eq!(translation(0).unwrap(), TranslationInterpolation::Linear);
        assert_eq!(
            translation(2).unwrap(),
            TranslationInterpolation::HermiteZeroTangents
        );
        assert!(translation(5).is_err());
    }

    #[test]
    fn old_paths_have_no_interpolation_code() {
        // Version 0.F1: "Rotation 1" without a code (spec 5.10).
        let text = single()
            .replace("PATH 0.F2", "PATH 0.F1")
            .replace("Rotation 1 4", "Rotation 1")
            .replace("Translation 1 1", "Translation 1");
        assert!(parse_motion(text.as_bytes()).is_ok());
        assert!(
            error(&single().replace("Rotation 1 4", "Rotation 1")).contains("interpolation code")
        );
    }

    #[test]
    fn each_mistake_has_its_own_reason() {
        let cases = [
            ("MOTN 0.F0", "MOTN 0.E0", "older than supported"),
            ("MOTN 0.F0", "MOTN zz", "unreadable"),
            ("MOTN 0.F0", "MOTX 0.F0", "expected MOTN"),
            ("PathCount 1", "PathCount 2", "PathCount says 2"),
            ("PathCount 1", "PathCount x", "not a valid number"),
            ("MaintainNames 1", "MaintainNames 2", "must be 0 or 1"),
            (
                "Strings 1\nFixedPath\n",
                "Strings 2\nA\nB\n",
                "2 bone names for 1 paths",
            ),
            ("Events 0", "Speed 0", "unknown motion keyword"),
            ("Keys 2 1 1 0", "Keys 2 1 1 3", "loop flag 3"),
            ("Keys 2 1 1 0", "Keys 2 1 1", "needs a count"),
            ("Keys 2 1 1 0", "Keys 99999 1 1 0", "cannot fit"),
            ("0 1 0\n", "0 1\n", "hinge axis needs 3 numbers"),
            ("0 0.5\n", "0\n", "key times needs 2 numbers"),
            ("4 5 6\n", "4 inf 6\n", "not a finite number"),
            ("Rotation 1 4", "Rotation", "without a flag"),
            ("Translation 1 1", "Scale 1 1", "expected Translation"),
        ];
        for (from, to, expected) in cases {
            let text = single().replace(from, to);
            assert_ne!(text, single(), "{from:?} not found");
            let got = error(&text);
            assert!(got.contains(expected), "{expected:?} not in {got:?}");
        }
        assert!(error("").contains("ends before MOTN"));
        let without_paths = single().split_once("PathArray").unwrap().0.to_owned();
        assert!(error(&without_paths).contains("ends before"));
        let header = MOTION.replace("Genesis_Motion_File", "Motion_File");
        assert!(parse_model_motions(header.as_bytes()).is_err());
        let model = MOTION.replace("ModelNum 3", "ModelNum -3");
        assert!(parse_model_motions(model.as_bytes()).is_err());
    }

    #[test]
    fn text_stops_at_a_zero_byte() {
        let mut bytes = single().into_bytes();
        bytes.extend(b"\0garbage that is never read");
        assert!(parse_motion(&bytes).is_ok());
    }
}
