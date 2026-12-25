//! Which entity each brush goes into, and the entities' keys.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use legacy_formats::DecodeNotes;
use legacy_formats::editable::{Brush, BrushKind, EditableLevel, Entity, brush_flags};

use super::csg::{FaceRef, Piece};
use super::geometry::V3;
use super::mapfile::{
    FaceLine, map_axes, number, plane_points, quoted, to_map, usable_scale, vector,
};

/// Brush flags that only matter in the editor or describe how the brush
/// was built; they do not decide which entity a brush goes into.
const EDITOR_FLAGS: u32 = brush_flags::HOLLOW
    | brush_flags::HOLLOW_CUT
    | brush_flags::SUBTRACT
    | brush_flags::HIDDEN
    | brush_flags::LOCKED;

/// The names of the brush flags (spec 6.5), lowest bit first.
const FLAG_NAMES: [&str; 16] = [
    "solid",
    "window",
    "wavy",
    "detail",
    "hollow-cut",
    "translucent",
    "empty",
    "subtract",
    "clip",
    "flocking",
    "hollow",
    "sheet",
    "hidden",
    "locked",
    "hint",
    "area",
];

/// The words for a set of brush flags, such as "solid detail user1".
pub(crate) fn flag_words(flags: u32) -> String {
    let mut words: Vec<String> = Vec::new();
    for bit in 0..32u32 {
        if flags & (1 << bit) != 0 {
            words.push(match FLAG_NAMES.get(bit as usize) {
                Some(name) => (*name).to_owned(),
                // The first bit past the names is "user1".
                None => format!("user{}", bit as usize + 1 - FLAG_NAMES.len()),
            });
        }
    }
    words.join(" ")
}

/// One entity to write: its keys and its brushes.
struct EntityOut {
    pairs: Vec<(String, String)>,
    pieces: Vec<Piece>,
}

/// Every entity of the `.map`, in order: worldspawn, the brush groups,
/// the models, then the level's own entities.
pub(crate) struct Layout {
    entities: Vec<EntityOut>,
}

/// A brush as written: its entity, its source brush and where each face
/// came from, for the side file.
pub(crate) struct WrittenBrush {
    pub(crate) entity: usize,
    pub(crate) source: usize,
    pub(crate) faces: Vec<FaceRef>,
    /// A hash of the brush's face lines, so that a reader can tell whether
    /// the brush was changed after conversion.
    pub(crate) fingerprint: u64,
}

/// The finished `.map` text and what the side file needs.
pub(crate) struct Written {
    pub(crate) text: String,
    pub(crate) brushes: Vec<WrittenBrush>,
    /// Number of entities written; the level's own come last.
    pub(crate) entity_count: usize,
}

/// Map texture names: `<library>/<name as stored in the library>`.
pub(crate) struct TextureNames {
    library: String,
    by_lower: Option<BTreeMap<String, String>>,
    missing: BTreeSet<String>,
}

impl TextureNames {
    pub(crate) fn new(library: &str, names: Option<&[String]>) -> Self {
        Self {
            library: library.to_owned(),
            by_lower: names.map(|n| n.iter().map(|s| (s.to_lowercase(), s.clone())).collect()),
            missing: BTreeSet::new(),
        }
    }

    /// Spec 6.6a: the library lookup ignores case.
    pub(crate) fn get(&mut self, face_name: &str) -> String {
        let stored = match &self.by_lower {
            Some(map) => map
                .get(&face_name.to_lowercase())
                .cloned()
                .unwrap_or_else(|| {
                    self.missing.insert(face_name.to_owned());
                    face_name.to_owned()
                }),
            None => face_name.to_owned(),
        };
        format!("{}/{}", self.library, crate::output::safe_name(&stored))
    }

    pub(crate) fn report(&self, notes: &mut DecodeNotes) {
        if !self.missing.is_empty() {
            let list: Vec<&str> = self.missing.iter().map(String::as_str).collect();
            notes.warnings.push(format!(
                "textures not in the library, kept by name: {}",
                list.join(", ")
            ));
        }
    }
}

