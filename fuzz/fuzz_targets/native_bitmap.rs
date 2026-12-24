//! Native bitmaps (spec 3.2, 3.3).
#![no_main]

use legacy_formats::gebm::{Bitmap, Format18};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(bitmap) = Bitmap::parse(data) {
        let _ = bitmap.to_rgba(Format18::AsSpecified);
        let _ = bitmap.to_rgba(Format18::RealityFactoryPacker);
    }
});
