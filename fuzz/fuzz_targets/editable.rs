//! Editable levels (spec 6): text with embedded text motions.
#![no_main]

use legacy_formats::editable::EditableLevel;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = EditableLevel::parse(data);
});
