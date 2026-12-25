//! A small compiled level (spec 4).

/// A small compiled level (spec 4): a floor square in the world model, a
/// door model that slides up, one light and a player start. With `motions`
/// set, that text is the model motions chunk (spec 4.19); otherwise a
/// motion for the door is written.
#[must_use]
pub fn level(motions: Option<&str>) -> Vec<u8> {
    let mut out = geometry();
    out.extend(faces());
    out.extend(entities());
    out.extend(surfaces_and_textures());
    out.extend(motions_and_end(motions));
    out
}

/// Chunks 0–9 (spec 4.4, 4.8–4.10, 4.15): the header, models and the BSP
/// tree.
fn geometry() -> Vec<u8> {
    let mut out = Vec::new();
    // Spec 4.4: header.
    let mut header = b"GBSP\0\0\0\0".to_vec();
    header.extend(15i32.to_le_bytes());
    header.extend(
        [1999u16, 5, 2, 11, 17, 17, 53, 680]
            .iter()
            .flat_map(|v| v.to_le_bytes()),
    );
    chunk(&mut out, 0, 28, &[header]);
    // Spec 4.15: models. The world has face 0, the door face 1.
    let model = |faces: [i32; 2], origin: [f32; 3], clusters: [i32; 2]| {
        cat(&[
            ints(&[0, 0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
            floats(&origin),
            ints(&[faces[0], faces[1], 0, 1, clusters[0], clusters[1], 0, 0, 0]),
        ])
    };
    chunk(
        &mut out,
        1,
        80,
        &[
            model([0, 1], [0.0; 3], [0, 1]),
            model([1, 1], [0.0, 0.0, 32.0], [-1, 0]),
        ],
    );
    // Spec 4.8: one node with the leaf on both sides.
    chunk(
        &mut out,
        2,
        44,
        &[cat(&[
            ints(&[-1, -1, 1, 0, 0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
        ])],
    );
    chunk(&mut out, 3, 12, &[]);
    // Spec 4.10: one empty leaf that sees both faces.
    chunk(
        &mut out,
        4,
        60,
        &[cat(&[
            ints(&[0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
            ints(&[0, 2, -1, 0, 0, 0, -1, 0]),
        ])],
    );
    chunk(&mut out, 5, 4, &[ints(&[0])]);
    chunk(&mut out, 6, 8, &[ints(&[0, 0])]);
    chunk(&mut out, 7, 8, &[]);
    chunk(&mut out, 8, 8, &[]);
    chunk(&mut out, 9, 16, &[]);
    out
}

/// Chunks 10–15 (spec 4.1, 4.5, 4.6): planes, faces and vertices.
fn faces() -> Vec<u8> {
    let mut out = Vec::new();
    // Spec 4.5: the floor plane (+Y) and the door plane (+Z).
    chunk(
        &mut out,
        10,
        20,
        &[
            cat(&[floats(&[0.0, 1.0, 0.0, 0.0]), ints(&[1])]),
            cat(&[floats(&[0.0, 0.0, 1.0, 32.0]), ints(&[2])]),
        ],
    );
    // Spec 4.6: two quads; the floor has a 5 × 5 lightmap with style 0.
    chunk(
        &mut out,
        11,
        36,
        &[
            cat(&[ints(&[0, 4, 0, 0, 0, 0, 5, 5]), vec![0, 255, 255, 255]]),
            cat(&[ints(&[4, 4, 1, 0, 1, -1, 0, 0]), vec![255; 4]]),
        ],
    );
    chunk(&mut out, 12, 4, &[ints(&[0]), ints(&[1])]);
    chunk(
        &mut out,
        13,
        4,
        &(0..8).map(|i| ints(&[i])).collect::<Vec<_>>(),
    );
    // Spec 4.1: clockwise when seen from the front. The floor is seen from
    // above (+Y), the door from +Z.
    let vertices = [
        [-64.0, 0.0, -64.0],
        [64.0, 0.0, -64.0],
        [64.0, 0.0, 64.0],
        [-64.0, 0.0, 64.0],
        [-32.0, 0.0, 32.0],
        [-32.0, 64.0, 32.0],
        [32.0, 64.0, 32.0],
        [32.0, 0.0, 32.0],
    ];
    chunk(
        &mut out,
        14,
        12,
        &vertices.iter().map(|v| floats(v)).collect::<Vec<_>>(),
    );
    chunk(
        &mut out,
        15,
        12,
        &(0..8).map(|_| floats(&[255.0; 3])).collect::<Vec<_>>(),
    );
    out
}

/// Chunk 16 (spec 4.17): the entities.
fn entities() -> Vec<u8> {
    let mut out = Vec::new();
    // Spec 4.17: world, %Model%, light, player start, a class definition.
    let mut entities = Vec::new();
    let list: &[&[(&str, &str)]] = &[
        &[("TextureLib", "test.txl")],
        &[
            ("Model", "1"),
            ("classname", "%Model%"),
            ("%name%", "door"),
            ("origin", "0 0 32"),
        ],
        &[
            ("classname", "light"),
            ("light", "200"),
            ("color", "255 128 0"),
            ("origin", "0 96 0"),
            ("style", "0"),
        ],
        &[
            ("classname", "PlayerStart"),
            ("%name%", "start"),
            ("origin", "0 40 -32"),
        ],
        &[
            ("classname", "%typedef%"),
            ("%typename%", "PlayerStart"),
            ("origin", "point"),
            ("%defaultvalue%", ""),
        ],
    ];
    entities.extend((list.len() as i32).to_le_bytes());
    for e in list {
        entities.extend((e.len() as i32).to_le_bytes());
        for (k, v) in *e {
            for s in [k, v] {
                entities.extend((s.len() as i32 + 1).to_le_bytes());
                entities.extend(s.as_bytes());
                entities.push(0);
            }
        }
    }
    bytes(16, &entities, &mut out);
    out
}

/// Chunks 17–23 (spec 4.7, 4.11–4.13): surfaces, the texture and its
/// palette, the lightmap, visibility and the sky.
fn surfaces_and_textures() -> Vec<u8> {
    let mut out = Vec::new();
    // Spec 4.7: floor surface and a transparent door surface.
    let surface = |u: [f32; 3], v: [f32; 3], flags: i32, opacity: f32| {
        cat(&[
            floats(&u),
            floats(&v),
            floats(&[0.0, 0.0, 1.0, 1.0]),
            ints(&[flags]),
            floats(&[300.0, 1.0, opacity, 1.0]),
            ints(&[0]),
        ])
    };
    chunk(
        &mut out,
        17,
        64,
        &[
            surface([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0, 255.0),
            surface([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], 0x10, 100.0),
        ],
    );
    // Spec 4.11: one 8 × 8 texture with four mip levels and its palette.
    let mut name = b"floor".to_vec();
    name.resize(32, 0);
    chunk(&mut out, 18, 52, &[cat(&[name, ints(&[0, 8, 8, 0, 0])])]);
    let pixels: Vec<u8> = (0..64 + 16 + 4 + 1)
        .map(|i| if i % 7 == 0 { 255 } else { (i % 3) as u8 })
        .collect();
    bytes(19, &pixels, &mut out);
    // Spec 4.12: format byte, then 5 × 5 RGB samples.
    let mut light = vec![1u8];
    light.extend(std::iter::repeat_n(200u8, 75));
    bytes(20, &light, &mut out);
    // Spec 4.13: one cluster, one row of 4 bytes.
    bytes(21, &[1, 0, 0, 0], &mut out);
    chunk(
        &mut out,
        22,
        44,
        &[cat(&[
            floats(&[0.0, 1.0, 0.0, 5.0]),
            ints(&[-1; 6]),
            floats(&[1.0]),
        ])],
    );
    let mut palette = vec![0u8; 768];
    palette[..9].copy_from_slice(&[200, 0, 0, 0, 200, 0, 0, 0, 200]);
    chunk(&mut out, 23, 768, &[palette]);
    out
}

/// Chunk 24 (spec 4.19), the given motions or a door motion, then the end
/// chunk.
fn motions_and_end(motions: Option<&str>) -> Vec<u8> {
    let mut out = Vec::new();
    let default_motion = "Genesis_Motion_File v1.0\r\nNumMotions 1\r\nModelNum 1\r\n\
MOTN 0.F0\nNameID \nMaintainNames 1\nPathCount 1\nNameChecksum 0\nEvents 0\nNameArray 0\n\
PathArray 1\nPATH 0.F2\nRotation 1 4\nKeys 2 1 2 0\n0 2\n1 0 0 0\n1 0 0 0\n\
Translation 1 1\nKeys 3 1 0 0\n0 0 0 0\n1 0 64 0\n2 0 0 0\n";
    bytes(24, motions.unwrap_or(default_motion).as_bytes(), &mut out);
    out.extend(0xFFFFi32.to_le_bytes());
    out.extend([0u8; 8]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: i32, size: i32, elements: &[Vec<u8>]) {
    out.extend(kind.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend((elements.len() as i32).to_le_bytes());
    for e in elements {
        assert_eq!(e.len(), size as usize, "chunk {kind}");
        out.extend(e);
    }
}
fn bytes(chunk_kind: i32, data: &[u8], out: &mut Vec<u8>) {
    out.extend(chunk_kind.to_le_bytes());
    out.extend(1i32.to_le_bytes());
    out.extend((data.len() as i32).to_le_bytes());
    out.extend(data);
}
fn ints(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}
