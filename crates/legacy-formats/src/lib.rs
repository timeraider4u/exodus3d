//! Parsers for old game files, producing plain Rust data.
//!
//! Only the `migrate` tool may depend on this crate: the engine never reads
//! old formats.
//!
//! Every input is untrusted. Parsers check every length and offset, return
//! [`ParseError`] instead of panicking, and never read outside the input.
//! Each format fact in a parser cites its source: a section of
//! `docs/spec/FORMAT_SPEC.md` (written `spec 3.2`) or an entry in
//! `docs/FORMAT_NOTES.md` (written `FN-001`).

#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::arithmetic_side_effects
    )
)]

pub mod actor;
pub mod bmp;
pub mod bsp;
pub mod container;
pub mod editable;
pub mod editor;
mod error;
pub mod gebm;
mod image;
pub mod motion;
pub mod pixel;
mod reader;
pub mod txl;

#[cfg(feature = "test-support")]
pub mod writers;

pub use error::{ParseError, ParseResult};
pub use image::{DecodeNotes, RgbaImage, decode_windows_1252};
pub use pixel::PixelFormat;
pub use reader::ByteReader;

/// What kind of old file some bytes are, by their signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A container, "VF00" or "CF00" (spec 2); texture libraries and actors.
    Container,
    /// A native bitmap, "GeBm" (spec 3.2).
    NativeBitmap,
    /// A Windows bitmap, "BM" (spec 3.4).
    Bmp,
    /// The old texture library, "EEGC" (spec 7.8).
    EegcLibrary,
    /// A WAD2 texture collection (spec 7.8).
    Wad2,
}

impl FileKind {
    /// Recognises a file by its first bytes. Palettes and `.gfx` images have
    /// no signature and are recognised by their file extension instead.
    #[must_use]
    pub fn detect(data: &[u8]) -> Option<Self> {
        match data.get(..4)? {
            b"VF00" | b"CF00" => Some(Self::Container),
            b"GeBm" => Some(Self::NativeBitmap),
            b"EEGC" => Some(Self::EegcLibrary),
            b"WAD2" => Some(Self::Wad2),
            [b'B', b'M', ..] => Some(Self::Bmp),
            _ => None,
        }
    }
}
