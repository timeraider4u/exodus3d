use std::path::Path;

use super::sounds::WAV_HEADER_LEN;
use super::*;
use crate::names::ASSET_FOLDER;

/// How far, in steps of a 16-bit sample, a sound may differ from the
/// committed file. The C library picks its `sin` and `exp` code by the
/// processor's features, so the last bit of a synthesised value can
/// differ between machines; 4 steps is about −78 dB below full scale.
const SAMPLE_TOLERANCE: i32 = 4;

/// Whether `made` matches the committed file: byte for byte, except that
/// a sound's samples may differ by [`SAMPLE_TOLERANCE`].
fn matches(name: &str, committed: &[u8], made: &[u8]) -> bool {
    if !name.ends_with(".wav") || committed.len() != made.len() {
        return committed == made;
    }
    let (head, samples) = committed.split_at(WAV_HEADER_LEN.min(committed.len()));
    let (made_head, made_samples) = made.split_at(head.len());
    let sample = |pair: &[u8; 2]| i32::from(i16::from_le_bytes(*pair));
    head == made_head
        && samples
            .as_chunks::<2>()
            .0
            .iter()
            .zip(made_samples.as_chunks::<2>().0)
            .all(|(a, b)| (sample(a) - sample(b)).abs() <= SAMPLE_TOLERANCE)
}

/// The committed files must be what the code makes now: after a change
/// to the assets' code, run `cargo run -p arena --bin make-assets`.
#[test]
fn the_committed_assets_are_up_to_date() {
    let folder = Path::new(ASSET_FOLDER);
    for (name, bytes) in all().unwrap() {
        let committed = std::fs::read(folder.join(name)).unwrap_or_default();
        assert!(
            matches(name, &committed, &bytes),
            "assets/{name} is out of date: run `cargo run -p arena --bin make-assets`"
        );
    }
}

#[test]
fn sounds_may_differ_by_a_rounding_step_but_not_more() {
    let door = sounds::door();
    let mut near = door.clone();
    let mut far = door.clone();
    let at = WAV_HEADER_LEN + 100;
    let value = i16::from_le_bytes([door[at], door[at + 1]]);
    near[at..at + 2].copy_from_slice(&value.saturating_add(4).to_le_bytes());
    far[at..at + 2].copy_from_slice(&value.saturating_add(40).to_le_bytes());
    assert!(matches("door.wav", &door, &near));
    assert!(!matches("door.wav", &door, &far));
    assert!(!matches("door.wav", &door, &door[1..]));
    assert!(!matches("level.glb", &door, &near));
}

#[test]
fn the_written_level_reads_back_as_built() {
    let built = level::test_level();
    let bytes = built.to_glb(GENERATOR).unwrap();
    let back = runtime::scene::Scene::from_glb(&bytes).unwrap();
    assert_eq!(back.meshes, built.meshes);
    assert_eq!(back.images, built.images);
    assert_eq!(back.animations, built.animations);
    assert_eq!(back.nodes.len(), built.nodes.len());
}
