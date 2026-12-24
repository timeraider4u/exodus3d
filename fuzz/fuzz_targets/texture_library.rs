//! Containers and texture libraries (spec 2, 3.1).
#![no_main]

use legacy_formats::container::Container;
use legacy_formats::gebm::Format18;
use legacy_formats::txl::TextureLibrary;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(container) = Container::parse(data) {
        for entry in container.members() {
            let _ = container.member_data(data, entry, 0x5A);
        }
    }
    if let Ok(library) = TextureLibrary::parse(data) {
        for texture in &library.textures {
            if let Ok(bitmap) = &texture.bitmap {
                let _ = bitmap.to_rgba(Format18::AsSpecified);
            }
        }
    }
});
