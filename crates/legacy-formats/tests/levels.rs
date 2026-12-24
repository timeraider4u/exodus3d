//! Compiled levels (spec 4) read back from files the writers make.

use legacy_formats::bsp::{Child, Level, surface};
use legacy_formats::motion::{RotationInterpolation, TranslationInterpolation};
use legacy_formats::writers;

#[test]
fn reads_a_small_level() {
    let level = Level::parse(&writers::level(None)).unwrap();
    assert_eq!(level.build_time[0], 1999);
    assert_eq!(level.models.len(), 2);
    assert_eq!(level.models[1].origin, [0.0, 0.0, 32.0]);
    // FN-003: first cluster −1 with count 0 is read as no clusters.
    assert_eq!(level.models[1].clusters, (0, 0));
    assert_eq!(level.nodes[0].children, [Child::Leaf(0), Child::Leaf(0)]);
    let floor = &level.faces[0];
    assert_eq!(floor.styles, vec![0]);
    assert_eq!(floor.lightmap.unwrap().width, 5);
    assert!(level.faces[1].lightmap.is_none());
    assert_eq!(level.face_vertices(floor).unwrap()[1], [64.0, 0.0, -64.0]);
    assert_eq!(level.face_colors(floor).unwrap(), &[[255.0; 3]; 4]);
    let mut beyond = floor.clone();
    beyond.vertices = (6, 4);
    assert_eq!(level.face_colors(&beyond), None);
    assert_eq!(level.face_vertices(&beyond), None);
    assert_eq!(level.surfaces[1].flags, surface::TRANSPARENT);
    assert_eq!(level.textures[0].name, "floor");
    assert_eq!(level.entities.len(), 5);
    assert_eq!(level.entities[2].get("LIGHT"), Some("200"));
    assert_eq!(level.entities[1].class(), Some("%Model%"));
    assert_eq!(level.sky.textures, [None; 6]);

    // Index 255 is cut out only when asked (spec 4.11).
    let opaque = level.texture_rgba(0, false).unwrap();
    let cut = level.texture_rgba(0, true).unwrap();
    // Pixel 0 is index 255, pixel 1 index 1.
    assert_eq!(&opaque.pixels()[..8], &[0, 0, 0, 255, 0, 200, 0, 255]);
    assert_eq!(cut.pixels()[3], 0);
    assert!(opaque.is_opaque());

    let motions = level.model_motions().unwrap();
    assert_eq!(motions.len(), 1);
    assert_eq!(motions[0].model, 1);
    let path = &motions[0].motion.paths[0];
    let t = path.translation.as_ref().unwrap();
    assert_eq!(t.interpolation, TranslationInterpolation::Hermite);
    assert_eq!(t.values[1], [0.0, 64.0, 0.0]);
    let r = path.rotation.as_ref().unwrap();
    assert_eq!(r.interpolation, RotationInterpolation::Slerp);
    // Storage bit 1: first time 0, step 2 (spec 5.10).
    assert_eq!(r.times, vec![0.0, 2.0]);
}

/// Sets the little-endian i32 at `at`.
fn put(data: &mut [u8], at: usize, value: i32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The position of the first element of chunk `kind`.
fn chunk_start(data: &[u8], kind: i32) -> usize {
    let mut p = 0;
    loop {
        let read = |at: usize| i32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let (k, size, count) = (read(p), read(p + 4), read(p + 8));
        if k == kind {
            return p + 12;
        }
        assert_ne!(k, 0xFFFF, "no chunk {kind}");
        p += 12 + (size * count) as usize;
    }
}

#[test]
fn bad_indices_are_errors_with_a_reason() {
    let good = writers::level(None);
    let cases: [(i32, usize, i32, &str); 6] = [
        (11, 8, 7, "plane 7 does not exist"),
        (11, 16, 9, "surface 9 does not exist"),
        (11, 20, 70, "lightmap outside the light data"),
        (13, 0, 99, "vertex 99 does not exist"),
        (18, 44, 1000, "pixels outside the pixel data"),
        (2, 0, 5, "child node 5 does not exist"),
    ];
    for (kind, offset, value, reason) in cases {
        let mut bad = good.clone();
        put(&mut bad, chunk_start(&good, kind) + offset, value);
        let error = Level::parse(&bad).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn structure_errors_are_reported() {
    let good = writers::level(None);
    // A wrong element size (spec 4.2).
    let mut bad = good.clone();
    put(&mut bad, chunk_start(&good, 10) - 8, 24);
    assert!(
        Level::parse(&bad)
            .unwrap_err()
            .to_string()
            .contains("element size 24")
    );
    // A wrong version (spec 4.4).
    let mut bad = good.clone();
    put(&mut bad, 12 + 8, 14);
    assert!(
        Level::parse(&bad)
            .unwrap_err()
            .to_string()
            .contains("version 14")
    );
    // Bytes after the end chunk are counted, not an error.
    let mut long = good.clone();
    long.extend([0; 3]);
    assert_eq!(Level::parse(&long).unwrap().trailing_bytes, 3);
    // Unreadable motions fail only the motions.
    let level = Level::parse(&writers::level(Some("Genesis_Motion_File\nNumMotions 2\n"))).unwrap();
    assert!(level.model_motions().is_err());
}
