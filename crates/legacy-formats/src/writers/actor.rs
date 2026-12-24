//! Actors (spec 5), written from the reader's own types so that tests can
//! read back what they wrote.

use super::{Member, container_with_folders};
use crate::actor::Body;
use crate::motion::{KeyList, Motion, Path, name_checksum};

/// An actor file (spec 5.1, 5.2): the header, the body container, if
/// any, and the motions in binary form.
#[must_use]
pub fn actor(body: Option<&Body>, motions: &[Motion]) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend(b"ACTR");
    header.extend(0xF1u32.to_le_bytes());
    header.extend(i32::from(body.is_some()).to_le_bytes());
    header.extend((motions.len() as i32).to_le_bytes());
    let body_bytes = body.map(body_container);
    let motion_bytes: Vec<Vec<u8>> = motions.iter().map(binary_motion).collect();
    let names: Vec<String> = (0..motions.len()).map(|i| format!("Motions/{i}")).collect();
    let mut members = vec![Member {
        name: "Header",
        data: &header,
    }];
    if let Some(b) = &body_bytes {
        members.push(Member {
            name: "Body",
            data: b,
        });
    }
    if motions.is_empty() {
        members.push(Member {
            name: "Motions/",
            data: &[],
        });
    }
    for (name, data) in names.iter().zip(&motion_bytes) {
        members.push(Member { name, data });
    }
    container_with_folders(&members, None)
}

/// The body container (spec 5.3): "Geometry" and "Bitmaps/<material>".
#[must_use]
pub fn body_container(body: &Body) -> Vec<u8> {
    let geometry = geometry(body);
    let names: Vec<String> = body
        .bitmaps
        .iter()
        .map(|(i, _)| format!("Bitmaps/{i}"))
        .collect();
    let mut members = vec![Member {
        name: "Geometry",
        data: &geometry,
    }];
    for (name, (_, data)) in names.iter().zip(&body.bitmaps) {
        members.push(Member { name, data });
    }
    container_with_folders(&members, None)
}

/// The "Geometry" member (spec 5.4), with the invalid stored box.
#[must_use]
pub fn geometry(body: &Body) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(b"BOD^");
    out.extend(0xF1u32.to_le_bytes());
    out.extend([0xA5; 24]);
    let floats = |out: &mut Vec<u8>, v: &[f32]| v.iter().for_each(|f| out.extend(f.to_le_bytes()));
    out.extend((body.vertices.len() as u16).to_le_bytes());
    for v in &body.vertices {
        floats(&mut out, &v.position);
        floats(&mut out, &v.uv);
        out.extend([v.level_mask, 0xCD]);
        out.extend(v.bone.to_le_bytes());
    }
    out.extend((body.normals.len() as u16).to_le_bytes());
    for n in &body.normals {
        floats(&mut out, &n.normal);
        out.extend([n.level_mask, 0xCD]);
        out.extend(n.bone.to_le_bytes());
    }
    out.extend((body.bones.len() as u16).to_le_bytes());
    for b in &body.bones {
        floats(&mut out, &b.min);
        floats(&mut out, &b.max);
        floats(&mut out, b.attachment.rotation.as_flattened());
        floats(&mut out, &b.attachment.translation);
        out.extend(b.parent.map_or(-1, |p| p as i16).to_le_bytes());
        out.extend([0, 0]);
    }
    let bone_names: Vec<&str> = body.bones.iter().map(|b| b.name.as_str()).collect();
    out.extend(string_list(&bone_names));
    out.extend((body.materials.len() as u16).to_le_bytes());
    for m in &body.materials {
        out.extend(u32::from(m.has_bitmap).to_le_bytes());
        floats(&mut out, &m.color);
    }
    let material_names: Vec<&str> = body.materials.iter().map(|m| m.name.as_str()).collect();
    out.extend(string_list(&material_names));
    out.extend((body.levels.len() as i32).to_le_bytes());
    for level in &body.levels {
        out.extend((level.len() as u32).to_le_bytes());
        for t in level {
            for i in t.vertices.iter().chain(&t.normals) {
                out.extend(i.to_le_bytes());
            }
            out.extend(t.material.to_le_bytes());
        }
    }
    out
}

