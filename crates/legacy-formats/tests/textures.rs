//! Texture formats, read back from small files the writers make (spec 2,
//! 3.1-3.4, 7.8).

use legacy_formats::bmp::Bmp;
use legacy_formats::container::{Container, Masking};
use legacy_formats::editor::{EegcLibrary, Gfx, Wad2, palette_swatch, parse_palette};
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::txl::TextureLibrary;
use legacy_formats::writers::{self, Member, NativeBitmap};
use legacy_formats::{FileKind, ParseError, PixelFormat};

/// A 4×2 palettised bitmap with a 3-entry palette (format 13 entries).
fn small_palettised() -> Vec<u8> {
    writers::native_bitmap(&NativeBitmap {
        width: 4,
        height: 2,
        format: 1,
        pixels: &[0, 1, 2, 0, 2, 1, 0, 1],
        palette: Some(&[[0, 0, 255, 0], [0, 255, 0, 0], [255, 0, 0, 0]]),
        color_key: None,
        alpha: None,
    })
}

#[test]
fn detects_file_kinds() {
    assert_eq!(FileKind::detect(b"VF00...."), Some(FileKind::Container));
    assert_eq!(FileKind::detect(b"CF00"), Some(FileKind::Container));
    assert_eq!(FileKind::detect(b"GeBm\x40"), Some(FileKind::NativeBitmap));
    assert_eq!(FileKind::detect(b"BMxx"), Some(FileKind::Bmp));
    assert_eq!(FileKind::detect(b"EEGC"), Some(FileKind::EegcLibrary));
    assert_eq!(FileKind::detect(b"WAD2"), Some(FileKind::Wad2));
    assert_eq!(FileKind::detect(b"RIFF"), None);
    assert_eq!(FileKind::detect(b"BM"), None);
}

#[test]
fn container_lists_members_in_stored_order() {
    let data = writers::container(
        &[
            Member {
                name: "a",
                data: b"first",
            },
            Member {
                name: "B",
                data: b"22",
            },
        ],
        None,
    );
    let c = Container::parse(&data).unwrap();
    assert_eq!(c.masking(), Masking::Plain);
    // Spec 2.3: the member created last comes first.
    let names: Vec<&str> = c.members().map(|e| e.name()).collect();
    assert_eq!(names, ["B", "a"]);
    let a = c.find("A").unwrap();
    assert_eq!(c.member_data(&data, a, 0).unwrap(), b"first");
}

#[test]
fn masked_container_key_is_recovered() {
    let bitmap = small_palettised();
    let data = writers::container(
        &[Member {
            name: "t",
            data: &bitmap,
        }],
        Some(0x5A),
    );
    let lib = TextureLibrary::parse(&data).unwrap();
    assert_eq!(lib.textures.len(), 1);
    assert!(lib.textures[0].bitmap.is_ok());
    assert!(lib.notes.warnings[0].contains("0x5A"));
}

#[test]
fn container_rejects_bad_directories() {
    let good = writers::container(
        &[Member {
            name: "a",
            data: b"xyz",
        }],
        None,
    );
    // Wrong block size field (spec 2.3).
    let mut bad = good.clone();
    let dir = u32::from_le_bytes(bad[12..16].try_into().unwrap()) as usize;
    bad[dir + 4] ^= 1;
    assert!(Container::parse(&bad).is_err());
    // End position beyond the file (spec 2.2).
    let mut bad = good.clone();
    bad[20] = 0xFF;
    assert!(Container::parse(&bad).is_err());
    // Version other than 0.
    let mut bad = good.clone();
    bad[4] = 1;
    assert!(Container::parse(&bad).is_err());
    // A member that points into the header (spec 2.4).
    let mut bad = good;
    // "DT01" and block size (8), root node (33), then the member's marker,
    // name length, name "a\0", time, attributes and size (4+4+2+8+4+4).
    let offset_field = dir + 8 + 33 + 26;
    assert_eq!(&bad[offset_field..offset_field + 4], &24i32.to_le_bytes());
    bad[offset_field..offset_field + 4].copy_from_slice(&4i32.to_le_bytes());
    let err = Container::parse(&bad).unwrap_err().to_string();
    assert!(err.contains("outside the data area"), "{err}");
}

