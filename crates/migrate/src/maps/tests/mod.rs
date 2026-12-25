//! Unit tests of the map conversion.

use legacy_formats::DecodeNotes;
use legacy_formats::actor::Transform;
use legacy_formats::editable::{
    Brush, BrushKind, EditableLevel, Entity, Face, Model, Sky, TexInfo, Version, brush_flags,
};
use legacy_formats::motion::{KeyList, Motion, Path, TranslationInterpolation};

use super::csg::{FaceRef, combine, subtract};
use super::geometry::{Plane, Solid};
use super::mapfile::{number, plane_points, quoted, texture_axes, to_map};
use super::{library_stem, write_map};

mod levels;

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// An axis-aligned box, faces clockwise from outside (spec 6.6a), in the
/// order +Y, −Y, +X, −X, +Z, −Z.
fn cube(name: &str, flags: u32, model_id: u32, lo: [f32; 3], hi: [f32; 3]) -> Brush {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let quads = [
        [[x1, y1, z0], [x1, y1, z1], [x0, y1, z1], [x0, y1, z0]],
        [[x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]],
        [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
        [[x0, y0, z1], [x0, y1, z1], [x1, y1, z1], [x1, y0, z1]],
        [[x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z0]],
    ];
    let faces = quads
        .iter()
        .map(|q| Face {
            flags: 512,
            light: 300,
            mipmap_bias: 1.0,
            translucency: 255.0,
            reflectivity: 1.0,
            points: q.to_vec(),
            texture: TexInfo {
                rotate: 0.0,
                shift: [4.0, 8.0],
                scale: [1.0, 2.0],
                name: name.into(),
            },
            light_scale: [1.0, 1.0],
            texture_lock: None,
        })
        .collect();
    Brush {
        name: name.into(),
        flags,
        model_id,
        group_id: 0,
        hull_size: 16.0,
        kind: BrushKind::Faces(faces),
    }
}

fn level(brushes: Vec<Brush>) -> EditableLevel {
    EditableLevel {
        version: Version(1, 31),
        texture_lib: ".\\gedit.txl".into(),
        headers_dir: String::new(),
        variant_paths: None,
        brushes,
        entities: Vec::new(),
        models: Vec::new(),
        groups: Vec::new(),
        sky: Sky {
            faces: ["l", "r", "t", "b", "f", "k"].map(|s| (s != "b", s.to_owned())),
            axis: [0.0, 1.0, 0.0],
            speed: 5.0,
            scale: 1.0,
        },
        compile: vec![("Vis".into(), "1".into())],
        draw_scale: 1.0,
        lightmap_scale: 3.0,
        notes: DecodeNotes::default(),
    }
}

fn volume(solid: &Solid<FaceRef>) -> f64 {
    let (lo, hi) = solid.bounds().unwrap();
    (hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2])
}

#[test]
fn numbers_names_and_quotes() {
    assert_eq!(number(1.0), "1");
    assert_eq!(number(-0.0000001), "0");
    assert_eq!(number(671.999878), "671.999878");
    assert_eq!(number(0.5), "0.5");
    assert_eq!(quoted("a\"b"), ("\"a\\\"b\"".to_owned(), false));
    assert_eq!(quoted("x\ny\\"), ("\"x y\"".to_owned(), true));
    assert_eq!(library_stem(".\\levels\\gedit.txl"), "gedit");
    assert_eq!(library_stem("plain"), "plain");
    assert_eq!(to_map([1.0, 2.0, 3.0]), [1.0, -3.0, 2.0]);
}

#[test]
fn texture_axes_follow_spec_6_6a() {
    // Rotation 0: the table's axes with c = 1, s = 0.
    assert_eq!(
        texture_axes([1.0, 0.0, 0.0], 0.0),
        ([0.0, -0.0, 1.0], [0.0, -1.0, -0.0])
    );
    assert_eq!(
        texture_axes([0.0, -1.0, 0.0], 0.0),
        ([1.0, 0.0, -0.0], [0.0, 0.0, 1.0])
    );
    assert_eq!(
        texture_axes([0.0, 0.0, 1.0], 0.0),
        ([1.0, -0.0, 0.0], [-0.0, -1.0, 0.0])
    );
    // Ties: |ny| = |nz| > |nx| picks Y; |nx| = |nz| picks X.
    let (u, _) = texture_axes([0.0, 0.7, 0.7], 0.0);
    assert_eq!(u, [1.0, 0.0, -0.0]);
    let (u, _) = texture_axes([0.7, 0.0, 0.7], 0.0);
    assert_eq!(u, [0.0, -0.0, 1.0]);
    // 90 degrees on the Z axis: c = 0, s = −1.
    let (u, v) = texture_axes([0.0, 0.0, -1.0], 90.0);
    assert!((u[1] + 1.0).abs() < 1e-12 && u[0].abs() < 1e-12);
    assert!((v[0] + 1.0).abs() < 1e-12);
}

