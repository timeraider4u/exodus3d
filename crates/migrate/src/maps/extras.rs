//! The side file, `<name>.extras.json`: what a Valve 220 `.map` cannot
//! hold. Brushes are listed in the order they are written to the `.map`;
//! every position and direction is in the map's axes.

use legacy_formats::actor::Transform;
use legacy_formats::editable::{Brush, BrushKind, EditableLevel};
use legacy_formats::motion::{KeyList, Motion};
use serde_json::{Value, json};

use super::entities::{Written, WrittenBrush, flag_words};
use super::mapfile::to_map;

/// Format name and version of the side file.
pub(crate) const FORMAT: &str = "exodus3d map extras";
pub(crate) const VERSION: u32 = 1;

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
fn transform(t: &Transform) -> Value {
    let r = t.rotation.map(|row| row.map(f64::from));
    let mt = [0, 1, 2].map(|i| [0, 1, 2].map(|j| M[j][i]));
    json!({ "rotation": mul(&mul(&M, &r), &mt), "translation": map3(t.translation) })
}

fn keys<T: Copy, I>(list: &KeyList<T, I>, value: impl Fn(T) -> Vec<f64>, code: u32) -> Value {
    let keys: Vec<Value> = list
        .times
        .iter()
        .zip(&list.values)
        .map(|(t, v)| {
            let mut key = vec![f64::from(*t)];
            key.extend(value(*v));
            json!(key)
        })
        .collect();
    json!({ "interpolation": code, "looped": list.looped, "keys": keys })
}

/// A model motion (spec 6.8) in map axes: quaternions as W, X, Y, Z with
/// their axis part turned, translations turned. Codes as in spec 5.10.
fn motion(m: &Motion) -> Value {
    let paths: Vec<Value> = m
        .paths
        .iter()
        .map(|p| {
            json!({
                "rotation": p.rotation.as_ref().map(|r| keys(r, |q| {
                    let a = map3([q[1], q[2], q[3]]);
                    vec![f64::from(q[0]), a[0], a[1], a[2]]
                }, r.interpolation.code())),
                "translation": p.translation.as_ref().map(|t| keys(t, |v| map3(v).to_vec(), t.interpolation.code())),
            })
        })
        .collect();
    json!({
        "name": m.name,
        "bone_names": m.bone_names,
        "events": m.events.iter().map(|e| json!([e.time, e.text])).collect::<Vec<_>>(),
        "paths": paths,
    })
}

fn brush(level_brush: &Brush, simple: &[(Vec<&Brush>, &Brush)], w: &WrittenBrush) -> Value {
    let faces: Vec<Value> = w
        .faces
        .iter()
        .map(|r| {
            let face = simple.get(r.brush).and_then(|(_, b)| match &b.kind {
                BrushKind::Faces(f) => f.get(r.face),
                BrushKind::Group(_) => None,
            });
            match face {
                Some(f) => json!({
                    "flags": f.flags,
                    "light": f.light,
                    "mipmap_bias": f.mipmap_bias,
                    "translucency": f.translucency,
                    "reflectivity": f.reflectivity,
                    "light_scale": f.light_scale,
                    "cut_by": (r.brush != w.source).then_some(r.brush),
                }),
                None => Value::Null,
            }
        })
        .collect();
    json!({
        "entity": w.entity,
        "source": w.source,
        "name": level_brush.name,
        "flags": level_brush.flags,
        "flag_words": flag_words(level_brush.flags),
        "group": level_brush.group_id,
        "hull_size": level_brush.hull_size,
        "fingerprint": format!("{:016x}", w.fingerprint),
        "faces": faces,
    })
}

/// The side file of a level.
pub(crate) fn side_file(
    level: &EditableLevel,
    simple: &[(Vec<&Brush>, &Brush)],
    written: &Written,
) -> String {
    let brushes: Vec<Value> = written
        .brushes
        .iter()
        .filter_map(|w| simple.get(w.source).map(|(_, b)| brush(b, simple, w)))
        .collect();
    let first_entity = written.entity_count.saturating_sub(level.entities.len());
    let entities: Vec<Value> = level
        .entities
        .iter()
        .enumerate()
        .map(|(i, e)| {
            json!({
                "entity": first_entity.saturating_add(i),
                "style": e.style,
                "editor_flags": e.editor_flags,
                "group": e.group_id,
            })
        })
        .collect();
    let models: Vec<Value> = level
        .models
        .iter()
        .map(|m| {
            json!({
                "name": m.name,
                "id": m.id,
                "current_key_time": m.current_key_time,
                "transform": transform(&m.transform),
                "motion": m.motion.as_ref().map(motion),
            })
        })
        .collect();
    let groups: Vec<Value> = level
        .groups
        .iter()
        .map(|g| json!({ "name": g.name, "id": g.id, "visible": g.visible, "locked": g.locked, "color": g.color }))
        .collect();
    let value = json!({
        "format": FORMAT,
        "version": VERSION,
        "axes": "map axes: (x, y, z) of the old editor became (x, -z, y)",
        "source": {
            "version": level.version.to_string(),
            "texture_lib": level.texture_lib,
            "headers_dir": level.headers_dir,
            "variant_paths": level.variant_paths,
        },
        "brushes": brushes,
        "entities": entities,
        "models": models,
        "groups": groups,
        "sky_used": level.sky.faces.iter().map(|(used, _)| *used).collect::<Vec<_>>(),
        "compile": level.compile,
        "draw_scale": level.draw_scale,
        "lightmap_scale": level.lightmap_scale,
    });
    let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
    text.push('\n');
    text
}
