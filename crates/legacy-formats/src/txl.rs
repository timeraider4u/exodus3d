//! Texture libraries (`.txl`): containers whose members are native bitmaps
//! (spec 3.1).

use crate::container::{Container, Masking};
use crate::gebm::Bitmap;
use crate::{DecodeNotes, ParseError, ParseResult};

/// One texture of a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTexture {
    /// The texture's name with any folders, separated by `\`.
    pub name: String,
    /// The parsed bitmap, or why it could not be read. One bad entry does
    /// not stop the others.
    pub bitmap: ParseResult<Bitmap>,
}

/// A parsed texture library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureLibrary {
    /// The textures, in stored order.
    pub textures: Vec<LibraryTexture>,
    /// Notes about the library as a whole.
    pub notes: DecodeNotes,
}

impl TextureLibrary {
    /// Parses a texture library. A masked ("CF00") library is read by
    /// recovering its key from the "GeBm" signature (spec 2.5).
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let container = Container::parse(data)?;
        let mut notes = DecodeNotes::default();
        let key = container
            .recover_key(data, b"GeBm")
            .ok_or_else(|| ParseError::Invalid {
                offset: 0,
                reason: "masked library: no key turns the first member into a \"GeBm\" bitmap"
                    .to_owned(),
            })?;
        if container.masking() == Masking::Masked {
            notes.warnings.push(format!(
                "masked \"CF00\" library, read with the recovered key 0x{key:02X}"
            ));
        }
        if container.trailing_bytes() > 0 {
            notes.warnings.push(format!(
                "{} bytes after the container's end are ignored",
                container.trailing_bytes()
            ));
        }
        let mut textures = Vec::new();
        for entry in container.members() {
            let bitmap = container
                .member_data(data, entry, key)
                .and_then(|bytes| Bitmap::parse(&bytes));
            textures.push(LibraryTexture {
                name: entry.path_string(),
                bitmap,
            });
        }
        if container.entries().iter().any(|e| e.is_folder) {
            notes
                .warnings
                .push("the library has folders; their names are kept in texture names".to_owned());
        }
        Ok(Self { textures, notes })
    }
}
