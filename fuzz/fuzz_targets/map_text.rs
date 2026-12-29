//! Valve 220 `.map` text, read by the brush crate (not a Genesis3D
//! format). Whatever reads must also write stably: writing what was read
//! from a written file gives the same text again.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(map) = brush::map::MapFile::read(text) else {
        return;
    };
    let written = map.write();
    let again = brush::map::MapFile::read(&written).expect("a written map reads back");
    assert_eq!(again.write(), written, "writing is not stable");
});