fn origin_text(p: [f32; 3]) -> String {
    vector(to_map(p.map(f64::from)))
}

/// An entity's keys with positions turned into map axes. Spec 6.7: the
/// `origin` key mirrors the entity's position.
fn level_entity(e: &Entity, notes: &mut DecodeNotes) -> Vec<(String, String)> {
    let mut pairs = Vec::with_capacity(e.pairs.len());
    for (key, value) in &e.pairs {
        let value = if key == "origin" {
            let parts: Vec<f32> = value
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            match parts.as_slice() {
                [x, y, z] => origin_text([*x, *y, *z]),
                _ => {
                    notes.warnings.push(format!(
                        "entity {:?}: origin {value:?} is not three numbers and is kept as it is",
                        e.get("%name%").unwrap_or(e.classname())
                    ));
                    value.clone()
                }
            }
        } else {
            value.clone()
        };
        pairs.push((key.clone(), value));
    }
    if e.get("origin").is_none() && e.style == 0 {
        pairs.push(("origin".to_owned(), origin_text(e.origin)));
    }
    pairs
}

fn pair(key: &str, value: impl Into<String>) -> (String, String) {
    (key.to_owned(), value.into())
}

impl Layout {
    pub(crate) fn new(
        level: &EditableLevel,
        simple: &[(Vec<&Brush>, &Brush)],
        pieces: Vec<Piece>,
        notes: &mut DecodeNotes,
    ) -> Self {
        let sky = &level.sky;
        let mut world = vec![
            pair("classname", "worldspawn"),
            pair("mapversion", "220"),
            pair("TextureLib", level.texture_lib.clone()),
            pair("SkyAxis", vector(to_map(sky.axis.map(f64::from)))),
            pair("SkyRotation", number(f64::from(sky.speed))),
            pair("SkyDrawScale", number(f64::from(sky.scale))),
        ];
        let sides = [
            "SkyLeft",
            "SkyRight",
            "SkyTop",
            "SkyBottom",
            "SkyFront",
            "SkyBack",
        ];
        for (key, (used, name)) in sides.iter().zip(&sky.faces) {
            world.push(pair(key, if *used { name.clone() } else { String::new() }));
        }
        let mut world = EntityOut {
            pairs: world,
            pieces: Vec::new(),
        };
        let mut groups: BTreeMap<u32, Vec<Piece>> = BTreeMap::new();
        let mut models: Vec<EntityOut> = level
            .models
            .iter()
            .map(|m| EntityOut {
                pairs: vec![
                    pair("classname", "func_model"),
                    pair("%name%", m.name.clone()),
                    pair(
                        "origin",
                        vector(to_map(m.transform.translation.map(f64::from))),
                    ),
                    pair("model_id", m.id.to_string()),
                ],
                pieces: Vec::new(),
            })
            .collect();
        for piece in pieces {
            let Some((_, brush)) = simple.get(piece.source) else {
                continue;
            };
            let model = level.models.iter().position(|m| m.id == brush.model_id);
            match (brush.model_id, model.and_then(|i| models.get_mut(i))) {
                (0, _) | (_, None) => {
                    let kind = brush.flags & !EDITOR_FLAGS;
                    if kind == brush_flags::SOLID {
                        world.pieces.push(piece);
                    } else {
                        groups.entry(kind).or_default().push(piece);
                    }
                }
                (_, Some(entity)) => entity.pieces.push(piece),
            }
        }
        let mut entities = vec![world];
        for (kind, pieces) in groups {
            entities.push(EntityOut {
                pairs: vec![
                    pair("classname", "func_group"),
                    pair("_tb_name", flag_words(kind)),
                    pair("brush_flags", kind.to_string()),
                ],
                pieces,
            });
        }
        entities.extend(models);
        for e in &level.entities {
            entities.push(EntityOut {
                pairs: level_entity(e, notes),
                pieces: Vec::new(),
            });
        }
        Self { entities }
    }

