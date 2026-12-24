//! The editor's old files: EEGC, WAD2, palettes and .gfx (spec 7.8).
#![no_main]

use legacy_formats::editor::{EegcLibrary, Gfx, Wad2, palette_swatch, parse_palette};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(library) = EegcLibrary::parse(data) {
        for texture in &library.textures {
            let _ = texture.to_rgba();
        }
    }
    if let Ok(wad) = Wad2::parse(data) {
        for texture in &wad.textures {
            let _ = texture.to_rgba();
        }
    }
    if let Ok(gfx) = Gfx::parse(data) {
        let _ = gfx.to_rgba();
    }
    if let Ok(palette) = parse_palette(data) {
        let _ = palette_swatch(&palette);
    }
});
