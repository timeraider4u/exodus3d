//! Actors and binary motions (spec 5), read back from the test writers and
//! damaged on purpose.

use legacy_formats::actor::{Actor, Body, Bone, Material, Normal, Transform, Triangle, Vertex};
use legacy_formats::motion::{
    Event, KeyList, Motion, Path, RotationInterpolation, TranslationInterpolation, name_checksum,
    parse_binary_motion,
};
use legacy_formats::writers::{self, Member};

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Two bones (a root and a child 10 units up), one textured triangle on
/// the root, one material with a bitmap.
fn body() -> Body {
    let vertex = |position, bone| Vertex {
        position,
        uv: [0.0, 1.0],
        level_mask: 1,
        bone,
    };
    Body {
        vertices: vec![
            vertex([0.0, 0.0, 0.0], 0),
            vertex([1.0, 0.0, 0.0], 0),
            vertex([0.0, 1.0, 0.0], 1),
        ],
        normals: vec![Normal {
            normal: [0.0, 0.0, 1.0],
            level_mask: 1,
            bone: 0,
        }],
        bones: vec![
            Bone {
                name: "ROOT".to_owned(),
                min: [0.0; 3],
                max: [1.0, 0.0, 0.0],
                attachment: Transform {
                    rotation: IDENTITY,
                    translation: [0.0; 3],
                },
                parent: None,
            },
            Bone {
                name: "TOP".to_owned(),
                min: [0.0, 1.0, 0.0],
                max: [0.0, 1.0, 0.0],
                attachment: Transform {
                    rotation: IDENTITY,
                    translation: [0.0, 10.0, 0.0],
                },
                parent: Some(0),
            },
        ],
        materials: vec![Material {
            name: "Skin".to_owned(),
            has_bitmap: true,
            color: [255.0, 128.0, 0.0],
        }],
        levels: vec![vec![Triangle {
            vertices: [0, 1, 2],
            normals: [0, 0, 0],
            material: 0,
        }]],
        bitmaps: vec![(0, writers::bmp(1, 1, 24, &[], &[30, 20, 10], false))],
    }
}

