//! Writes editable levels (spec 6) from the reader's types, for tests.

use std::fmt::Write as _;

use crate::actor::Transform;
use crate::editable::{Brush, BrushKind, EditableLevel, Face, Version};

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn floats(values: &[f32]) -> String {
    values
        .iter()
        .map(|v| format!("{v:.6}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn transform(t: &Transform) -> String {
    let mut all: Vec<f32> = t.rotation.iter().flatten().copied().collect();
    all.extend(t.translation);
    floats(&all)
}

fn brush_list(out: &mut String, brushes: &[Brush], version: Version) {
    let _ = writeln!(out, "Brushlist {}", brushes.len());
    for b in brushes {
        let _ = writeln!(out, "Brush {}", quote(&b.name));
        let _ = writeln!(
            out,
            "\tFlags {}\n\tModelId {}\n\tGroupId {}",
            b.flags, b.model_id, b.group_id
        );
        let _ = writeln!(out, "\tHullSize {:.6}", b.hull_size);
        match &b.kind {
            BrushKind::Group(children) => {
                out.push_str("\tType 1\n");
                brush_list(out, children, version);
            }
            BrushKind::Faces(faces) => {
                let _ = writeln!(out, "\tType 2\n\tBrushFaces {}", faces.len());
                for f in faces {
                    face(out, f, version);
                }
            }
        }
    }
}

fn face(out: &mut String, f: &Face, version: Version) {
    let _ = writeln!(
        out,
        "\t\tNumPoints {}\n\t\tFlags {}\n\t\tLight {}",
        f.points.len(),
        f.flags,
        f.light
    );
    let _ = writeln!(
        out,
        "\t\tMipMapBias {:.6}\n\t\tTranslucency {:.6}\n\t\tReflectivity {:.6}",
        f.mipmap_bias, f.translucency, f.reflectivity
    );
    for p in &f.points {
        let _ = writeln!(out, "\t\t\tVec3d {}", floats(p));
    }
    let t = &f.texture;
    let _ = writeln!(
        out,
        "\t\t\tTexInfo Rotate {} Shift {} {} Scale {:.6} {:.6} Name {}",
        t.rotate,
        t.shift[0],
        t.shift[1],
        t.scale[0],
        t.scale[1],
        quote(&t.name)
    );
    let _ = writeln!(out, "\t\tLightScale {}", floats(&f.light_scale));
    if version >= Version(1, 32) {
        let (lock, pos) = f.texture_lock.unwrap_or((
            Transform {
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                translation: [0.0; 3],
            },
            [0.0; 3],
        ));
        let _ = writeln!(
            out,
            "\t\tTransform {}\n\t\tPos {}",
            transform(&lock),
            floats(&pos)
        );
    }
}

/// The text of `level`. Every model with a motion gets `motion_text`, a
/// text motion (spec 5.6); the parsed motion in `level` is not written.
#[must_use]
pub fn editable(level: &EditableLevel, motion_text: &str) -> String {
    let v = level.version;
    let mut out = format!("3dtVersion {v}\nTextureLib {}\n", quote(&level.texture_lib));
    if v >= Version(1, 31) {
        let _ = writeln!(out, "HeadersDir {}", quote(&level.headers_dir));
    }
    if let Some((actors, pawn)) = &level.variant_paths {
        let _ = writeln!(out, "ActorsDir {}\nPawnIni {}", quote(actors), quote(pawn));
    }
    let _ = writeln!(
        out,
        "NumEntities {}\nNumModels {}\nNumGroups {}",
        level.entities.len(),
        level.models.len(),
        level.groups.len()
    );
    brush_list(&mut out, &level.brushes, v);
    entity_list(&mut out, level);
    models_and_groups(&mut out, level, motion_text);
    out.push_str("Sky\n");
    for (used, name) in &level.sky.faces {
        let _ = writeln!(out, "{} {}", u8::from(*used), quote(name));
    }
    let _ = writeln!(
        out,
        "Axis {}\nSpeed {:.6}",
        floats(&level.sky.axis),
        level.sky.speed
    );
    if v >= Version(1, 28) {
        let _ = writeln!(out, "Scale {:.6}", level.sky.scale);
    }
    out.push_str("CompileInfo\n");
    for (k, val) in &level.compile {
        let val = if k == "Filename" {
            quote(val)
        } else {
            val.clone()
        };
        let _ = writeln!(out, "{k} {val}");
    }
    out.push_str("ShowGroups 0\nEntityVis 1\n\"light\" 1\nGrid 1\nTemplatePos 0 0 0\n");
    let _ = writeln!(
        out,
        "DrawScale {:.6}\nLightmapScale {:.6}",
        level.draw_scale, level.lightmap_scale
    );
    out
}

/// The entity list (spec 6.7).
fn entity_list(out: &mut String, level: &EditableLevel) {
    let _ = writeln!(
        out,
        "Class CEntList\nEntCount {}\nCurEnt 0",
        level.entities.len()
    );
    for e in &level.entities {
        let _ = writeln!(out, "CEntity\neStyle {}", e.style);
        let _ = writeln!(out, "eOrigin {} 2", floats(&e.origin));
        let _ = writeln!(
            out,
            "eFlags {}\neGroup {}\nePairCount {}",
            e.editor_flags,
            e.group_id,
            e.pairs.len()
        );
        for (k, val) in &e.pairs {
            let _ = writeln!(out, "Key {k} Value {}", quote(val));
        }
        out.push_str("End CEntity\n");
    }
}

/// The models (spec 6.8), each with `motion_text` if it has a motion, and
/// the groups (spec 6.9).
fn models_and_groups(out: &mut String, level: &EditableLevel, motion_text: &str) {
    for m in &level.models {
        let _ = writeln!(out, "Model {}\n\tModelId {}", quote(&m.name), m.id);
        let _ = writeln!(
            out,
            "\tCurrentKeyTime {:.6}\n\tTransform",
            m.current_key_time
        );
        let _ = writeln!(out, "{} ", transform(&m.transform));
        if m.motion.is_some() {
            let _ = writeln!(out, "\tMotion 1\n{motion_text}");
        } else {
            out.push_str("\tMotion 0\n");
        }
    }
    for g in &level.groups {
        let _ = writeln!(out, "Group {}\n\tGroupId {}", quote(&g.name), g.id);
        let _ = writeln!(
            out,
            "\tVisible {}\n\tLocked {}",
            u8::from(g.visible),
            u8::from(g.locked)
        );
        let _ = writeln!(out, "Color {}", floats(&g.color));
    }
}
