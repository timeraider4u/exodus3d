//! Compiled levels (spec 4) and their model motions (spec 4.19).
#![no_main]

use legacy_formats::bsp::Level;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(level) = Level::parse(data) {
        for texture in 0..level.textures.len() {
            let _ = level.texture_rgba(texture as u32, true);
        }
        for face in &level.faces {
            let _ = level.face_vertices(face);
            let _ = level.face_colors(face);
        }
        let _ = level.model_motions();
    }
});