#[test]
fn plane_points_face_outward_in_map_axes() {
    // A face at y = 5 facing +Y (old axes) becomes z = 5 facing +Z.
    let polygon = [
        [1.0, 5.0, 0.0],
        [1.0, 5.0, 1.0],
        [0.0, 5.0, 1.0],
        [0.0, 5.0, 0.0],
    ];
    let plane = Plane::from_points(polygon[0], polygon[1], polygon[2]).unwrap();
    for order in [polygon.to_vec(), polygon.iter().rev().copied().collect()] {
        let [p1, p2, p3] = plane_points(&order, &plane).unwrap();
        let n = super::geometry::cross(super::geometry::sub(p3, p1), super::geometry::sub(p2, p1));
        assert!(
            n[2] > 0.0 && n[0].abs() < 1e-9 && n[1].abs() < 1e-9,
            "{n:?}"
        );
        assert!((p1[2] - 5.0).abs() < 1e-9);
    }
    assert!(plane_points(&[], &plane).is_none());
    assert!(plane_points(&[[0.0; 3]; 3], &plane).is_none());
}

#[test]
fn subtract_keeps_the_outside() {
    let simple = [
        cube("a", 1, 0, [0.0; 3], [16.0; 3]),
        cube("cut", 128, 0, [8.0; 3], [24.0; 3]),
    ];
    let mut notes = DecodeNotes::default();
    let a = super::csg::solid_of(0, &simple[0], [0.0; 3], &mut notes).unwrap();
    let cut = super::csg::solid_of(1, &simple[1], [0.0; 3], &mut notes).unwrap();
    let parts = subtract(&a, &cut);
    let total: f64 = parts.iter().map(volume).sum();
    assert!((total - (4096.0 - 512.0)).abs() < 1e-6, "{total}");
    // Faces made by the cut come from the cutter.
    assert!(
        parts
            .iter()
            .any(|p| p.faces.iter().any(|(_, f)| f.brush == 1))
    );
    // A cutter that does not touch, or only touches a face, leaves it whole.
    let far = super::csg::solid_of(
        1,
        &cube("far", 128, 0, [16.0; 3], [32.0; 3]),
        [0.0; 3],
        &mut notes,
    )
    .unwrap();
    assert_eq!(subtract(&a, &far), vec![a.clone()]);
    let beside = super::csg::solid_of(
        1,
        &cube("b", 128, 0, [16.0, 0.0, 0.0], [32.0, 16.0, 16.0]),
        [0.0; 3],
        &mut notes,
    )
    .unwrap();
    assert_eq!(subtract(&a, &beside), vec![a]);
}

#[test]
fn combine_follows_spec_6_6() {
    let hollow = Brush {
        name: "shell".into(),
        flags: brush_flags::SOLID | brush_flags::HOLLOW,
        model_id: 0,
        group_id: 0,
        hull_size: 16.0,
        kind: BrushKind::Group(vec![
            cube("outer", 1025, 0, [0.0; 3], [64.0; 3]),
            cube("inner", 145, 0, [16.0; 3], [48.0; 3]),
        ]),
    };
    let lvl = level(vec![
        cube("before", 1, 0, [100.0; 3], [116.0; 3]),
        cube("model", 1, 1, [100.0; 3], [116.0; 3]),
        hollow,
        // Cuts "before" but not "after", nor the model's brush, nor the
        // inside of the shell (already empty).
        cube("cut", 128, 0, [108.0; 3], [124.0; 3]),
        cube("after", 1, 0, [100.0; 3], [116.0; 3]),
        cube("nothing", 128, 0, [500.0; 3], [501.0; 3]),
    ]);
    let simple = lvl.simple_brushes();
    let mut notes = DecodeNotes::default();
    let pieces = combine(&simple, |_| [0.0; 3], &mut notes);
    let volume_of = |source: usize| -> f64 {
        pieces
            .iter()
            .filter(|p| p.source == source)
            .map(|p| volume(&p.solid))
            .sum()
    };
    assert!((volume_of(0) - (4096.0 - 512.0)).abs() < 1e-6);
    assert!((volume_of(1) - 4096.0).abs() < 1e-6);
    assert!((volume_of(2) - (262_144.0 - 32_768.0)).abs() < 1e-3);
    assert!((volume_of(5) - 4096.0).abs() < 1e-6);
    assert_eq!(
        notes.dropped,
        vec!["1 subtract brushes that cut nothing".to_owned()]
    );
    // A shift moves the solids.
    let moved = combine(&simple[..1], |_| [0.0, 10.0, 0.0], &mut notes);
    assert_eq!(moved[0].solid.bounds().unwrap().0, [100.0, 110.0, 100.0]);
}

#[test]
fn degenerate_brushes_are_reported() {
    let mut flat = cube("flat", 1, 0, [0.0; 3], [16.0; 3]);
    if let BrushKind::Faces(faces) = &mut flat.kind {
        faces[0].points = vec![[0.0; 3], [1.0; 3], [2.0; 3]];
        faces[1].points.truncate(1);
    }
    let empty = cube("empty", 1, 0, [0.0; 3], [0.0, 16.0, 16.0]);
    let lvl = level(vec![flat, empty]);
    let mut notes = DecodeNotes::default();
    let pieces = combine(&lvl.simple_brushes(), |_| [0.0; 3], &mut notes);
    assert!(pieces.is_empty());
    let w = notes.warnings.join("\n");
    assert!(w.contains("face 0 has no plane"), "{w}");
    assert!(w.contains("face 1 has no plane"), "{w}");
    assert!(w.contains("\"empty\" encloses no volume"), "{w}");
}