    pub(crate) fn write(
        self,
        simple: &[(Vec<&Brush>, &Brush)],
        names: &mut TextureNames,
        notes: &mut DecodeNotes,
    ) -> Written {
        // The first two lines tell TrenchBroom which game configuration and
        // format to open the map with (tools/trenchbroom).
        let mut text = String::from(
            "// Game: Exodus3D\n// Format: Valve\n// Converted from an editable level by exodus3d migrate.\n",
        );
        let mut brushes = Vec::new();
        let mut changed_values = 0usize;
        let mut zero_scales = 0usize;
        for (index, entity) in self.entities.iter().enumerate() {
            let _ = writeln!(text, "// entity {index}\n{{");
            for (key, value) in &entity.pairs {
                let (k, a) = quoted(key);
                let (v, b) = quoted(value);
                changed_values = changed_values.saturating_add(usize::from(a || b));
                let _ = writeln!(text, "{k} {v}");
            }
            for piece in &entity.pieces {
                let mut block = String::new();
                let mut faces = Vec::new();
                for ((plane, face_ref), polygon) in
                    piece.solid.faces.iter().zip(piece.solid.polygons())
                {
                    let Some(points) = plane_points(&polygon, plane) else {
                        continue;
                    };
                    let Some(face) = simple.get(face_ref.brush).and_then(|(_, b)| match &b.kind {
                        BrushKind::Faces(f) => f.get(face_ref.face),
                        BrushKind::Group(_) => None,
                    }) else {
                        continue;
                    };
                    let tex = &face.texture;
                    // The projection follows the source face's own
                    // normal; a cut face uses the cutter face's, whose
                    // projection is the same for either facing.
                    let normal: V3 = source_normal(face).unwrap_or(plane.normal);
                    let (u, v) = map_axes(normal, f64::from(tex.rotate));
                    let mut scale = tex.scale.map(f64::from);
                    if !scale.iter().all(|&s| usable_scale(s)) {
                        zero_scales = zero_scales.saturating_add(1);
                        scale = scale.map(|s| if usable_scale(s) { s } else { 1.0 });
                    }
                    FaceLine {
                        points,
                        texture: &names.get(&tex.name),
                        u,
                        v,
                        shift: tex.shift.map(f64::from),
                        rotate: f64::from(tex.rotate),
                        scale,
                    }
                    .write(&mut block);
                    faces.push(*face_ref);
                }
                if faces.len() < 4 {
                    continue;
                }
                let _ = write!(text, "// brush {}\n{{\n{block}}}\n", brushes.len());
                brushes.push(WrittenBrush {
                    entity: index,
                    source: piece.source,
                    faces,
                    fingerprint: fingerprint(&block),
                });
            }
            text.push_str("}\n");
        }
        if changed_values > 0 {
            notes.warnings.push(format!(
                "{changed_values} keys or values had line breaks or a trailing backslash, which a .map cannot hold"
            ));
        }
        if zero_scales > 0 {
            notes.warnings.push(format!(
                "{zero_scales} faces have texture scale 0, written as 1"
            ));
        }
        Written {
            text,
            brushes,
            entity_count: self.entities.len(),
        }
    }
}

/// The normal of a face as the old editor computes it (spec 6.6a).
fn source_normal(face: &legacy_formats::editable::Face) -> Option<V3> {
    let p = |i: usize| face.points.get(i).map(|p| p.map(f64::from));
    super::geometry::Plane::from_points(p(0)?, p(1)?, p(2)?).map(|plane| plane.normal)
}

/// FNV-1a, 64 bits: stable across versions and platforms.
pub(crate) fn fingerprint(text: &str) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    text.bytes()
        .fold(OFFSET_BASIS, |h, b| (h ^ u64::from(b)).wrapping_mul(PRIME))
}