fn motion() -> Motion {
    Motion {
        name: "Wave".to_owned(),
        maintain_names: true,
        name_checksum: name_checksum(&["TOP".to_owned(), "ROOT".to_owned()]),
        bone_names: Some(vec!["TOP".to_owned(), "ROOT".to_owned()]),
        events: vec![
            Event {
                time: 0.0,
                text: "step".to_owned(),
            },
            Event {
                time: 0.5,
                text: "".to_owned(),
            },
        ],
        paths: vec![
            Path {
                rotation: Some(KeyList {
                    interpolation: RotationInterpolation::Slerp,
                    looped: false,
                    times: vec![0.0, 1.0],
                    values: vec![[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                }),
                translation: Some(KeyList {
                    interpolation: TranslationInterpolation::Hermite,
                    looped: true,
                    times: vec![0.0, 0.5, 1.0],
                    values: vec![[0.0; 3], [1.0, 2.0, 3.0], [0.0; 3]],
                }),
            },
            Path::default(),
        ],
    }
}

fn error(data: &[u8]) -> String {
    Actor::parse(data).unwrap_err().to_string()
}

#[test]
fn an_actor_reads_back_as_written() {
    let body = body();
    let motions = [motion(), motion()];
    let actor = Actor::parse(&writers::actor(Some(&body), &motions)).unwrap();
    assert_eq!(actor.body.as_ref(), Some(&body));
    assert_eq!(actor.motions, motions);
    assert!(actor.notes.is_empty());
    assert_eq!(
        actor.body.unwrap().bitmap(0),
        Some(body.bitmaps[0].1.as_slice())
    );
    assert_eq!(body.bitmap(1), None);

    let bare = Actor::parse(&writers::actor(None, &[])).unwrap();
    assert!(bare.body.is_none() && bare.motions.is_empty());
}

#[test]
fn the_name_checksum_follows_the_spec_example() {
    // Spec 5.7: "FixedPath" sums to 893, times 3.
    assert_eq!(name_checksum(&["FixedPath".to_owned()]), 2679);
    assert_eq!(name_checksum(&[]), 0);
    // Characters count as signed bytes: é is 0xE9, so −23.
    assert_eq!(name_checksum(&["é".to_owned()]), -69);
}

#[test]
fn a_masked_actor_is_read() {
    let header = writers::actor(None, &[]);
    let plain = Actor::parse(&header).unwrap();
    let mut h = Vec::new();
    h.extend(b"ACTR");
    h.extend(0xF1u32.to_le_bytes());
    h.extend(0i32.to_le_bytes());
    h.extend(0i32.to_le_bytes());
    let masked = writers::container(
        &[Member {
            name: "Header",
            data: &h,
        }],
        Some(0x5A),
    );
    assert_eq!(Actor::parse(&masked).unwrap(), plain);
}

/// A container with these members, `/` making folders.
fn members(list: &[(&str, &[u8])]) -> Vec<u8> {
    let m: Vec<Member<'_>> = list
        .iter()
        .map(|(name, data)| Member { name, data })
        .collect();
    writers::container_with_folders(&m, None)
}

fn header(has_body: i32, motions: i32) -> Vec<u8> {
    let mut h = Vec::new();
    h.extend(b"ACTR");
    h.extend(0xF1u32.to_le_bytes());
    h.extend(has_body.to_le_bytes());
    h.extend(motions.to_le_bytes());
    h
}

#[test]
fn header_problems_are_errors_or_notes() {
    let body_bytes = writers::body_container(&body());
    let motion_bytes = writers::binary_motion(&motion());
    assert!(error(&members(&[("Other", b"x")])).contains("\"Header\" member is missing"));
    let mut bad = header(0, 0);
    bad[0] = b'X';
    assert!(error(&members(&[("Header", &bad)])).contains("ACTR"));
    let mut bad = header(0, 0);
    bad[4] = 0xF0;
    assert!(error(&members(&[("Header", &bad)])).contains("version 0xF0"));
    assert!(error(&members(&[("Header", &header(2, 0))])).contains("has-body flag 2"));
    assert!(error(&members(&[("Header", &header(0, -1))])).contains("motion count -1"));
    let mut long = header(0, 0);
    long.push(0);
    assert!(error(&members(&[("Header", &long)])).contains("1 bytes after the header"));
    assert!(error(&members(&[("Header", &header(1, 0))])).contains("\"Body\" is missing"));
    assert!(error(&members(&[("Header", &header(0, 1))])).contains("\"Motions\\0\" is missing"));

    let ignored = Actor::parse(&members(&[
        ("Header", &header(0, 1)),
        ("Body", &body_bytes),
        ("Motions/0", &motion_bytes),
        ("Motions/1", &motion_bytes),
    ]))
    .unwrap();
    assert!(ignored.body.is_none());
    assert_eq!(ignored.motions.len(), 1);
    let notes = ignored.notes.warnings.join("\n");
    assert!(
        notes.contains("\"Body\" member that the header does not name"),
        "{notes}"
    );
    assert!(notes.contains("1 members of \"Motions\""), "{notes}");

    let mut trailing = members(&[("Header", &header(0, 0))]);
    trailing.extend(b"tail");
    let read = Actor::parse(&trailing).unwrap();
    assert!(read.notes.warnings[0].contains("4 bytes after"));

    let broken = error(&members(&[
        ("Header", &header(0, 1)),
        ("Motions/0", b"MTNB"),
    ]));
    assert!(broken.contains("member \"Motions\\0\""), "{broken}");
}

#[test]
fn body_container_problems_are_errors() {
    let geometry = writers::geometry(&body());
    let with = |list: &[(&str, &[u8])]| {
        let b = members(list);
        error(&members(&[("Header", &header(1, 0)), ("Body", &b)]))
    };
    assert!(with(&[("Other", b"x")]).contains("\"Geometry\" member is missing"));
    assert!(
        with(&[("Geometry", &geometry), ("Bitmaps/zero", b"BM")]).contains("not a material number")
    );
    assert!(with(&[("Geometry", b"BOD^")]).contains("member \"Geometry\""));
    // Members outside "Bitmaps" are ignored.
    let b = members(&[("Geometry", &geometry), ("Notes/a", b"x")]);
    let a = Actor::parse(&members(&[("Header", &header(1, 0)), ("Body", &b)])).unwrap();
    assert!(a.body.unwrap().bitmaps.is_empty());
}

/// The geometry of `body()` changed by `damage`, read alone.
fn geometry_error(damage: impl Fn(&mut Body)) -> String {
    let mut b = body();
    damage(&mut b);
    Body::parse_geometry(&writers::geometry(&b))
        .unwrap_err()
        .to_string()
}

#[test]
fn geometry_problems_are_errors() {
    assert!(geometry_error(|b| b.bones[0].parent = Some(1)).contains("bone 0: its parent"));
    assert!(geometry_error(|b| b.vertices[0].bone = 2).contains("vertex 0: its bone"));
    assert!(geometry_error(|b| b.normals[0].bone = 9).contains("normal 0: its bone"));
    assert!(geometry_error(|b| b.levels[0][0].vertices[1] = 3).contains("triangle 0"));
    assert!(geometry_error(|b| b.levels[0][0].normals[2] = 1).contains("triangle 0"));
    assert!(geometry_error(|b| b.levels[0][0].material = 1).contains("triangle 0"));
    assert!(geometry_error(|b| b.levels.clear()).contains("0 detail levels"));
    assert!(geometry_error(|b| b.levels = vec![Vec::new(); 5]).contains("5 detail levels"));
    assert!(geometry_error(|b| b.vertices[1].position[0] = f32::NAN).contains("vertices 1"));

    let good = writers::geometry(&body());
    let fail = |bytes: &[u8]| Body::parse_geometry(bytes).unwrap_err().to_string();
    let mut bad = good.clone();
    bad[3] = b'X';
    assert!(fail(&bad).contains("BOD^"));
    let mut bad = good.clone();
    bad[4] = 0xF0;
    assert!(fail(&bad).contains("version 0xF0"));
    let mut long = good.clone();
    long.push(0);
    assert!(fail(&long).contains("1 bytes after the last triangle list"));
    // Vertex count 0xF000 is above the spec limit.
    let mut bad = good.clone();
    bad[32..34].copy_from_slice(&0xF000u16.to_le_bytes());
    assert!(fail(&bad).contains("more than 61439"));
    let mut bad = good.clone();
    bad[32..34].copy_from_slice(&0x1000u16.to_le_bytes());
    assert!(fail(&bad).contains("cannot fit"));
    // A triangle count far beyond the bytes left.
    let mut bad = good.clone();
    let at = bad.len() - 14 - 4;
    bad[at..at + 4].copy_from_slice(&1000u32.to_le_bytes());
    assert!(fail(&bad).contains("1000 triangles cannot fit"));
    // A name list with too few names.
    let mut b = body();
    b.bones.truncate(1);
    b.vertices.truncate(2);
    let short = writers::geometry(&b);
    let names = writers::string_list(&["ROOT"]);
    let two = writers::string_list(&["ROOT", "TOP"]);
    let start = short
        .windows(names.len())
        .position(|w| w == names.as_slice())
        .unwrap();
    let mut bad = short[..start].to_vec();
    bad.extend(&two);
    bad.extend(&short[start + names.len()..]);
    assert!(fail(&bad).contains("2 bone names for 1 bones"));
}

#[test]
fn string_list_problems_are_errors() {
    let wrap = |list: Vec<u8>| {
        let mut m = writers::binary_motion(&Motion {
            bone_names: Some(vec!["A".to_owned()]),
            paths: vec![Path::default()],
            events: Vec::new(),
            ..motion()
        });
        let good = writers::string_list(&["A"]);
        let at = m
            .windows(good.len())
            .position(|w| w == good.as_slice())
            .unwrap();
        m.splice(at..at + good.len(), list);
        parse_binary_motion(&m).unwrap_err().to_string()
    };
    let mut outside = writers::string_list(&["A"]);
    outside[12..16].copy_from_slice(&40u32.to_le_bytes());
    assert!(wrap(outside).contains("string 0 lies outside"));
    let mut unterminated = writers::string_list(&["A"]);
    unterminated.pop();
    let size = unterminated.len() - 12;
    unterminated[8..12].copy_from_slice(&(size as u32).to_le_bytes());
    assert!(wrap(unterminated).contains("string 0 lies outside"));
    let long = "x".repeat(255);
    assert!(wrap(writers::string_list(&[&long])).contains("longer than 254"));
    let two = writers::string_list(&["A", "B"]);
    assert!(wrap(two).contains("2 bone names for 1 paths"));
}

#[test]
fn motion_problems_are_errors() {
    let good = writers::binary_motion(&motion());
    let fail = |bytes: &[u8]| parse_binary_motion(bytes).unwrap_err().to_string();
    let mut bad = good.clone();
    bad[0] = b'X';
    assert!(fail(&bad).contains("MTNB"));
    let mut bad = good.clone();
    bad[4] = 0xF1;
    assert!(fail(&bad).contains("version 0xF1"));
    let mut bad = good.clone();
    bad[11] = 1;
    assert!(fail(&bad).contains("blended motions"));
    let mut bad = good.clone();
    bad[11] = 7;
    assert!(fail(&bad).contains("node type 7"));
    let mut bad = good.clone();
    bad[12 + 4] = b'X'; // the name's terminating zero
    assert!(fail(&bad).contains("not zero-terminated"));
    let mut long = good.clone();
    long.push(0);
    assert!(fail(&long).contains("1 bytes after the motion"));
    // Flags beyond bits 0 and 1.
    let flags_at = 12 + 5 + 8;
    let mut bad = good.clone();
    bad[flags_at] |= 4;
    assert!(fail(&bad).contains("motion flags"));
    let mut bad = good.clone();
    bad[12 + 5..12 + 9].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(fail(&bad).contains("count -1"));
    let mut bad = good.clone();
    bad[12 + 5..12 + 9].copy_from_slice(&100_000i32.to_le_bytes());
    assert!(fail(&bad).contains("cannot fit"));

    // An empty motion (node type 0) stores nothing after its name.
    let mut empty = good[..12 + 5].to_vec();
    empty[11] = 0;
    let read = parse_binary_motion(&empty).unwrap();
    assert_eq!(read.name, "Wave");
    assert!(read.paths.is_empty());
    let mut unnamed = good[..12].to_vec();
    unnamed[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(parse_binary_motion(&unnamed).unwrap().name, "");
}

/// The motion with one bare path whose bytes are `path`.
fn with_path(path: &[u8]) -> Result<Motion, String> {
    let mut m = Vec::new();
    m.extend(b"MTNB");
    m.extend(0xF0u32.to_le_bytes());
    m.extend((2u32 << 24).to_le_bytes());
    m.extend(1i32.to_le_bytes());
    m.extend(0i32.to_le_bytes());
    m.extend(0u32.to_le_bytes());
    m.extend(path);
    parse_binary_motion(&m).map_err(|e| e.to_string())
}

fn block(packed: u32, count: u32, floats: &[f32]) -> Vec<u8> {
    let mut rest = packed.to_le_bytes().to_vec();
    rest.extend(count.to_le_bytes());
    for f in floats {
        rest.extend(f.to_le_bytes());
    }
    let mut out = (rest.len() as i32).to_le_bytes().to_vec();
    out.extend(rest);
    out
}

#[test]
fn hinge_and_evenly_spaced_keys_are_read() {
    // Rotation only (bit 0), slerp: storage 3 = hinge and even times.
    let mut path = (0x1001_0000u32 | 1 | (4 << 2)).to_le_bytes().to_vec();
    let half_turn = std::f32::consts::PI;
    path.extend(block(
        (1 << 16) | (3 << 8),
        2,
        &[1.0, 0.5, 0.0, 0.0, 1.0, 0.0, half_turn],
    ));
    let m = with_path(&path).unwrap();
    let keys = m.paths[0].rotation.as_ref().unwrap();
    assert_eq!(keys.times, vec![1.0, 1.5]);
    assert_eq!(keys.values[0], [1.0, 0.0, 0.0, 0.0]);
    let [w, x, y, z] = keys.values[1];
    assert!(w.abs() < 1e-6 && x == 0.0 && y == 0.0 && (z - 1.0).abs() < 1e-6);
    assert!(m.paths[0].translation.is_none());

    // Translation only (bit 1), looped linear, times stored.
    let mut path = (0x1001_0000u32 | 2).to_le_bytes().to_vec();
    path.extend(block(1, 2, &[0.0, 2.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
    let m = with_path(&path).unwrap();
    let keys = m.paths[0].translation.as_ref().unwrap();
    assert!(keys.looped);
    assert_eq!(keys.interpolation, TranslationInterpolation::Linear);
    assert_eq!(keys.values, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
}

#[test]
fn path_and_key_block_problems_are_errors() {
    let bare = |header: u32, extra: &[u8]| {
        let mut p = header.to_le_bytes().to_vec();
        p.extend(extra);
        with_path(&p).unwrap_err()
    };
    assert!(bare(0x1002_0000, &[]).contains("path header"));
    let t = 0x1001_0000u32 | 2;
    let r = 0x1001_0000u32 | 1;
    assert!(bare(t, &block(3 << 16, 0, &[])).contains("translation interpolation 3"));
    assert!(bare(r, &block(3 << 16, 0, &[])).contains("rotation interpolation 3"));
    assert!(bare(t, &block(0, 2, &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])).contains("backwards"));
    assert!(bare(t, &block(0, 1, &[0.0, 0.0, 0.0, 0.0, 9.0])).contains("end 4 bytes earlier"));
    assert!(bare(t, &block(0, 1, &[0.0, f32::INFINITY, 0.0, 0.0])).contains("not a finite"));
    let mut negative = (-4i32).to_le_bytes().to_vec();
    negative.extend([0; 8]);
    assert!(bare(t, &negative).contains("key block size -4"));
}

#[test]
fn event_problems_are_errors() {
    let good = writers::binary_motion(&motion());
    let fail = |bytes: &[u8]| parse_binary_motion(bytes).unwrap_err().to_string();
    let at = good.windows(4).position(|w| w == b"TKEB").unwrap();
    // Text "step\0\0" is 6 bytes; then the count and the record size.
    let count_at = at + 12 + 6;
    let mut bad = good.clone();
    bad[count_at + 4] = 9;
    assert!(fail(&bad).contains("record size 9"));
    let mut bad = good.clone();
    bad[at + 4] = 0;
    assert!(fail(&bad).contains("version 0x0"));
    // The second event's text offset beyond the text.
    let mut bad = good.clone();
    let second = count_at + 8 + 8 + 4;
    bad[second..second + 4].copy_from_slice(&99u32.to_le_bytes());
    assert!(fail(&bad).contains("event 1 text"));
    // Event times out of order.
    let mut bad = good.clone();
    bad[count_at + 8..count_at + 12].copy_from_slice(&1.0f32.to_le_bytes());
    assert!(fail(&bad).contains("event times go backwards"));
}
