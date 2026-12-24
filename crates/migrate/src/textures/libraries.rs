//! Texture collections: texture libraries (spec 2, 3.2) and the old
//! editor's `EEGC` and `WAD2` files (spec 7.8).

use std::path::Path;

use legacy_formats::editor::{EegcLibrary, Wad2};
use legacy_formats::txl::TextureLibrary;

use super::Converter;
use crate::report::{Format, Item};

impl Converter<'_> {
    pub(super) fn library(&mut self, source: &str, data: &[u8], dir: &Path) {
        let library = match TextureLibrary::parse(data) {
            Ok(library) => library,
            Err(e) => {
                self.report.push(Item::failed(
                    source.to_owned(),
                    Format::LibraryEntry,
                    e.to_string(),
                ));
                return;
            }
        };
        let file_notes = library.notes;
        for texture in library.textures {
            let item_source = format!("{source}:{}", texture.name);
            let result = texture
                .bitmap
                .map_err(|e| e.to_string())
                .and_then(|b| b.to_rgba(self.options.format18).map_err(|e| e.to_string()))
                .map(|(img, mut notes)| {
                    notes.warnings.extend(file_notes.warnings.iter().cloned());
                    (img, notes)
                });
            let name = texture.name.replace('\\', "/");
            self.write_one(item_source, Format::LibraryEntry, result, dir, &name);
        }
    }

    pub(super) fn eegc(&mut self, source: &str, data: &[u8], dir: &Path) {
        match EegcLibrary::parse(data) {
            Ok(library) => {
                let trailing = library.trailing_bytes;
                for texture in &library.textures {
                    let result =
                        texture
                            .to_rgba()
                            .map_err(|e| e.to_string())
                            .map(|(img, mut notes)| {
                                if trailing > 0 {
                                    notes.warnings.push(format!(
                                        "{trailing} bytes after the library are ignored"
                                    ));
                                }
                                (img, notes)
                            });
                    self.write_one(
                        format!("{source}:{}", texture.name),
                        Format::EegcEntry,
                        result,
                        dir,
                        &texture.name,
                    );
                }
            }
            Err(e) => self.report.push(Item::failed(
                source.to_owned(),
                Format::EegcEntry,
                e.to_string(),
            )),
        }
    }

    pub(super) fn wad2(&mut self, source: &str, data: &[u8], dir: &Path) {
        match Wad2::parse(data) {
            Ok(wad) => {
                for (name, kind) in &wad.skipped {
                    self.report.push(Item::failed(
                        format!("{source}:{name}"),
                        Format::Wad2Texture,
                        format!("entry type 0x{kind:02X} is neither a texture nor a palette"),
                    ));
                }
                for texture in &wad.textures {
                    let result = texture.to_rgba().map_err(|e| e.to_string());
                    self.write_one(
                        format!("{source}:{}", texture.name),
                        Format::Wad2Texture,
                        result,
                        dir,
                        &texture.name,
                    );
                }
            }
            Err(e) => self.report.push(Item::failed(
                source.to_owned(),
                Format::Wad2Texture,
                e.to_string(),
            )),
        }
    }
}
