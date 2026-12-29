//! Small hand-made levels for the build tests, and helpers to measure
//! what the build makes of them.

use brush::Level;
use brush::build::{BuildOptions, Built, build};
use brush::extras::{BrushExtras, Extras, FORMAT, FaceExtras, Source, VERSION, brush_flags};
use brush::map::{MapBrush, MapEntity, MapFace, MapFile};
use scene::glam::Vec3;
use scene::{Image, Primitive};

/// Square map units per square metre, at one centimetre per unit.
pub(crate) const UNITS2_PER_M2: f32 = 10_000.0;

/// An axis-aligned box brush from `lo` to `hi`, all faces with `texture`.
/// Each face's points give an outward normal by the `.map` rule.
pub(crate) fn cube(lo: [f64; 3], hi: [f64; 3], texture: &str) -> MapBrush {
    let [x1, y1, z1] = lo;
    let [x2, y2, z2] = hi;
    let points = [
        [[x1, y1, z1], [x1, y2, z1], [x1, y1, z2]],
        [[x2, y1, z1], [x2, y1, z2], [x2, y2, z1]],
        [[x1, y1, z1], [x1, y1, z2], [x2, y1, z1]],
        [[x1, y2, z1], [x2, y2, z1], [x1, y2, z2]],
        [[x1, y1, z1], [x2, y1, z1], [x1, y2, z1]],
        [[x1, y1, z2], [x1, y2, z2], [x2, y1, z2]],
    ];
    MapBrush {
        faces: points
            .into_iter()
            .map(|points| MapFace {
                points,
                texture: texture.to_owned(),
                u: [1.0, 0.0, 0.0],
                v: [0.0, -1.0, 0.0],
                shift: [0.0, 0.0],
                rotate: 0.0,
                scale: [1.0, 1.0],
            })
            .collect(),
    }
}

pub(crate) fn entity(pairs: &[(&str, &str)], brushes: Vec<MapBrush>) -> MapEntity {
    MapEntity {
        pairs: pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        brushes,
    }
}

/// A room 256 × 256 × 128 inside, with 16-unit walls; `skip` leaves out
/// one of floor, ceiling and the four walls.
pub(crate) fn room(skip: Option<usize>) -> Vec<MapBrush> {
    let (a, b) = (-16.0, 272.0);
    let parts = [
        cube([a, a, -16.0], [b, b, 0.0], "base/floor"),
        cube([a, a, 128.0], [b, b, 144.0], "base/ceiling"),
        cube([a, a, 0.0], [0.0, b, 128.0], "base/wall"),
        cube([256.0, a, 0.0], [b, b, 128.0], "base/wall"),
        cube([a, a, 0.0], [b, 0.0, 128.0], "base/wall"),
        cube([a, 256.0, 0.0], [b, b, 128.0], "base/wall"),
    ];
    parts
        .into_iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != skip)
        .map(|(_, b)| b)
        .collect()
}

pub(crate) fn level(world: Vec<MapBrush>, more: Vec<MapEntity>) -> Level {
    let mut entities = vec![
        entity(&[("classname", "worldspawn")], world),
        entity(
            &[("classname", "PlayerStart"), ("origin", "128 64 32")],
            Vec::new(),
        ),
        entity(
            &[
                ("classname", "light"),
                ("origin", "128 128 100"),
                ("light", "200"),
            ],
            Vec::new(),
        ),
    ];
    entities.extend(more);
    Level {
        map: MapFile {
            header: Vec::new(),
            entities,
        },
        extras: None,
    }
}

/// A side file giving each brush, in order, its flags; faces get
/// `face_flags` where given by (brush, face).
pub(crate) fn side(level: &Level, flags: &[u32], faces: &[(usize, usize, u32)]) -> Extras {
    let face = |f: u32| FaceExtras {
        flags: f,
        light: 0,
        mipmap_bias: 1.0,
        translucency: 0.0,
        reflectivity: 1.0,
        light_scale: [1.0, 1.0],
        cut_by: None,
    };
    let brushes = level
        .map
        .entities
        .iter()
        .enumerate()
        .flat_map(|(e, ent)| ent.brushes.iter().map(move |b| (e, b)))
        .enumerate()
        .map(|(i, (e, b))| BrushExtras {
            entity: e,
            source: i,
            name: String::new(),
            flags: flags.get(i).copied().unwrap_or(brush_flags::SOLID),
            flag_words: String::new(),
            group: 0,
            hull_size: 0.0,
            fingerprint: brush::extras::fingerprint_text(b.fingerprint()),
            faces: (0..b.faces.len())
                .map(|f| {
                    let extra = faces.iter().find(|x| x.0 == i && x.1 == f);
                    Some(face(extra.map_or(0, |x| x.2)))
                })
                .collect(),
        })
        .collect();
    Extras {
        format: FORMAT.to_owned(),
        version: VERSION,
        axes: String::new(),
        source: Source {
            version: String::new(),
            texture_lib: String::new(),
            headers_dir: String::new(),
            variant_paths: None,
        },
        brushes,
        entities: Vec::new(),
        models: Vec::new(),
        groups: Vec::new(),
        sky_used: vec![true; 6],
        compile: Vec::new(),
        draw_scale: 1.0,
        lightmap_scale: 1.0,
    }
}

pub(crate) fn texture(name: &str) -> Option<Image> {
    (name != "base/missing").then(|| Image {
        name: Some(name.to_owned()),
        width: 64,
        height: 32,
        rgba: vec![255; 64 * 32 * 4],
    })
}

pub(crate) fn run(level: &Level) -> Built {
    build(level, &mut texture, &BuildOptions::default())
}

/// Triangles of a primitive: corners and normal.
pub(crate) fn triangles(p: &Primitive) -> impl Iterator<Item = ([Vec3; 3], Vec3)> + '_ {
    p.indices.as_chunks::<3>().0.iter().map(|&[a, b, c]| {
        let at = |i: u32| Vec3::from_array(p.positions[i as usize]);
        (
            [at(a), at(b), at(c)],
            Vec3::from_array(p.normals[a as usize]),
        )
    })
}

/// Drawn area of the world mesh in square map units, each face side once.
pub(crate) fn world_area(built: &Built) -> f32 {
    let mesh = built.scene.nodes[0].mesh.expect("the world has a mesh");
    built.scene.meshes[mesh]
        .primitives
        .iter()
        .flat_map(triangles)
        .map(|([a, b, c], _)| (b - a).cross(c - a).length() * 0.5)
        .sum::<f32>()
        * UNITS2_PER_M2
}