#[test]
fn texture_library_reads_each_bitmap() {
    let one = small_palettised();
    let data = writers::container(
        &[
            Member {
                name: "Wall1",
                data: &one,
            },
            Member {
                name: "broken",
                data: b"GeBm",
            },
        ],
        None,
    );
    let lib = TextureLibrary::parse(&data).unwrap();
    let by_name = |n: &str| lib.textures.iter().find(|t| t.name == n).unwrap();
    assert!(by_name("Wall1").bitmap.is_ok());
    assert!(matches!(
        by_name("broken").bitmap,
        Err(ParseError::UnexpectedEnd { .. })
    ));
}

#[test]
fn palettised_bitmap_decodes_through_its_palette() {
    let b = Bitmap::parse(&small_palettised()).unwrap();
    assert_eq!((b.width, b.height, b.format), (4, 2, PixelFormat::Palette8));
    assert_eq!(b.palette.as_ref().unwrap().entries.len(), 3);
    let (img, notes) = b.to_rgba(Format18::AsSpecified).unwrap();
    assert!(notes.is_empty());
    // Palette entry 0 is B, G, R = 0, 0, 255: red.
    assert_eq!(&img.pixels()[..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
    assert!(img.is_opaque());
}

#[test]
fn size_encodings_follow_spec_3_2() {
    for (w, h) in [(32, 64), (3, 200), (300, 2)] {
        let pixels = vec![0u8; (w * h) as usize];
        let data = writers::native_bitmap(&NativeBitmap {
            width: w,
            height: h,
            format: 2,
            pixels: &pixels,
            palette: None,
            color_key: None,
            alpha: None,
        });
        let b = Bitmap::parse(&data).unwrap();
        assert_eq!((b.width, b.height), (w, h));
    }
}

#[test]
fn colour_key_and_alpha_bitmap_make_transparency() {
    let alpha = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 1,
        format: 2,
        pixels: &[255, 128],
        palette: None,
        color_key: None,
        alpha: None,
    });
    let data = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 1,
        format: 10,
        pixels: &[1, 2, 3, 4, 5, 6],
        palette: None,
        color_key: Some(0x0003_0201),
        alpha: Some(alpha),
    });
    let b = Bitmap::parse(&data).unwrap();
    let (img, _) = b.to_rgba(Format18::AsSpecified).unwrap();
    // Pixel 0 matches the colour key: transparent. Pixel 1 has alpha 128.
    assert_eq!(img.pixels(), &[3, 2, 1, 0, 6, 5, 4, 128]);
}

#[test]
fn format_18_can_be_read_as_the_realityfactory_packer_wrote_it() {
    let data = writers::native_bitmap(&NativeBitmap {
        width: 1,
        height: 1,
        format: 18,
        pixels: &[10, 20, 30, 40],
        palette: None,
        color_key: None,
        alpha: None,
    });
    let b = Bitmap::parse(&data).unwrap();
    assert_eq!(
        b.to_rgba(Format18::AsSpecified).unwrap().0.pixels(),
        &[20, 30, 40, 10]
    );
    assert_eq!(
        b.to_rgba(Format18::RealityFactoryPacker)
            .unwrap()
            .0
            .pixels(),
        &[30, 20, 10, 40]
    );
}

#[test]
fn unsupported_bitmaps_are_rejected() {
    let good = small_palettised();
    let level_record = good.len() - 1 - 8 - 1; // flag byte before the 8 pixels
    // Compressed mip data (spec 3.2, record bit 4).
    let mut bad = good.clone();
    bad[level_record] = 0x10;
    assert!(Bitmap::parse(&bad).is_err());
    // Wavelet format (code 20).
    let mut bad = good.clone();
    bad[6] = 20;
    assert!(Bitmap::parse(&bad).is_err());
    // Wrong major version.
    let mut bad = good.clone();
    bad[4] = 0x30;
    assert!(Bitmap::parse(&bad).is_err());
    // No end marker.
    assert!(Bitmap::parse(&good[..good.len() - 1]).is_err());
}

#[test]
fn out_of_range_palette_index_is_a_warning() {
    let data = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 1,
        format: 1,
        pixels: &[0, 9],
        palette: Some(&[[1, 2, 3, 0]]),
        color_key: None,
        alpha: None,
    });
    let (img, notes) = Bitmap::parse(&data)
        .unwrap()
        .to_rgba(Format18::AsSpecified)
        .unwrap();
    assert_eq!(img.pixels(), &[3, 2, 1, 255, 0, 0, 0, 255]);
    assert_eq!(notes.warnings.len(), 1);
}

