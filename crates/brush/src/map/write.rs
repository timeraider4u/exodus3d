//! Writing `.map` text.

use std::fmt::Write as _;

use super::{MapFace, MapFile};
use crate::geometry::V3;

/// Decimals written for every number.
const DECIMALS: usize = 6;

/// A number with at most six decimals and no trailing zeros.
pub fn number(v: f64) -> String {
    let text = format!("{v:.DECIMALS$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// `v` as the file holds it: rounded to six decimals, as [`number`]
/// writes it and the reader reads it back.
pub fn stored(v: f64) -> f64 {
    number(v).parse().unwrap_or(v)
}

/// Three numbers separated by spaces.
pub fn vector(v: V3) -> String {
    format!("{} {} {}", number(v[0]), number(v[1]), number(v[2]))
}

/// `text` as a `.map` can hold it: line breaks become spaces, and a
/// trailing backslash, which would escape the closing quote, is dropped.
/// Returns whether anything changed.
pub fn clean_value(text: &str) -> (String, bool) {
    let mut changed = false;
    let mut body: String = text
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' {
                changed = true;
                ' '
            } else {
                c
            }
        })
        .collect();
    while body.ends_with('\\') {
        body.pop();
        changed = true;
    }
    (body, changed)
}

/// A quoted key or value. Quotes are escaped as TrenchBroom writes them.
fn quoted(text: &str) -> String {
    let (body, _) = clean_value(text);
    format!("\"{}\"", body.replace('"', "\\\""))
}

/// One face line in Valve 220 form.
pub(super) fn face_line(face: &MapFace, out: &mut String) {
    let [p1, p2, p3] = face.points;
    // Texture names are written bare, as every map tool reads them; one
    // that a bare word cannot hold is quoted.
    let bare = !face.texture.is_empty()
        && !face.texture.starts_with("//")
        && !face
            .texture
            .chars()
            .any(|c| c.is_whitespace() || "{}()[]\"".contains(c));
    let texture = if bare {
        face.texture.clone()
    } else {
        quoted(&face.texture)
    };
    let _ = writeln!(
        out,
        "( {} ) ( {} ) ( {} ) {} [ {} {} ] [ {} {} ] {} {} {}",
        vector(p1),
        vector(p2),
        vector(p3),
        texture,
        vector(face.u),
        number(face.shift[0]),
        vector(face.v),
        number(face.shift[1]),
        number(face.rotate),
        number(face.scale[0]),
        number(face.scale[1]),
    );
}

impl MapFile {
    /// The file's text. Every entity and brush is preceded by a numbered
    /// comment, as TrenchBroom writes them; brushes are counted across the
    /// whole file, in the order the side file lists them.
    pub fn write(&self) -> String {
        let mut text = String::new();
        for line in &self.header {
            let _ = writeln!(text, "//{}", clean_value(line).0);
        }
        let mut brush_index = 0usize;
        for (index, entity) in self.entities.iter().enumerate() {
            let _ = writeln!(text, "// entity {index}\n{{");
            for (key, value) in &entity.pairs {
                let _ = writeln!(text, "{} {}", quoted(key), quoted(value));
            }
            for brush in &entity.brushes {
                let _ = write!(text, "// brush {brush_index}\n{{\n{}}}\n", brush.text());
                brush_index = brush_index.saturating_add(1);
            }
            text.push_str("}\n");
        }
        text
    }
}
