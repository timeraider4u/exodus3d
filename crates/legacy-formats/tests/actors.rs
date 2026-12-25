//! Actors (spec 5), read back from the test writers and damaged on purpose.

mod support;

use legacy_formats::actor::{Actor, Body};
use legacy_formats::motion::name_checksum;
use legacy_formats::writers::{self, Member};
use support::{body, motion};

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
