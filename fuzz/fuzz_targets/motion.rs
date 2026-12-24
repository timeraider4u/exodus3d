//! Motions in text form (spec 4.19, 5.6–5.10).
#![no_main]

use legacy_formats::motion::{parse_model_motions, parse_motion};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = parse_model_motions(data);
    let _ = parse_motion(data);
});
