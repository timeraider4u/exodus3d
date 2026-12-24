//! Windows bitmaps (spec 3.4).
#![no_main]

use legacy_formats::bmp::Bmp;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = Bmp::parse(data);
});
