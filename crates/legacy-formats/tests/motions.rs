//! Binary motions (spec 5), read back from the test writers and damaged on
//! purpose.

mod support;

use legacy_formats::motion::{Motion, Path, TranslationInterpolation, parse_binary_motion};
use legacy_formats::writers;
use support::motion;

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
