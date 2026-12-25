//! Actors (`.act`, spec 5): a container with a header, an optional body
//! and any number of motions in binary form.

mod body;

pub use body::{Body, Bone, Material, Normal, Transform, Triangle, Vec3, Vertex};

use crate::container::Container;
use crate::error::invalid;
use crate::motion::{Motion, parse_binary_motion};
use crate::{ByteReader, DecodeNotes, ParseError, ParseResult};

/// The version of the actor header and its geometry (spec 5.2, 5.4).
const ACTOR_VERSION: u32 = 0xF1;

/// An actor (spec 5.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    /// The skinned mesh with its bones and materials, if the actor has one.
    pub body: Option<Body>,
    /// The motions, in member order "0", "1", … (spec 5.1).
    pub motions: Vec<Motion>,
    /// Remarks about the file as a whole.
    pub notes: DecodeNotes,
}

impl Actor {
    /// Reads an actor file (spec 5.1, 5.2). Errors inside a member name the
    /// member and the byte offset within it.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let container = Container::parse(data)?;
        let mut notes = DecodeNotes::default();
        if container.trailing_bytes() > 0 {
            notes.warnings.push(format!(
                "{} bytes after the container's end are ignored",
                container.trailing_bytes()
            ));
        }
        let key = container
            .recover_key(data, b"ACTR")
            .ok_or_else(|| invalid(0, "masked actor: no key turns a member into \"ACTR\""))?;
        let member = |path: &str| -> ParseResult<Option<Vec<u8>>> {
            container
                .find(path)
                .filter(|e| !e.is_folder)
                .map(|e| container.member_data(data, e, key))
                .transpose()
        };

        let header =
            member("Header")?.ok_or_else(|| invalid(0, "the \"Header\" member is missing"))?;
        let (has_body, motion_count) =
            parse_header(&header).map_err(|e| in_member("Header", &e))?;

        let body = match (has_body, member("Body")?) {
            (true, Some(bytes)) => {
                Some(parse_body_container(&bytes).map_err(|e| in_member("Body", &e))?)
            }
            (true, None) => {
                return Err(invalid(
                    0,
                    "the header names a body, but \"Body\" is missing",
                ));
            }
            (false, Some(_)) => {
                notes
                    .warnings
                    .push("a \"Body\" member that the header does not name is ignored".to_owned());
                None
            }
            (false, None) => None,
        };

        let mut motions = Vec::with_capacity(motion_count);
        for i in 0..motion_count {
            let path = format!("Motions\\{i}");
            let bytes = member(&path)?.ok_or_else(|| {
                invalid(
                    0,
                    format!("the header names {motion_count} motions, but \"{path}\" is missing"),
                )
            })?;
            motions.push(parse_binary_motion(&bytes).map_err(|e| in_member(&path, &e))?);
        }
        let extra = container
            .members()
            .filter(|e| {
                e.path
                    .first()
                    .is_some_and(|f| f.eq_ignore_ascii_case("Motions"))
            })
            .count()
            .saturating_sub(motion_count);
        if extra > 0 {
            notes.warnings.push(format!(
                "{extra} members of \"Motions\" beyond the {motion_count} the header names are ignored"
            ));
        }
        Ok(Self {
            body,
            motions,
            notes,
        })
    }
}

/// Spec 5.2: "ACTR", version 0xF1, has-body flag, motion count.
fn parse_header(bytes: &[u8]) -> ParseResult<(bool, usize)> {
    let mut r = ByteReader::new(bytes);
    if &r.array::<4>()? != b"ACTR" {
        return Err(invalid(0, "the signature is not \"ACTR\""));
    }
    let version = r.u32_le()?;
    if version != ACTOR_VERSION {
        return Err(invalid(
            4,
            format!("version 0x{version:X}, only 0x{ACTOR_VERSION:X} is known"),
        ));
    }
    let has_body = match r.i32_le()? {
        0 => false,
        1 => true,
        other => {
            return Err(invalid(
                8,
                format!("has-body flag {other}, expected 0 or 1"),
            ));
        }
    };
    let count = r.i32_le()?;
    let count = usize::try_from(count).map_err(|_| invalid(12, format!("motion count {count}")))?;
    if !r.at_end() {
        return Err(invalid(
            16,
            format!("{} bytes after the header", r.remaining()),
        ));
    }
    Ok((has_body, count))
}

/// Spec 5.3: the body is a container of its own with "Geometry" and a
/// "Bitmaps" folder.
fn parse_body_container(bytes: &[u8]) -> ParseResult<Body> {
    let container = Container::parse(bytes)?;
    let key = container
        .recover_key(bytes, b"BOD^")
        .ok_or_else(|| invalid(0, "masked body: no key turns a member into \"BOD^\""))?;
    let geometry = container
        .find("Geometry")
        .filter(|e| !e.is_folder)
        .ok_or_else(|| invalid(0, "the \"Geometry\" member is missing"))?;
    let data = container.member_data(bytes, geometry, key)?;
    let mut body = Body::parse_geometry(&data).map_err(|e| in_member("Geometry", &e))?;
    for entry in container.members() {
        let [folder, name] = entry.path.as_slice() else {
            continue;
        };
        if !folder.eq_ignore_ascii_case("Bitmaps") {
            continue;
        }
        let index: u32 = name.parse().map_err(|_| {
            invalid(
                0,
                format!("bitmap member {name:?} is not a material number"),
            )
        })?;
        body.bitmaps
            .push((index, container.member_data(bytes, entry, key)?));
    }
    body.bitmaps.sort_by_key(|(i, _)| *i);
    Ok(body)
}

/// `error` with the member it happened in.
fn in_member(member: &str, error: &ParseError) -> ParseError {
    let (offset, reason) = match error {
        ParseError::Invalid { offset, reason } => (*offset, reason.clone()),
        other => (0, other.to_string()),
    };
    invalid(offset, format!("member \"{member}\": {reason}"))
}
