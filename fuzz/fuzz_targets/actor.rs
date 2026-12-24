//! Actors and their parts: the container, body geometry and binary
//! motions (spec 5).
#![no_main]

use legacy_formats::actor::{Actor, Body};
use legacy_formats::motion::parse_binary_motion;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = Actor::parse(data);
    let _ = Body::parse_geometry(data);
    let _ = parse_binary_motion(data);
});
