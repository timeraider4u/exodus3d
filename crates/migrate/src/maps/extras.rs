//! The side file, `<name>.extras.json`, filled from an old editable level.
//! Its layout and writing belong to `brush::extras`; here the old level's
//! values are turned into the map's axes.

use brush::extras::{
    self as side, BrushExtras, EntityExtras, Extras, FaceExtras, Group, Keys, Model, Path,
};
use legacy_formats::actor::Transform;
use legacy_formats::editable::{Brush, BrushKind, EditableLevel};
use legacy_formats::motion::{KeyList, Motion};

use super::entities::{Written, WrittenBrush, flag_words};
use super::mapfile::to_map;

/// What the side file says about the axes, for people reading it.
const AXES_NOTE: &str = "map axes: (x, y, z) of the old editor became (x, -z, y)";

fn map3(v: [f32; 3]) -> [f64; 3] {
    to_map(v.map(f64::from))
}

/// The axis change as a matrix: map = M · old.
const M: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];

fn mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// A transform in map axes: M·R·Mᵀ and M·t.
fn transform(t: &Transform) -> side::Transform {
    let r = t.rotation.map(|row| row.map(f64::from));
    let mt = [0, 1, 2].map(|i| [0, 1, 2].map(|j| M[j][i]));
    side::Transform {
        rotation: mul(&mul(&M, &r), &mt),
        translation: map3(t.translation),
    }
}

fn keys<T: Copy, I>(list: &KeyList<T, I>, value: impl Fn(T) -> Vec<f64>, code: u32) -> Keys {
    let keys = list
        .times
        .iter()
        .zip(&list.values)
        .map(|(t, v)| {
            let mut key = vec![f64::from(*t)];
            key.extend(value(*v));
            key
        })
        .collect();
    Keys {
        interpolation: code,
        looped: list.looped,
        keys,
    }
}

/// A model motion (spec 6.8) in map axes: quaternions as W, X, Y, Z with
/// their axis part turned, translations turned. Codes as in spec 5.10.
fn motion(m: &Motion) -> side::Motion {
    let paths = m
        .paths
        .iter()
        .map(|p| Path {
            rotation: p.rotation.as_ref().map(|r| {
                keys(
                    r,
                    |q| {
                        let a = map3([q[1], q[2], q[3]]);
                        vec![f64::from(q[0]), a[0], a[1], a[2]]
                    },
                    r.interpolation.code(),
                )
            }),
            translation: p
                .translation
                .as_ref()
                .map(|t| keys(t, |v| map3(v).to_vec(), t.interpolation.code())),
        })
        .collect();
    side::Motion {
        name: m.name.clone(),
        bone_names: m.bone_names.clone(),
        events: m
            .events
            .iter()
            .map(|e| (f64::from(e.time), e.text.clone()))
            .collect(),
        paths,
    }
}

fn brush(level_brush: &Brush, simple: &[(Vec<&Brush>, &Brush)], w: &WrittenBrush) -> BrushExtras {
    let faces = w
        .faces
        .iter()
        .map(|r| {
            let face = simple.get(r.brush).and_then(|(_, b)| match &b.kind {
                BrushKind::Faces(f) => f.get(r.face),
                BrushKind::Group(_) => None,
            });
            face.map(|f| FaceExtras {
                flags: f.flags,
                light: f.light,
                mipmap_bias: f64::from(f.mipmap_bias),
                translucency: f64::from(f.translucency),
                reflectivity: f64::from(f.reflectivity),
                light_scale: f.light_scale.map(f64::from),
                cut_by: (r.brush != w.source).then_some(r.brush),
            })
        })
        .collect();
    BrushExtras {
        entity: w.entity,
        source: w.source,
        name: level_brush.name.clone(),
        flags: level_brush.flags,
        flag_words: flag_words(level_brush.flags),
        group: level_brush.group_id,
        hull_size: f64::from(level_brush.hull_size),
        fingerprint: side::fingerprint_text(w.fingerprint),
        faces,
    }
}

/// The side file of a level.
pub(crate) fn side_file(
    level: &EditableLevel,
    simple: &[(Vec<&Brush>, &Brush)],
    written: &Written,
) -> String {
    let brushes = written
        .brushes
        .iter()
        .filter_map(|w| simple.get(w.source).map(|(_, b)| brush(b, simple, w)))
        .collect();
    let first_entity = written.entity_count.saturating_sub(level.entities.len());
    let entities = level
        .entities
        .iter()
        .enumerate()
        .map(|(i, e)| EntityExtras {
            entity: first_entity.saturating_add(i),
            style: e.style,
            editor_flags: e.editor_flags,
            group: e.group_id,
        })
        .collect();
    let models = level
        .models
        .iter()
        .map(|m| Model {
            name: m.name.clone(),
            id: m.id,
            current_key_time: f64::from(m.current_key_time),
            transform: transform(&m.transform),
            motion: m.motion.as_ref().map(motion),
            locked: false,
            origin_locked: false,
        })
        .collect();
    let groups = level
        .groups
        .iter()
        .map(|g| Group {
            name: g.name.clone(),
            id: g.id,
            visible: g.visible,
            locked: g.locked,
            color: g.color.map(f64::from),
        })
        .collect();
    Extras {
        format: side::FORMAT.to_owned(),
        version: side::VERSION,
        axes: AXES_NOTE.to_owned(),
        source: side::Source {
            version: level.version.to_string(),
            texture_lib: level.texture_lib.clone(),
            headers_dir: level.headers_dir.clone(),
            variant_paths: level.variant_paths.clone(),
        },
        brushes,
        entities,
        models,
        groups,
        sky_used: level.sky.faces.iter().map(|(used, _)| *used).collect(),
        compile: level.compile.clone(),
        draw_scale: f64::from(level.draw_scale),
        lightmap_scale: f64::from(level.lightmap_scale),
    }
    .write()
}
