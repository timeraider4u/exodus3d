//! Edge cases of the texture formats (spec 2, 3.2, 3.3), on files the
//! writers make.

use legacy_formats::container::Container;
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::txl::TextureLibrary;
use legacy_formats::writers::{self, Member, NativeBitmap};
use legacy_formats::{ParseError, PixelFormat};

fn grey(width: u32, height: u32, alpha: Option<Vec<u8>>) -> Vec<u8> {
    let pixels = vec![200; (width * height) as usize];
    writers::native_bitmap(&NativeBitmap {
        width,
        height,
        format: 2,
        pixels: &pixels,
        palette: None,
        color_key: None,
        alpha,
    })
}

fn reason(result: Result<impl std::fmt::Debug, ParseError>) -> String {
    match result {
        Err(ParseError::Invalid { reason, .. }) => reason,
        other => panic!("expected an invalid-data error, got {other:?}"),
    }
}

#[test]
fn sixteen_bit_layouts_follow_spec_3_3() {
    // Little-endian values with one channel full.
    let cases = [
        (PixelFormat::Rgb555, 0x7C00u16, [255, 0, 0, 255]),
        (PixelFormat::Bgr555, 0x7C00, [0, 0, 255, 255]),
        (PixelFormat::Rgb565, 0xF800, [255, 0, 0, 255]),
        (PixelFormat::Bgr565, 0xF800, [0, 0, 255, 255]),
        (PixelFormat::Rgb565, 0x07E0, [0, 255, 0, 255]),
        (PixelFormat::Argb1555, 0x801F, [0, 0, 255, 255]),
        (PixelFormat::Argb1555, 0x001F, [0, 0, 255, 0]),
        (PixelFormat::Argb4444, 0xF00F, [0, 0, 255, 255]),
        (PixelFormat::Argb4444, 0x0F00, [255, 0, 0, 0]),
    ];
    for (format, value, want) in cases {
        assert_eq!(format.to_rgba(&value.to_le_bytes()), want, "{format:?}");
    }
    assert_eq!(PixelFormat::Rgb555.raw_value(&[1]), 1);
}

#[test]
fn bitmaps_must_end_where_they_end() {
    let mut data = grey(2, 2, None);
    data.extend([9, 9]);
    assert!(reason(Bitmap::parse(&data)).contains("2 unexpected bytes after the bitmap"));
    // Width 0 in the one-byte size form (spec 3.2).
    assert!(reason(Bitmap::parse(&grey(0, 3, None))).contains("zero side"));
}

#[test]
fn alpha_bitmaps_must_match_and_not_nest() {
    let small_alpha = grey(1, 1, None);
    let b = Bitmap::parse(&grey(2, 2, Some(small_alpha))).unwrap();
    let (img, notes) = b.to_rgba(Format18::AsSpecified).unwrap();
    assert!(img.is_opaque());
    assert!(notes.warnings[0].contains("alpha bitmap is 1×1 but the image is 2×2"));

    let nested = grey(2, 2, Some(grey(2, 2, None)));
    let err = reason(Bitmap::parse(&grey(2, 2, Some(nested))));
    assert!(err.contains("alpha bitmap of its own"), "{err}");
}

#[test]
fn masked_libraries_and_trailing_bytes_are_warnings() {
    let one = grey(2, 2, None);
    let members = [Member {
        name: "Wall",
        data: &one,
    }];
    let mut data = writers::container(&members, Some(0x5A));
    data.extend([0; 5]);
    let lib = TextureLibrary::parse(&data).unwrap();
    let warnings = lib.notes.warnings.join("\n");
    assert!(warnings.contains("masked \"CF00\" library"), "{warnings}");
    assert!(
        warnings.contains("5 bytes after the container's end"),
        "{warnings}"
    );
    assert!(lib.textures[0].bitmap.is_ok());
}

#[test]
fn member_names_are_checked() {
    let empty = writers::container(
        &[Member {
            name: "",
            data: b"",
        }],
        None,
    );
    assert!(reason(Container::parse(&empty)).contains("empty name"));
    let separator = writers::container(
        &[Member {
            name: "a\\b",
            data: b"",
        }],
        None,
    );
    assert!(reason(Container::parse(&separator)).contains("path separator"));
}
