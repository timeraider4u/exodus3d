//! Every parser must survive damaged input: each truncation and each changed
//! byte of a valid file gives a result or an error, never a panic, a hang or
//! a huge allocation. The fuzz targets in `fuzz/` explore further.

use legacy_formats::bmp::Bmp;
use legacy_formats::bsp::Level;
use legacy_formats::editor::{EegcLibrary, Gfx, Wad2, parse_palette};
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::txl::TextureLibrary;
use legacy_formats::writers::{self, Member, NativeBitmap};

fn parse_everything(data: &[u8]) {
    if let Ok(lib) = TextureLibrary::parse(data) {
        for t in &lib.textures {
            if let Ok(b) = &t.bitmap {
                let _ = b.to_rgba(Format18::AsSpecified);
            }
        }
    }
    if let Ok(b) = Bitmap::parse(data) {
        let _ = b.to_rgba(Format18::RealityFactoryPacker);
    }
    let _ = Bmp::parse(data);
    if let Ok(lib) = EegcLibrary::parse(data) {
        for t in &lib.textures {
            let _ = t.to_rgba();
        }
    }
    if let Ok(w) = Wad2::parse(data) {
        for t in &w.textures {
            let _ = t.to_rgba();
        }
    }
    if let Ok(g) = Gfx::parse(data) {
        let _ = g.to_rgba();
    }
    let _ = parse_palette(data);
    if let Ok(level) = Level::parse(data) {
        for t in 0..level.textures.len() {
            let _ = level.texture_rgba(t as u32, true);
        }
        for f in &level.faces {
            let _ = level.face_vertices(f);
        }
        let _ = level.model_motions();
    }
}

fn damage(name: &str, good: &[u8]) {
    for len in 0..good.len() {
        parse_everything(&good[..len]);
    }
    for at in 0..good.len() {
        for value in [0x00, 0xFF, 0x7F, 0x80, good[at] ^ 0x01] {
            let mut bad = good.to_vec();
            bad[at] = value;
            parse_everything(&bad);
        }
    }
    eprintln!("{name}: {} bytes damaged every way", good.len());
}

fn samples() -> Vec<(&'static str, Vec<u8>)> {
    let alpha = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 2,
        format: 2,
        pixels: &[0, 64, 128, 255],
        palette: None,
        color_key: None,
        alpha: None,
    });
    let bitmap = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 2,
        format: 1,
        pixels: &[0, 1, 1, 0],
        palette: Some(&[[1, 2, 3, 0], [4, 5, 6, 0]]),
        color_key: Some(1),
        alpha: Some(alpha),
    });
    let mut palette = [[0u8; 3]; 256];
    palette[3] = [1, 2, 3];
    vec![
        ("level", writers::level(None)),
        (
            "library",
            writers::container(
                &[
                    Member {
                        name: "a",
                        data: &bitmap,
                    },
                    Member {
                        name: "b",
                        data: &bitmap,
                    },
                ],
                None,
            ),
        ),
        (
            "masked library",
            writers::container(
                &[Member {
                    name: "a",
                    data: &bitmap,
                }],
                Some(0x33),
            ),
        ),
        ("bitmap", bitmap.clone()),
        (
            "bmp 8",
            writers::bmp(3, 2, 8, &[[1, 2, 3], [4, 5, 6]], &[0, 1, 0, 1, 0, 1], false),
        ),
        ("bmp 24", writers::bmp(2, 2, 24, &[], &[1; 12], true)),
        (
            "eegc",
            writers::eegc(&[("x", 2, 2, &[[1, 2, 3]], &[0, 0, 0, 0])]),
        ),
        (
            "wad2",
            writers::wad2(&palette, &[("t", 2, 2, &[3, 3, 3, 3])]),
        ),
        ("gfx", writers::gfx(&palette, 2, 2, &[3, 0, 3, 0])),
    ]
}

#[test]
fn damaged_files_never_panic() {
    for (name, good) in samples() {
        parse_everything(&good);
        damage(name, &good);
    }
}

#[test]
fn garbage_never_panics() {
    // A fixed pseudo-random sequence, so failures can be repeated.
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for round in 0..2000 {
        let len = (next() % 400) as usize;
        let mut data: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        // Give the parsers a chance to get past the signatures.
        let prefix: &[u8] = match round % 6 {
            0 => b"VF00",
            1 => b"GeBm\x40",
            2 => b"BM",
            3 => b"EEGC",
            4 => b"WAD2",
            _ => b"",
        };
        for (d, p) in data.iter_mut().zip(prefix) {
            *d = *p;
        }
        parse_everything(&data);
    }
}