#[test]
fn bmp_rows_and_depths_follow_spec_3_4() {
    let palette = [[10, 20, 30], [40, 50, 60]];
    for top_down in [false, true] {
        let data = writers::bmp(3, 2, 8, &palette, &[0, 1, 0, 1, 1, 1], top_down);
        let (bmp, notes) = Bmp::parse(&data).unwrap();
        assert!(notes.is_empty());
        assert_eq!(bmp.indices, [0, 1, 0, 1, 1, 1]);
        assert_eq!(&bmp.image.pixels()[..4], &[10, 20, 30, 255]);
    }
    // 24 bits, rows of 3 × 3 = 9 bytes padded to 12.
    let data = writers::bmp(3, 1, 24, &[], &[1, 2, 3, 4, 5, 6, 7, 8, 9], false);
    let (bmp, _) = Bmp::parse(&data).unwrap();
    assert_eq!(
        bmp.image.pixels(),
        &[3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255]
    );
    // 32 bits: the fourth byte is not alpha.
    let data = writers::bmp(1, 1, 32, &[], &[1, 2, 3, 0], false);
    assert_eq!(Bmp::parse(&data).unwrap().0.image.pixels(), &[3, 2, 1, 255]);
    // 16 bits: 5-5-5, top bit ignored.
    let data = writers::bmp(1, 1, 16, &[], &[0x00, 0xFC], false);
    assert_eq!(
        Bmp::parse(&data).unwrap().0.image.pixels(),
        &[255, 0, 0, 255]
    );
    // Trailing bytes are allowed.
    let mut data = writers::bmp(1, 1, 24, &[], &[1, 2, 3], false);
    data.extend_from_slice(&[0; 5]);
    assert_eq!(Bmp::parse(&data).unwrap().0.trailing_bytes, 5);
}

#[test]
fn bmp_rejects_unsupported_files() {
    let good = writers::bmp(1, 1, 24, &[], &[1, 2, 3], false);
    let mut bad = good.clone();
    bad[30] = 1; // compression
    assert!(Bmp::parse(&bad).is_err());
    let mut bad = good.clone();
    bad[28] = 4; // 4 bits per pixel
    assert!(Bmp::parse(&bad).is_err());
    let mut bad = good;
    bad[14] = 12; // OS/2 header size
    assert!(Bmp::parse(&bad).is_err());
}

#[test]
fn eegc_library_uses_bgr_palettes() {
    let palette: Vec<[u8; 3]> = vec![[200, 100, 50], [1, 2, 3]];
    let data = writers::eegc(&[("stone", 2, 1, &palette, &[1, 0])]);
    let lib = EegcLibrary::parse(&data).unwrap();
    let t = &lib.textures[0];
    assert_eq!((t.name.as_str(), t.width, t.height), ("stone", 2, 1));
    let (img, _) = t.to_rgba().unwrap();
    // FN-001: entries are B, G, R, 0, so the colours come back as written.
    assert_eq!(img.pixels(), &[1, 2, 3, 255, 200, 100, 50, 255]);
}

#[test]
fn wad2_textures_use_the_collection_palette() {
    let mut palette = [[0u8; 3]; 256];
    palette[7] = [9, 8, 7];
    let data = writers::wad2(&palette, &[("brick", 4, 4, &[7; 16])]);
    let wad = Wad2::parse(&data).unwrap();
    assert_eq!(wad.textures.len(), 1);
    let (img, notes) = wad.textures[0].to_rgba().unwrap();
    assert_eq!(&img.pixels()[..4], &[9, 8, 7, 255]);
    assert_eq!(notes.dropped.len(), 1);
}

#[test]
fn gfx_and_palette_files() {
    let mut palette = [[0u8; 3]; 256];
    palette[1] = [255, 255, 0];
    let data = writers::gfx(&palette, 2, 1, &[1, 0]);
    let gfx = Gfx::parse(&data).unwrap();
    assert_eq!(
        gfx.to_rgba().unwrap().pixels(),
        &[255, 255, 0, 255, 0, 0, 0, 255]
    );
    let flat: Vec<u8> = palette.iter().flatten().copied().collect();
    let pal = parse_palette(&flat).unwrap();
    assert_eq!(pal[1], [255, 255, 0]);
    assert!(parse_palette(&flat[..767]).is_err());
    let swatch = palette_swatch(&pal).unwrap();
    assert_eq!((swatch.width(), swatch.height()), (128, 128));
    assert_eq!(&swatch.pixels()[8 * 4..8 * 4 + 4], &[255, 255, 0, 255]);
}
