//! Valve 220 `.map` files: entities with key/value pairs, and brushes made
//! of three-point planes with explicit texture axes. TrenchBroom and other
//! map editors open them.
//!
//! Format facts: the TrenchBroom manual (a plane's normal is the cross
//! product (p3 − p1) × (p2 − p1) and points out of the brush; Z is up) and
//! TrenchBroom's source (its Valve face reader, and its texture
//! coordinates u = dot(P, U ÷ scale) + offset in pixels). See PROVENANCE.

pub mod keys;
mod read;
mod write;

pub use read::{MAX_MAP_BYTES, MapError};
pub use write::{clean_value, number, stored, vector};

use crate::geometry::V3;

/// A whole `.map` file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapFile {
    /// The comment lines before the first entity, without their `//`.
    /// TrenchBroom reads the game and format from the first two.
    pub header: Vec<String>,
    /// The entities in file order; the first is normally `worldspawn`.
    pub entities: Vec<MapEntity>,
}

/// One entity: its keys and its brushes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapEntity {
    /// Key/value pairs in file order. A key may appear more than once.
    pub pairs: Vec<(String, String)>,
    /// The brushes of the entity, in file order.
    pub brushes: Vec<MapBrush>,
}

/// One convex brush: the solid behind all of its face planes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapBrush {
    /// The faces in file order.
    pub faces: Vec<MapFace>,
}

/// One face of a brush, in Valve 220 form.
#[derive(Debug, Clone, PartialEq)]
pub struct MapFace {
    /// Three points on the plane; (p3 − p1) × (p2 − p1) points out of the
    /// brush.
    pub points: [V3; 3],
    /// The texture name. One with spaces, brackets or quotes is written
    /// quoted, which TrenchBroom may not read.
    pub texture: String,
    /// Texture axis U.
    pub u: V3,
    /// Texture axis V.
    pub v: V3,
    /// Texture offsets along U and V, in pixels.
    pub shift: [f64; 2],
    /// Texture rotation in degrees. Stored for editors; the axes already
    /// include it.
    pub rotate: f64,
    /// Texture scale along U and V.
    pub scale: [f64; 2],
}

impl MapFace {
    /// Rounds every number to what the file holds ([`stored`]), so that
    /// the face written and read back is unchanged.
    pub fn round_to_file(&mut self) {
        for p in &mut self.points {
            *p = p.map(stored);
        }
        self.u = self.u.map(stored);
        self.v = self.v.map(stored);
        self.shift = self.shift.map(stored);
        self.scale = self.scale.map(stored);
        self.rotate = stored(self.rotate);
    }
}

impl MapEntity {
    /// The value of the first pair with `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The entity's class, or an empty string.
    pub fn classname(&self) -> &str {
        self.get(keys::CLASS_KEY).unwrap_or_default()
    }
}

impl MapBrush {
    /// The brush's face lines as the file holds them.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for face in &self.faces {
            write::face_line(face, &mut out);
        }
        out
    }

    /// A hash of [`MapBrush::text`], so that a reader can tell whether a
    /// brush was changed in another editor since the side file was written.
    pub fn fingerprint(&self) -> u64 {
        fingerprint(&self.text())
    }
}

/// FNV-1a, 64 bits: stable across versions and platforms.
pub fn fingerprint(text: &str) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    text.bytes()
        .fold(OFFSET_BASIS, |h, b| (h ^ u64::from(b)).wrapping_mul(PRIME))
}

#[cfg(test)]
mod tests;
