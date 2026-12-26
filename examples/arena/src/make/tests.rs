use std::path::Path;

use super::*;
use crate::names::ASSET_FOLDER;

/// The committed files must be what the code makes now: after a change
/// to the assets' code, run `cargo run -p arena --bin make-assets`.
#[test]
fn the_committed_assets_are_up_to_date() {
    let folder = Path::new(ASSET_FOLDER);
    for (name, bytes) in all().unwrap() {
        let committed = std::fs::read(folder.join(name))
            .unwrap_or_else(|e| panic!("assets/{name} is missing ({e}): is it committed?"));
        assert!(
            committed == bytes,
            "assets/{name} is out of date: run `cargo run -p arena --bin make-assets`"
        );
    }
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
