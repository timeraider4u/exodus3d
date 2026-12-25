//! `.wav` sounds, decoded by the engine's audio crate (RIFF WAVE, not a
//! Genesis3D format).
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = audio::Sound::from_wav(data);
});