/// A string list, binary form (spec 5.7).
#[must_use]
pub fn string_list(strings: &[&str]) -> Vec<u8> {
    let mut offsets = Vec::new();
    let mut text = Vec::new();
    for s in strings {
        offsets.extend(((4 * strings.len() + text.len()) as i32).to_le_bytes());
        text.extend(s.as_bytes());
        text.push(0);
    }
    let mut out = Vec::new();
    out.extend(b"SBKB");
    out.extend((strings.len() as i32).to_le_bytes());
    out.extend(((offsets.len() + text.len()) as u32).to_le_bytes());
    out.extend(offsets);
    out.extend(text);
    out
}

/// A motion in binary form (spec 5.5). The checksum is the one of its bone
/// names, as in the samples, when it has names; otherwise the stored one.
#[must_use]
pub fn binary_motion(m: &Motion) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(b"MTNB");
    out.extend(0xF0u32.to_le_bytes());
    let name_length = if m.name.is_empty() {
        0
    } else {
        m.name.len() + 1
    };
    let packed = name_length as u32 | (u32::from(m.maintain_names) << 16) | (2 << 24);
    out.extend(packed.to_le_bytes());
    if name_length > 0 {
        out.extend(m.name.as_bytes());
        out.push(0);
    }
    out.extend((m.paths.len() as i32).to_le_bytes());
    let checksum = m
        .bone_names
        .as_ref()
        .map_or(m.name_checksum, |n| name_checksum(n));
    out.extend(checksum.to_le_bytes());
    let flags = u32::from(!m.events.is_empty()) | (u32::from(m.bone_names.is_some()) << 1);
    out.extend(flags.to_le_bytes());
    if !m.events.is_empty() {
        let mut text = Vec::new();
        let mut records = Vec::new();
        for e in &m.events {
            records.extend(e.time.to_le_bytes());
            records.extend((text.len() as u32).to_le_bytes());
            text.extend(e.text.as_bytes());
            text.push(0);
        }
        out.extend(b"TKEB");
        out.extend(0xF0u32.to_le_bytes());
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(text);
        out.extend((m.events.len() as i32).to_le_bytes());
        out.extend(8i32.to_le_bytes());
        out.extend(records);
    }
    if let Some(names) = &m.bone_names {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        out.extend(string_list(&names));
    }
    for p in &m.paths {
        out.extend(binary_path(p));
    }
    out
}

/// A path in binary form (spec 5.10): translation keys, then rotation keys.
#[must_use]
pub fn binary_path(p: &Path) -> Vec<u8> {
    let t_code = p.translation.as_ref().map_or(0, |k| k.interpolation.code());
    let r_code = p.rotation.as_ref().map_or(0, |k| k.interpolation.code());
    let header = (0x1001 << 16)
        | u32::from(p.rotation.is_some())
        | (u32::from(p.translation.is_some()) << 1)
        | ((3 + r_code) << 2)
        | (t_code << 9);
    let mut out = header.to_le_bytes().to_vec();
    if let Some(k) = &p.translation {
        out.extend(key_block(k, k.interpolation.code()));
    }
    if let Some(k) = &p.rotation {
        out.extend(key_block(k, k.interpolation.code()));
    }
    out
}

/// A key block with every time stored and storage options 0 (spec 5.10).
fn key_block<const N: usize, I>(k: &KeyList<[f32; N], I>, code: u32) -> Vec<u8> {
    let mut rest = Vec::new();
    let packed = (code << 16) | u32::from(k.looped);
    rest.extend(packed.to_le_bytes());
    rest.extend((k.times.len() as u32).to_le_bytes());
    for t in &k.times {
        rest.extend(t.to_le_bytes());
    }
    for f in k.values.as_flattened() {
        rest.extend(f.to_le_bytes());
    }
    let mut out = (rest.len() as i32).to_le_bytes().to_vec();
    out.extend(rest);
    out
}
